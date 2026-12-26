//! Notify users after profile changes and restart the shared CLI daemon on request.

use std::path::Path;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{LazyLock, Mutex},
    time::Duration,
};

const RESTART_UNCONFIRMED: &str = "CODEX_CLI_DAEMON_RESTART_UNCONFIRMED";

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum RestartOutcome {
    Restarted,
    WorkspaceUnconfirmed,
}

async fn windows_control_socket_path(codex_home: &Path) -> Option<PathBuf> {
    let control_dir = tokio::time::timeout(
        Duration::from_millis(250),
        tokio::fs::canonicalize(codex_home.join("app-server-control")),
    )
    .await
    .ok()?
    .ok()?;
    Some(control_dir.join("app-server-control.sock"))
}

fn connect_windows_control_socket(path: &Path) -> Option<socket2::Socket> {
    use socket2::{Domain, SockAddr, Socket, Type};

    let path = crate::modules::process::normalize_windows_user_facing_path(path.to_str()?);
    let address = SockAddr::unix(path).ok()?;
    let socket = Socket::new(Domain::UNIX, Type::STREAM, None).ok()?;
    socket
        .connect_timeout(&address, Duration::from_millis(250))
        .ok()?;
    Some(socket)
}

async fn daemon_is_listening(codex_home: &Path) -> bool {
    let Some(path) = windows_control_socket_path(codex_home).await else {
        return false;
    };
    tokio::task::spawn_blocking(move || connect_windows_control_socket(&path).is_some())
        .await
        .unwrap_or(false)
}

async fn daemon_peer_pid(codex_home: &Path) -> Option<u32> {
    use std::os::windows::io::AsRawSocket;
    use windows::Win32::Networking::WinSock::{
        WSAIoctl, SIO_AF_UNIX_GETPEERPID, SOCKET, SOCKET_ERROR,
    };
    let path = windows_control_socket_path(codex_home).await?;
    tokio::task::spawn_blocking(move || {
        let socket = connect_windows_control_socket(&path)?;
        let mut pid = 0u32;
        let mut returned = 0;
        // The IOCTL returns the kernel's peer PID for this connected AF_UNIX socket.
        let result = unsafe {
            WSAIoctl(
                SOCKET(socket.as_raw_socket() as usize),
                SIO_AF_UNIX_GETPEERPID,
                None,
                0,
                Some(std::ptr::addr_of_mut!(pid).cast()),
                std::mem::size_of::<u32>() as u32,
                &mut returned,
                None,
                None,
            )
        };
        (result != SOCKET_ERROR && pid != 0).then_some(pid)
    })
    .await
    .ok()
    .flatten()
}

async fn restart_notice(codex_home: &Path) -> Option<String> {
    if !daemon_is_listening(codex_home).await {
        return None;
    }
    // The terminal may have a different working directory. Shell quoting is only
    // for the displayed command; Cockpit never executes this command.
    let home = std::path::absolute(codex_home).ok()?;
    let home = home.to_str()?;
    let command = {
        let escaped = home
            .replace('\'', "''")
            .replace('‘', "‘‘")
            .replace('’', "’’");
        format!("& {{ $previousHome = $env:CODEX_HOME; try {{ $env:CODEX_HOME = '{escaped}'; codex app-server daemon restart }} finally {{ $env:CODEX_HOME = $previousHome }} }}")
    };
    Some(command)
}

#[derive(Clone)]
struct ProfileWrite {
    complete: bool,
    gateway_account_id: Option<String>,
}

#[derive(Default)]
struct RestartNotices {
    pending: HashMap<PathBuf, (uuid::Uuid, ProfileWrite)>,
    restartable: HashMap<PathBuf, Option<String>>,
}

impl RestartNotices {
    fn begin_probe(&mut self, home: PathBuf, write: ProfileWrite) -> Option<uuid::Uuid> {
        self.restartable.remove(&home);
        if let Some((_, pending)) = self.pending.get_mut(&home) {
            *pending = write;
            return None;
        }
        let probe = uuid::Uuid::new_v4();
        self.pending.insert(home, (probe, write));
        Some(probe)
    }

    fn finish_probe(&mut self, home: &Path, probe: uuid::Uuid, live: bool) -> Option<bool> {
        if self.pending.get(home)?.0 != probe {
            return None;
        }
        let (_, write) = self.pending.remove(home)?;
        if live && write.complete {
            self.restartable
                .insert(home.to_owned(), write.gateway_account_id);
        }
        Some(write.complete)
    }
}

static RESTART_NOTICES: LazyLock<Mutex<RestartNotices>> =
    LazyLock::new(|| Mutex::new(RestartNotices::default()));

/// Schedule a bounded probe without delaying the switch. A partial write can
/// still change auth and show guidance, but only a complete write offers restart.
pub(crate) fn after_profile_write(codex_home: &Path, complete: bool) {
    schedule_notice(codex_home, complete, None);
}

pub(crate) fn after_provider_gateway_profile_write(codex_home: &Path, account_id: &str) {
    schedule_notice(codex_home, true, Some(account_id.to_owned()));
}

fn schedule_notice(codex_home: &Path, complete: bool, gateway_account_id: Option<String>) {
    schedule_notice_with_context(codex_home, complete, gateway_account_id, false);
}

fn schedule_notice_with_context(
    codex_home: &Path,
    complete: bool,
    gateway_account_id: Option<String>,
    auto_deferred: bool,
) {
    use tauri::Emitter;

    let Some(app) = crate::get_app_handle().cloned() else {
        return;
    };
    let Ok(home) = std::path::absolute(codex_home) else {
        return;
    };
    let write = ProfileWrite {
        complete,
        gateway_account_id,
    };
    let probe = {
        let mut notices = RESTART_NOTICES
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let Some(probe) = notices.begin_probe(home.clone(), write) else {
            return;
        };
        probe
    };
    tauri::async_runtime::spawn(async move {
        let command = restart_notice(&home).await;
        let mut notices = RESTART_NOTICES
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let Some(complete) = notices.finish_probe(&home, probe, command.is_some()) else {
            return;
        };
        // Publish in the same order as profile writes and restart permissions.
        if let Some(command) = command {
            let notice = serde_json::json!({
                "command": command,
                "codexHome": complete.then_some(&home),
                "autoDeferred": auto_deferred,
            });
            if let Err(error) = app.emit("codex:cli-daemon-restart-required", notice) {
                crate::modules::logger::log_warn(&format!(
                    "[Codex CLI daemon] Could not show restart notice: {error}"
                ));
            }
        }
    });
}

#[tauri::command]
pub(crate) async fn codex_restart_cli_daemon(
    codex_home: PathBuf,
) -> Result<RestartOutcome, String> {
    use crate::modules::{cli_runtime, codex_account, codex_local_access};

    let profile = codex_home.clone();
    let (_lease, command, gateway_account_id, identity) = tokio::task::spawn_blocking(move || {
        if !RESTART_NOTICES
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .restartable
            .contains_key(&profile)
        {
            return Err("No restart notice for this Codex profile".to_string());
        }
        let lease =
            codex_account::try_acquire_profile_mutation_lease(&profile, "cli-daemon-restart")?;
        let gateway_account_id = RESTART_NOTICES
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .restartable
            .get(&profile)
            .cloned()
            .ok_or("No restart notice for this Codex profile")?;
        if let Some(account_id) = gateway_account_id.as_deref() {
            if !codex_local_access::profile_uses_provider_gateway_account(&profile, account_id) {
                return Err("The Codex profile's provider changed after this notice".to_string());
            }
        }
        let command = cli_runtime::build_resolved_cli_command()?;
        let identity = codex_account::read_official_oauth_identity(&profile);
        Ok::<_, String>((lease, command, gateway_account_id, identity))
    })
    .await
    .map_err(|error| error.to_string())??;
    if let Some(account_id) = gateway_account_id {
        if !daemon_is_listening(&codex_home).await {
            return Err("The Codex CLI daemon is no longer listening".into());
        }
        codex_local_access::ensure_provider_gateway_for_dir(&codex_home, &account_id).await?;
    }
    restart_daemon(command.into(), &codex_home).await?;
    // Windows cannot read back which workspace the new daemon loaded, so a
    // profile with an official sign-in is reported as unconfirmed.
    Ok(if identity.is_some() {
        RestartOutcome::WorkspaceUnconfirmed
    } else {
        RestartOutcome::Restarted
    })
}

async fn restart_daemon(
    command: tokio::process::Command,
    codex_home: &Path,
) -> Result<u32, String> {
    let previous_pid = daemon_peer_pid(codex_home)
        .await
        .ok_or("The Codex CLI daemon owner could not be confirmed")?;
    restart_daemon_from_pid(command, codex_home, previous_pid).await
}

async fn restart_daemon_from_pid(
    command: tokio::process::Command,
    codex_home: &Path,
    previous_pid: u32,
) -> Result<u32, String> {
    let pid = run_daemon_restart_command(command, codex_home).await?;
    if pid == previous_pid {
        return Err(RESTART_UNCONFIRMED.into());
    }
    let ready = daemon_peer_pid(codex_home).await == Some(pid);
    if !ready {
        return Err(RESTART_UNCONFIRMED.into());
    }
    Ok(pid)
}

async fn run_daemon_restart_command(
    mut command: tokio::process::Command,
    codex_home: &Path,
) -> Result<u32, String> {
    use std::process::Stdio;

    // Codex owns the graceful drain and startup deadlines. Killing this
    // command before the drain finishes can leave the old daemon stopped
    // without starting the replacement.
    let output = command
        .args(["app-server", "daemon", "restart"])
        .env("CODEX_HOME", codex_home)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!("Codex CLI exited with {}", output.status));
    }

    #[derive(serde::Deserialize)]
    struct ResultRow {
        status: String,
        pid: u32,
    }
    let result: ResultRow =
        serde_json::from_slice(&output.stdout).map_err(|_| RESTART_UNCONFIRMED.to_string())?;
    if result.status != "restarted" || result.pid == 0 {
        return Err(RESTART_UNCONFIRMED.into());
    }
    Ok(result.pid)
}

