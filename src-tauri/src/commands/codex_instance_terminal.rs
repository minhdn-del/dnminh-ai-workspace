//! Terminal launch plans shared by Codex command previews and execution.

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CodexTerminalLaunchPlan {
    pub(crate) program: String,
    pub(crate) args: Vec<String>,
    pub(super) display_command: String,
    pub(super) terminal_name: String,
}

/// Whether Windows Terminal (`wt.exe`) is reachable on `PATH`.
///
/// Win11 ships `wt.exe` under `%LOCALAPPDATA%\Microsoft\WindowsApps` (on PATH by default).
/// Cockpit's `Command::spawn` uses `CreateProcess` directly and bypasses the OS default-terminal
/// redirection, so for `default_terminal = "system"` we probe for `wt.exe` and route through
/// Windows Terminal when available.
fn windows_terminal_available() -> bool {
    windows_terminal_available_on_paths(std::env::var_os("PATH"))
}

fn windows_terminal_available_on_paths(path: Option<std::ffi::OsString>) -> bool {
    let candidates = ["wt.exe", "wt"];
    let paths = path.as_deref();
    std::env::split_paths(paths.unwrap_or_default())
        .any(|dir| candidates.iter().any(|name| dir.join(name).is_file()))
}

fn resolve_windows_pwsh_executable(
    path: Option<std::ffi::OsString>,
    local_app_data: Option<std::ffi::OsString>,
    program_files: Option<std::ffi::OsString>,
) -> Option<std::path::PathBuf> {
    if let Some(candidate) =
        std::env::split_paths(path.as_deref().unwrap_or_else(|| std::ffi::OsStr::new("")))
            .map(|dir| dir.join("pwsh.exe"))
            .find(|candidate| candidate.is_file())
    {
        return Some(candidate);
    }
    if let Some(root) = local_app_data.as_deref() {
        let candidate = std::path::Path::new(root)
            .join("Microsoft")
            .join("WindowsApps")
            .join("pwsh.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Some(root) = program_files.as_deref() {
        let candidate = std::path::Path::new(root)
            .join("PowerShell")
            .join("7")
            .join("pwsh.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub(crate) fn windows_pwsh_executable() -> Option<std::path::PathBuf> {
    resolve_windows_pwsh_executable(
        std::env::var_os("PATH"),
        std::env::var_os("LOCALAPPDATA"),
        std::env::var_os("ProgramFiles"),
    )
}

pub(crate) fn windows_pwsh_available() -> bool {
    windows_pwsh_executable().is_some()
}

pub(crate) fn is_powershell_program(program: &str) -> bool {
    let name = program
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(program)
        .to_ascii_lowercase();
    matches!(name.as_str(), "powershell" | "powershell.exe" | "pwsh" | "pwsh.exe")
}

fn format_terminal_display_command(program: &str, args: &[String]) -> String {
    std::iter::once(program.to_string())
        .chain(args.iter().map(|arg| {
            if arg.is_empty() {
                "\"\"".to_string()
            } else if arg
                .chars()
                .any(|ch| ch.is_whitespace() || matches!(ch, '"' | '&' | '|' | ';'))
            {
                format!("\"{}\"", arg.replace('"', "\\\""))
            } else {
                arg.clone()
            }
        }))
        .collect::<Vec<_>>()
        .join(" ")
}

fn build_windows_codex_terminal_launch_plan(
    command: &str,
    terminal: &str,
) -> CodexTerminalLaunchPlan {
    let available = terminal.trim().eq_ignore_ascii_case("system") && windows_terminal_available();
    build_windows_codex_terminal_launch_plan_with_availability(command, terminal, available)
}

fn build_windows_codex_terminal_launch_plan_with_availability(
    command: &str,
    terminal: &str,
    windows_terminal_is_available: bool,
) -> CodexTerminalLaunchPlan {
    let normalized = terminal.trim().to_ascii_lowercase();
    // `system` honors OS default: prefer Windows Terminal when installed, else PowerShell.
    let use_windows_terminal =
        (normalized == "system" && windows_terminal_is_available) || normalized == "wt";
    let (program, args, terminal_name) = if normalized == "pwsh" {
        (
            "pwsh",
            vec!["-NoExit", "-Command", command],
            "PowerShell Core",
        )
    } else if normalized == "powershell" {
        (
            "powershell",
            vec!["-NoExit", "-Command", command],
            "PowerShell",
        )
    } else if normalized == "cmd" {
        (
            "cmd",
            vec![
                "/C",
                "start",
                "",
                "powershell",
                "-NoExit",
                "-Command",
                command,
            ],
            "Command Prompt",
        )
    } else if use_windows_terminal {
        (
            "wt",
            vec!["powershell", "-NoExit", "-Command", command],
            "Windows Terminal",
        )
    } else {
        (
            "powershell",
            vec!["-NoExit", "-Command", command],
            "PowerShell",
        )
    };
    let program = if normalized == "pwsh" {
        windows_pwsh_executable()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|| program.to_string())
    } else {
        program.to_string()
    };
    let args = args.into_iter().map(str::to_string).collect::<Vec<_>>();

    CodexTerminalLaunchPlan {
        display_command: format_terminal_display_command(&program, &args),
        program,
        args,
        terminal_name: terminal_name.to_string(),
    }
}

pub(crate) fn build_codex_terminal_launch_plan(
    command: &str,
    terminal: &str,
) -> Result<CodexTerminalLaunchPlan, String> {
    Ok(build_windows_codex_terminal_launch_plan(command, terminal))
}

pub(super) fn execute_codex_terminal_command(
    command: &str,
    terminal: &str,
) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    let plan = build_codex_terminal_launch_plan(command, terminal)?;

    let flags = if is_powershell_program(&plan.program) {
        0x00000010 // The user selected an interactive PowerShell window.
    } else {
        0x08000000
    };
    let child = Command::new(&plan.program)
        .args(&plan.args)
        .creation_flags(flags)
        .spawn()
        .map_err(|e| format!("Không mở được cửa sổ dòng lệnh ({}): {}", plan.terminal_name, e))?;
    drop(child);
    Ok(format!("Đã chạy lệnh Codex CLI trong {}", plan.terminal_name))
}

pub(super) fn powershell_cli_script(setup: &[String], binary: &str, script: &str) -> String {
    use super::powershell_quote;
    use base64::{engine::general_purpose::STANDARD, Engine};
    use std::path::Path;
    let mut commands = setup.to_vec();
    if let Some(dir) = Path::new(binary).parent().filter(|dir| dir.is_absolute()) {
        commands.push(format!(
            "$env:Path = {} + ';' + $env:Path",
            powershell_quote(&dir.to_string_lossy())
        ));
    }
    commands.push(script.to_owned());
    let encoded = STANDARD.encode(
        commands
            .join("\n")
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    );
    format!("powershell -NoProfile -EncodedCommand {encoded}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_system_terminal_falls_back_to_powershell_when_wt_is_unavailable() {
        let plan =
            build_windows_codex_terminal_launch_plan_with_availability("codex", "system", false);

        assert_eq!(plan.program, "powershell");
        assert_eq!(plan.args, ["-NoExit", "-Command", "codex"]);
        assert_eq!(plan.terminal_name, "PowerShell");
    }

    #[test]
    fn windows_system_terminal_uses_windows_terminal_when_available() {
        let plan =
            build_windows_codex_terminal_launch_plan_with_availability("codex", "system", true);

        assert_eq!(plan.program, "wt");
        assert_eq!(plan.args, ["powershell", "-NoExit", "-Command", "codex"]);
        assert_eq!(plan.terminal_name, "Windows Terminal");

        let explicit_powershell =
            build_windows_codex_terminal_launch_plan_with_availability("codex", "powershell", true);
        assert_eq!(explicit_powershell.program, "powershell");
    }

    #[test]
    fn windows_terminal_launch_plans_match_explicit_user_choice() {
        let powershell = build_windows_codex_terminal_launch_plan("codex", "PowerShell");
        assert_eq!(powershell.program, "powershell");
        assert_eq!(powershell.args, ["-NoExit", "-Command", "codex"]);

        let legacy_powershell = build_windows_codex_terminal_launch_plan("codex", "powershell");
        assert_eq!(legacy_powershell.program, "powershell");
        assert_eq!(legacy_powershell.terminal_name, "PowerShell");

        let pwsh = build_windows_codex_terminal_launch_plan("codex", "pwsh");
        assert!(pwsh.program.to_ascii_lowercase().contains("pwsh"));
        assert_eq!(pwsh.terminal_name, "PowerShell Core");
        assert_eq!(pwsh.args, ["-NoExit", "-Command", "codex"]);

        let windows_terminal = build_windows_codex_terminal_launch_plan("codex", "wt");
        assert_eq!(windows_terminal.program, "wt");
        assert_eq!(
            windows_terminal.args,
            ["powershell", "-NoExit", "-Command", "codex"]
        );

        let cmd = build_windows_codex_terminal_launch_plan("codex", "cmd");
        assert_eq!(cmd.program, "cmd");
        assert_eq!(
            cmd.args,
            [
                "/C",
                "start",
                "",
                "powershell",
                "-NoExit",
                "-Command",
                "codex",
            ]
        );
    }

    #[test]
    fn windows_terminal_probe_detects_wt_exe_on_path() {
        let temp = std::env::temp_dir().join(format!("cockpit-wt-probe-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp).expect("create temp dir");
        std::fs::write(temp.join("wt.exe"), b"placeholder").expect("write wt.exe stub");

        // Build a synthetic PATH-like OsString containing the temp dir. split_paths uses ';' as
        // the separator on Windows. This never touches the real process environment, so it is
        // safe to run alongside other tests.
        let synthetic_path =
            std::env::join_paths(std::iter::once(temp.as_path())).expect("join synthetic path");

        let detected = windows_terminal_available_on_paths(Some(synthetic_path));

        let _ = std::fs::remove_dir_all(&temp);
        assert!(detected, "wt.exe on PATH should be detected");
    }

    #[test]
    fn windows_terminal_probe_returns_false_when_wt_absent() {
        let temp =
            std::env::temp_dir().join(format!("cockpit-wt-probe-empty-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp).expect("create temp dir");

        let synthetic_path =
            std::env::join_paths(std::iter::once(temp.as_path())).expect("join synthetic path");

        let detected = windows_terminal_available_on_paths(Some(synthetic_path));

        let _ = std::fs::remove_dir_all(&temp);
        assert!(
            !detected,
            "wt.exe absent from the controlled PATH should not be detected"
        );
    }

    #[test]
    fn windows_terminal_probe_returns_false_when_path_unset() {
        assert!(
            !windows_terminal_available_on_paths(None),
            "missing PATH should never report Windows Terminal available"
        );
    }

    #[test]
    fn powershell_program_detection_accepts_resolved_pwsh_paths() {
        assert!(is_powershell_program("pwsh"));
        assert!(is_powershell_program("PowerShell"));
        assert!(is_powershell_program(r"C:\Program Files\PowerShell\7\pwsh.exe"));
        assert!(!is_powershell_program("cmd.exe"));
    }

    #[test]
    fn pwsh_resolver_finds_store_execution_alias_outside_path() {
        let root =
            std::env::temp_dir().join(format!("cockpit-pwsh-probe-{}", uuid::Uuid::new_v4()));
        let windows_apps = root.join("Microsoft").join("WindowsApps");
        std::fs::create_dir_all(&windows_apps).expect("create temp dir");
        let pwsh = windows_apps.join("pwsh.exe");
        std::fs::write(&pwsh, b"").expect("create pwsh probe");

        let found =
            resolve_windows_pwsh_executable(None, Some(root.clone().into_os_string()), None);

        assert_eq!(found.as_deref(), Some(pwsh.as_path()));
        let _ = std::fs::remove_dir_all(&root);
    }
}
