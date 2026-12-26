#[cfg(test)]
mod app_path_config_guard_tests {
    use super::{app_path_matches_snapshot, normalize_windows_user_facing_path};

    #[test]
    fn detected_path_only_replaces_the_snapshot_it_was_detected_for() {
        assert!(app_path_matches_snapshot("", ""));
        assert!(app_path_matches_snapshot(" /old/path ", "/old/path"));
        assert!(!app_path_matches_snapshot("/manual/path", ""));
        assert!(!app_path_matches_snapshot("/new/path", "/old/path"));
    }

    #[test]
    fn strips_windows_extended_path_prefix_for_user_facing_paths() {
        assert_eq!(
            normalize_windows_user_facing_path(r"\\?\C:\Program Files\WindowsApps\ChatGPT.exe"),
            r"C:\Program Files\WindowsApps\ChatGPT.exe"
        );
        assert_eq!(
            normalize_windows_user_facing_path(r"\\?\UNC\server\share\app.exe"),
            r"\\server\share\app.exe"
        );
        assert_eq!(
            normalize_windows_user_facing_path(r"C:\Apps\Codex\ChatGPT.exe"),
            r"C:\Apps\Codex\ChatGPT.exe"
        );
        assert_eq!(
            normalize_windows_user_facing_path(r#"  "\\?\D:\Codex\ChatGPT.exe"  "#),
            r"D:\Codex\ChatGPT.exe"
        );
        assert_eq!(normalize_windows_user_facing_path("   "), "");
    }
}

fn find_antigravity_process_exe() -> Option<std::path::PathBuf> {
    let mut system = System::new();
    system.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_cmd(UpdateKind::OnlyIfNotSet),
    );

    let current_pid = std::process::id();

    for (pid, process) in system.processes() {
        let pid_u32 = pid.as_u32();
        if pid_u32 == current_pid {
            continue;
        }

        let name = process.name().to_string_lossy().to_lowercase();
        let exe_path = process
            .exe()
            .and_then(|p| p.to_str())
            .unwrap_or("")
            .to_lowercase();

        let args = process.cmd();
        let args_str = args
            .iter()
            .map(|arg| arg.to_string_lossy().to_lowercase())
            .collect::<Vec<String>>()
            .join(" ");

        let is_helper = args_str.contains("--type=")
            || name.contains("helper")
            || name.contains("plugin")
            || name.contains("renderer")
            || name.contains("gpu")
            || name.contains("crashpad")
            || name.contains("utility")
            || name.contains("audio")
            || name.contains("sandbox")
            || exe_path.contains("crashpad");

        let is_antigravity = is_windows_antigravity_ide_main_executable(&name, &exe_path);

        if is_antigravity && !is_helper {
            if let Some(exe) = process.exe() {
                return Some(exe.to_path_buf());
            }
        }
    }

    None
}

fn is_windows_antigravity_main_executable(name: &str, exe_path: &str) -> bool {
    (name == "antigravity ide.exe"
        || name == "antigravity.exe"
        || name == "antigravity-ide.exe"
        || exe_path.ends_with("\\antigravity ide.exe")
        || exe_path.ends_with("\\antigravity.exe")
        || exe_path.ends_with("\\antigravity-ide.exe"))
        && !exe_path.contains("crashpad")
}

fn is_windows_antigravity_ide_main_executable(name: &str, exe_path: &str) -> bool {
    (name == "antigravity ide.exe"
        || name == "antigravity-ide.exe"
        || exe_path.ends_with("\\antigravity ide.exe")
        || exe_path.ends_with("\\antigravity-ide.exe"))
        && !exe_path.contains("crashpad")
}

fn resolve_windows_antigravity_ide_custom_path(path_str: &str) -> Option<std::path::PathBuf> {
    let path = std::path::PathBuf::from(path_str);
    if path.is_file() {
        let lower = path.to_string_lossy().to_ascii_lowercase();
        if lower.ends_with("\\antigravity ide.exe") || lower.ends_with("\\antigravity-ide.exe") {
            return Some(path);
        }
        return None;
    }

    if path.is_dir() {
        for exe_name in ["Antigravity IDE.exe", "antigravity-ide.exe"] {
            let candidate = path.join(exe_name);
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }

    None
}

fn antigravity_install_root_from_executable(path: &Path) -> Option<PathBuf> {
    let parent = path.parent()?;
    Some(parent.to_path_buf())
}

pub(crate) fn antigravity_install_root_from_path(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        return antigravity_install_root_from_executable(path);
    }
    if path.is_dir() {
        return Some(path.to_path_buf());
    }
    None
}

pub fn detect_antigravity_exec_path() -> Option<std::path::PathBuf> {
    if let Some(path) = find_antigravity_process_exe() {
        return Some(path);
    }

    {
        let mut candidates: Vec<std::path::PathBuf> = Vec::new();
        if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
            let base = std::path::PathBuf::from(&local_appdata)
                .join("Programs")
                .join("Antigravity IDE");
            candidates.push(base.join("Antigravity IDE.exe"));
            candidates.push(base.join("antigravity-ide.exe"));
        }
        if let Ok(program_files) = std::env::var("PROGRAMFILES") {
            let base = std::path::PathBuf::from(&program_files).join("Antigravity IDE");
            candidates.push(base.join("Antigravity IDE.exe"));
            candidates.push(base.join("antigravity-ide.exe"));
        }
        if let Ok(program_files_x86) = std::env::var("PROGRAMFILES(X86)") {
            let base = std::path::PathBuf::from(&program_files_x86).join("Antigravity IDE");
            candidates.push(base.join("Antigravity IDE.exe"));
            candidates.push(base.join("antigravity-ide.exe"));
        }
        for candidate in candidates {
            if can_probe_passive_windows_path(&candidate.to_string_lossy()) && candidate.exists() {
                return Some(candidate);
            }
        }
        if let Some(path) = detect_windows_exec_path_by_signatures(
            "antigravity",
            &["Antigravity IDE.exe", "antigravity-ide.exe"],
            &["antigravity-ide"],
            &["antigravity-ide", "antigravity ide"],
            &["antigravity ide", "antigravity-ide"],
        ) {
            return Some(path);
        }
    }

    None
}

pub fn detect_antigravity_legacy_exec_path() -> Option<std::path::PathBuf> {
    {
        let mut candidates: Vec<std::path::PathBuf> = Vec::new();
        if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
            let base = std::path::PathBuf::from(local_appdata)
                .join("Programs")
                .join("Antigravity");
            candidates.push(base.join("Antigravity.exe"));
            candidates.push(base.join("Electron.exe"));
        }
        if let Ok(program_files) = std::env::var("PROGRAMFILES") {
            let base = std::path::PathBuf::from(program_files).join("Antigravity");
            candidates.push(base.join("Antigravity.exe"));
            candidates.push(base.join("Electron.exe"));
        }
        if let Ok(program_files_x86) = std::env::var("PROGRAMFILES(X86)") {
            let base = std::path::PathBuf::from(program_files_x86).join("Antigravity");
            candidates.push(base.join("Antigravity.exe"));
            candidates.push(base.join("Electron.exe"));
        }
        for candidate in candidates {
            if can_probe_passive_windows_path(&candidate.to_string_lossy()) && candidate.exists() {
                return Some(candidate);
            }
        }
        if let Some(path) = detect_windows_exec_path_by_signatures(
            "antigravity_legacy",
            &["Antigravity.exe", "antigravity.exe", "Electron.exe"],
            &["antigravity"],
            &["antigravity"],
            &["antigravity"],
        ) {
            return Some(path);
        }
    }

    None
}

/// Usual path of the Store desktop app below `InstallLocation`: the `Executable` of `Application Id="App"`
/// in `AppxManifest.xml`.
const CODEX_STORE_GUI_RELATIVE_EXE: &str = r"app\ChatGPT.exe";

/// Accepts only `ChatGPT.exe`, the main program of the Store app.
///
/// The package also has `app\Codex.exe` (another GUI program) and `app\resources\codex.exe` (the CLI);
/// neither starts the desktop app.
fn is_chatgpt_store_gui_exe(path: &std::path::Path) -> bool {
    // Take the last part after either separator.
    path.to_string_lossy()
        .rsplit(|value| value == '\\' || value == '/')
        .next()
        .is_some_and(|value| value.eq_ignore_ascii_case("ChatGPT.exe"))
}

/// Read only the PE headers. A desktop path must not resolve to a console CLI,
/// DLL or script merely because its filename exists.
pub(crate) fn windows_executable_has_gui_subsystem(path: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let check = || -> std::io::Result<bool> {
        let mut file = std::fs::File::open(path)?;
        let mut dos = [0u8; 64];
        file.read_exact(&mut dos)?;
        if &dos[..2] != b"MZ" {
            return Ok(false);
        }
        let offset = u32::from_le_bytes(dos[60..64].try_into().unwrap());
        file.seek(SeekFrom::Start(u64::from(offset)))?;
        let mut pe = [0u8; 94];
        file.read_exact(&mut pe)?;
        let magic = u16::from_le_bytes([pe[24], pe[25]]);
        let characteristics = u16::from_le_bytes([pe[22], pe[23]]);
        Ok(&pe[..4] == b"PE\0\0"
            && matches!(magic, 0x10b | 0x20b)
            && u16::from_le_bytes([pe[92], pe[93]]) == 2
            && characteristics & 0x2000 == 0)
    };
    check().unwrap_or(false)
}

fn is_usable_codex_windows_gui_path(path: &Path) -> bool {
    is_chatgpt_store_gui_exe(path) && windows_executable_has_gui_subsystem(path)
}

/// Reads the main `Executable` from `AppxManifest.xml` without assuming an Application Id.
fn appx_manifest_gui_executable(install_location: &std::path::Path) -> Option<String> {
    let bytes = std::fs::read(install_location.join("AppxManifest.xml")).ok()?;
    appx_manifest_gui_executable_from_text(&String::from_utf8_lossy(&bytes))
}

fn appx_manifest_gui_executable_from_text(text: &str) -> Option<String> {
    codex_manifest_gui_entry(text, |_| true).map(|(_, executable)| executable)
}

// The main app and a secondary mode (e.g. Skydive) can share ChatGPT.exe.
// Only launch parameters on Application itself select a different mode.
// Nested protocol handlers may have parameters even on the main app.
fn codex_manifest_gui_entry(
    text: &str,
    accepts_path: impl Fn(&str) -> bool,
) -> Option<(String, String)> {
    use quick_xml::{events::Event, Reader};
    let mut reader = Reader::from_str(text);
    let mut matched = None;
    loop {
        match reader.read_event().ok()? {
            Event::Start(element) | Event::Empty(element)
                if element.local_name().as_ref() == b"Application" =>
            {
                let mut id = None;
                let mut executable = None;
                let mut has_parameters = false;
                for attribute in element.attributes() {
                    let attribute = attribute.ok()?;
                    let value = attribute.decode_and_unescape_value(reader.decoder()).ok()?;
                    match attribute.key.as_ref() {
                        b"Id" => id = Some(value.into_owned()),
                        b"Executable" => executable = Some(value.into_owned()),
                        _ if attribute.key.local_name().as_ref() == b"Parameters" => {
                            has_parameters |= !value.trim().is_empty();
                        }
                        _ => {}
                    }
                }
                if let (Some(id), Some(executable)) = (id, executable) {
                    if !has_parameters
                        && !id.trim().is_empty()
                        && is_chatgpt_store_gui_exe(Path::new(&executable))
                        && !executable.contains(':')
                        && !executable.starts_with(['/', '\\'])
                        && !executable.split(['/', '\\']).any(|part| part == "..")
                        && accepts_path(&executable)
                    {
                        if matched.is_some() {
                            return None;
                        }
                        matched = Some((id, executable));
                    }
                }
            }
            Event::Eof => return matched,
            _ => {}
        }
    }
}

/// Finds the main program below `InstallLocation`; returns only `ChatGPT.exe`.
fn codex_store_gui_exe_in(install_location: &std::path::Path) -> Option<std::path::PathBuf> {
    if let Some(relative) = appx_manifest_gui_executable(install_location) {
        let candidate = install_location.join(relative.replace('/', "\\"));
        if is_chatgpt_store_gui_exe(&candidate) && candidate.is_file() {
            return Some(candidate);
        }
    }

    let fallback = install_location.join(CODEX_STORE_GUI_RELATIVE_EXE);
    if is_chatgpt_store_gui_exe(&fallback) && fallback.is_file() {
        return Some(fallback);
    }
    None
}

/// A Store build of Codex registered for the current user.
struct CodexStorePackage {
    family_name: String,
    install_location: std::path::PathBuf,
}

/// Store builds of Codex registered for the current user, stable first, then by version.
///
/// Reads the package registration only. Scanning WindowsApps is refused to normal users and may silently return nothing,
/// and the client need not be running. The PFN is included for the log.
fn codex_store_packages() -> Vec<CodexStorePackage> {
    let script = r#"$names = @('OpenAI.Codex', 'OpenAI.ChatGPT', 'OpenAI.ChatGPT-Desktop', 'OpenAI.CodexBeta')
$pkgs = @()
foreach ($name in $names) {
  $pkgs += @(Get-AppxPackage -Name $name -ErrorAction SilentlyContinue)
}
if ($pkgs.Count -eq 0) {
  $pkgs = @(Get-AppxPackage -ErrorAction SilentlyContinue |
    Where-Object {
      $_.PackageFamilyName -like 'OpenAI.Codex*' -or
      $_.PackageFamilyName -like 'OpenAI.ChatGPT*'
    })
}
$pkgs |
  Where-Object { $_.InstallLocation -and $_.PackageFamilyName } |
  Sort-Object -Property @{ Expression = { if ($_.Name -ieq 'OpenAI.CodexBeta') { 1 } else { 0 } } },
                        @{ Expression = { $_.Version }; Descending = $true } |
  ForEach-Object { Write-Output ([string]$_.PackageFamilyName + '|' + [string]$_.InstallLocation.Trim()) }"#;

    let mut packages = Vec::new();
    let Ok(output) =
        powershell_output_with_timeout(&["-Command", script], WINDOWS_PROCESS_PROBE_TIMEOUT)
    else {
        crate::modules::logger::log_warn(
            "[Path Detect] Không đọc được thông tin gói Microsoft Store (không gọi được PowerShell)",
        );
        return packages;
    };
    if !output.status.success() {
        crate::modules::logger::log_warn(&format!(
            "[Path Detect] Không đọc được thông tin gói Microsoft Store: status={}, stderr={}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
        return packages;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        let line = line.trim().trim_matches('"');
        if line.is_empty() {
            continue;
        }
        let Some((family_name, install_location)) = line.split_once('|') else {
            continue;
        };
        let family_name = family_name.trim();
        let install_location = install_location.trim();
        if family_name.is_empty() || install_location.is_empty() {
            continue;
        }
        packages.push(CodexStorePackage {
            family_name: family_name.to_string(),
            install_location: std::path::PathBuf::from(install_location),
        });
    }
    packages
}

/// Main program of the Store build registered for the current user; returns only `ChatGPT.exe`.
fn detect_codex_store_gui_exe() -> Option<std::path::PathBuf> {
    for package in codex_store_packages() {
        if let Some(exe) = codex_store_gui_exe_in(&package.install_location)
            .filter(|path| is_usable_codex_windows_gui_path(path))
        {
            crate::modules::logger::log_info(&format!(
                "[Path Detect] codex store hit: pfn={} install_location={} exe={}",
                package.family_name,
                package.install_location.to_string_lossy(),
                exe.to_string_lossy()
            ));
            return Some(exe);
        }
        crate::modules::logger::log_warn(&format!(
            "[Path Detect] Thư mục cài của gói {} không có ChatGPT.exe dùng được: {}",
            package.family_name,
            package.install_location.to_string_lossy()
        ));
    }
    None
}

const CODEX_MANAGED_STORE_LAUNCH_UNSAFE_PREFIX: &str = "CODEX_MANAGED_STORE_LAUNCH_UNSAFE:";

fn codex_managed_store_launch_unsafe_error(
    direct_error: &str,
    powershell_error: &str,
    diagnostics: &str,
) -> String {
    format!(
        "{}direct_error={}; powershell_error={}{}",
        CODEX_MANAGED_STORE_LAUNCH_UNSAFE_PREFIX,
        direct_error,
        powershell_error,
        if diagnostics.trim().is_empty() {
            String::new()
        } else {
            format!("; {}", diagnostics.trim())
        }
    )
}

pub(crate) fn detect_codex_exec_path() -> Option<std::path::PathBuf> {
    {
        // Uses only packages registered for the current user. Scanning WindowsApps is refused to normal users,
        // and the client need not be running.
        if let Some(path) = detect_codex_store_gui_exe() {
            return Some(path);
        }
    }

    None
}

fn normalized_windows_path_text(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase()
}

fn is_windowsapps_launch_path(path: &Path) -> bool {
    normalized_windows_path_text(path).contains("\\windowsapps\\")
}

fn is_legacy_codex_store_launch_path(path: &Path) -> bool {
    let normalized = normalized_windows_path_text(path);
    normalized.ends_with("\\codex.exe") && normalized.contains("\\windowsapps\\openai.codex_")
}

fn is_chatgpt_windows_launch_path(path: &Path) -> bool {
    normalized_windows_path_text(path).ends_with("\\chatgpt.exe")
}

fn should_migrate_legacy_codex_launch_path(current: &Path, detected: &Path) -> bool {
    is_legacy_codex_store_launch_path(current) && is_chatgpt_windows_launch_path(detected)
}

/// Only an old official Codex path needs the migration to ChatGPT.
///
/// `detect_codex_exec_path` may call PowerShell/Get-AppxPackage, which is slow, so migrated and custom paths skip it.
fn should_probe_legacy_codex_launch_path(current: &Path) -> bool {
    is_legacy_codex_store_launch_path(current)
}

fn migrate_legacy_codex_launch_path(custom_path: &str) -> Option<std::path::PathBuf> {
    let current_path = std::path::PathBuf::from(custom_path);
    if !should_probe_legacy_codex_launch_path(&current_path) {
        return None;
    }
    let detected = detect_codex_exec_path()?;
    if !should_migrate_legacy_codex_launch_path(&current_path, &detected) {
        return None;
    }

    update_app_path_in_config("codex", &detected, custom_path);
    crate::modules::logger::log_info(&format!(
        "[Path Detect] migrated legacy Codex launch path to ChatGPT: old={} new={}",
        current_path.to_string_lossy(),
        detected.to_string_lossy()
    ));
    Some(detected)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DesktopLaunchPath {
    pub configured_path: Option<String>,
    pub resolved_path: Option<std::path::PathBuf>,
    pub uses_configured_path: bool,
}

pub(crate) fn detect_preview_desktop_path(app: &str) -> Option<std::path::PathBuf> {
    match app {
        "antigravity" | "antigravity_ide" => detect_antigravity_exec_path(),
        "antigravity_legacy" => detect_antigravity_legacy_exec_path(),
        _ => None,
    }
}

pub(crate) fn inspect_preview_desktop_path(app: &str) -> Option<DesktopLaunchPath> {
    let current = config::get_user_config();
    let configured_path = normalize_custom_path(Some(match app {
        "antigravity" | "antigravity_ide" => &current.antigravity_app_path,
        "antigravity_legacy" => &current.antigravity_legacy_app_path,
        _ => return None,
    }));
    let configured_executable = configured_path.as_deref().and_then(|path| match app {
        _ => resolve_antigravity_configured_path(path, app == "antigravity_legacy"),
    });
    let uses_configured_path = configured_executable.is_some();
    let resolved_path = configured_executable.or_else(|| detect_preview_desktop_path(app));
    Some(DesktopLaunchPath {
        configured_path,
        resolved_path,
        uses_configured_path,
    })
}

fn resolve_antigravity_configured_path(custom: &str, legacy: bool) -> Option<std::path::PathBuf> {
    if !legacy {
        return resolve_windows_antigravity_ide_custom_path(custom);
    }
    let path = std::path::PathBuf::from(custom);
    let lower = custom.to_ascii_lowercase().replace(['-', '_'], " ");
    if lower.contains("antigravity ide") {
        return None;
    }
    let names = ["Antigravity.exe", "Electron.exe"];
    if path.is_file() {
        let known_name = path.file_name().is_some_and(|name| {
            names.iter().any(|exe| name.to_string_lossy().eq_ignore_ascii_case(exe))
        });
        return (known_name || lower.contains("antigravity")).then_some(path);
    }
    names.into_iter().map(|name| path.join(name)).find(|candidate| candidate.is_file())

}

fn resolve_antigravity_launch_path() -> Result<std::path::PathBuf, String> {
    inspect_preview_desktop_path("antigravity")
        .and_then(|path| path.resolved_path)
        .ok_or_else(|| app_path_missing_error("antigravity"))
}

pub fn ensure_antigravity_launch_path_configured() -> Result<(), String> {
    resolve_antigravity_launch_path().map(|_| ())
}

fn resolve_antigravity_legacy_launch_path() -> Result<std::path::PathBuf, String> {
    inspect_preview_desktop_path("antigravity_legacy")
        .and_then(|path| path.resolved_path)
        .ok_or_else(|| app_path_missing_error("antigravity_legacy"))
}

pub fn ensure_antigravity_legacy_launch_path_configured() -> Result<(), String> {
    resolve_antigravity_legacy_launch_path().map(|_| ())
}

pub fn ensure_codex_launch_path_configured() -> Result<(), String> {
    // A StartApps alias alone is not a usable desktop executable. Use the
    // same configured-path/registered-package resolver as the launch flow.
    return resolve_codex_launch_path().map(|_| ());

}

/// Finds the launch path of the Codex desktop app on Windows.
///
/// 1. A configured path that exists and is the main desktop program is used. CLI and helper programs are not accepted.
/// 2. Otherwise look up the Store package of the current user (PFN → InstallLocation → `Executable`) and save the result.
///    If an old folder remains after an update but no longer runs, the lookup is repeated after a failed start.
/// 3. Without a package, migrate an old Store path (`Codex.exe` → `ChatGPT.exe`).
///
/// Only the package registration is read, and only `ChatGPT.exe` is accepted.
fn resolve_codex_launch_path() -> Result<std::path::PathBuf, String> {
    let configured = config::get_user_config().codex_app_path;
    let configured_path = normalize_custom_path(Some(&configured)).map(std::path::PathBuf::from);

    if let Some(path) = configured_path.as_deref() {
        if is_usable_codex_windows_gui_path(path) {
            return Ok(path.to_path_buf());
        }
        crate::modules::logger::log_warn(&format!(
            "[Codex Start] Đường dẫn đã lưu không còn dùng được hoặc không phải chương trình chính, chuẩn bị dò lại: {}",
            path.to_string_lossy()
        ));
    }

    if let Some(detected) = detect_codex_store_gui_exe() {
        update_app_path_in_config("codex", &detected, &configured);
        crate::modules::logger::log_info(&format!(
            "[Codex Start] Đã tự dò và lưu đường dẫn mở Codex: {}",
            detected.to_string_lossy()
        ));
        return Ok(detected);
    }

    if let Some(migrated) = migrate_legacy_codex_launch_path(&configured) {
        return Ok(migrated);
    }

    Err(app_path_missing_error("codex"))
}

pub fn detect_and_save_app_path(app: &str, force: bool) -> Option<String> {
    detect_and_save_app_path_raw(app, force).map(|path| normalize_windows_user_facing_path(&path))
}

fn detect_and_save_app_path_raw(app: &str, force: bool) -> Option<String> {
    let current = config::get_user_config();
    match app {
        "antigravity" | "antigravity_ide" => {
            if !force && !current.antigravity_app_path.trim().is_empty() {
                return Some(current.antigravity_app_path);
            }
            if let Some(detected) = detect_antigravity_exec_path() {
                update_app_path_in_config("antigravity", &detected, &current.antigravity_app_path);
                return Some(config::get_user_config().antigravity_app_path);
            }
        }
        "antigravity_legacy" => {
            if !force && !current.antigravity_legacy_app_path.trim().is_empty() {
                return Some(current.antigravity_legacy_app_path);
            }
            if let Some(detected) = detect_antigravity_legacy_exec_path() {
                update_app_path_in_config("antigravity_legacy", &detected, &current.antigravity_legacy_app_path);
                return Some(config::get_user_config().antigravity_legacy_app_path);
            }
        }
        "codex" => {
            if !force && !current.codex_app_path.trim().is_empty() {
                if migrate_legacy_codex_launch_path(&current.codex_app_path).is_some() {
                    return Some(config::get_user_config().codex_app_path);
                }
                return Some(current.codex_app_path);
            }
            if let Some(detected) = detect_codex_exec_path() {
                update_app_path_in_config("codex", &detected, &current.codex_app_path);
                return Some(config::get_user_config().codex_app_path);
            }
        }
        _ => {}
    }
    None
}

pub fn is_pid_running(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let mut system = System::new();
    system.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_cmd(UpdateKind::OnlyIfNotSet),
    );
    let process = system.process(Pid::from(pid as usize));
    process.is_some()
}

fn extract_user_data_dir(args: &[std::ffi::OsString]) -> Option<String> {
    let tokens: Vec<String> = args
        .iter()
        .map(|arg| arg.to_string_lossy().to_string())
        .collect();
    let mut index = 0;
    while index < tokens.len() {
        let value = tokens[index].as_str();
        if let Some(rest) = value.strip_prefix("--user-data-dir=") {
            return Some(rest.to_string());
        }
        if value == "--user-data-dir" {
            index += 1;
            if index >= tokens.len() {
                return None;
            }
            let mut parts = Vec::new();
            while index < tokens.len() {
                let part = tokens[index].as_str();
                if part.starts_with("--") {
                    break;
                }
                parts.push(part);
                index += 1;
            }
            if !parts.is_empty() {
                return Some(parts.join(" "));
            }
            return None;
        }
        index += 1;
    }
    None
}

fn extract_user_data_dir_from_command_line(command_line: &str) -> Option<String> {
    let tokens = split_command_tokens(command_line);
    let mut index = 0;
    while index < tokens.len() {
        let token = tokens[index].as_str();
        if let Some(rest) = token.strip_prefix("--user-data-dir=") {
            if !rest.trim().is_empty() {
                return Some(rest.to_string());
            }
        }
        if token == "--user-data-dir" {
            index += 1;
            if index >= tokens.len() {
                return None;
            }
            let mut parts = Vec::new();
            while index < tokens.len() {
                let part = tokens[index].as_str();
                if part.starts_with("--") || is_env_token(part) {
                    break;
                }
                parts.push(part);
                index += 1;
            }
            if !parts.is_empty() {
                return Some(parts.join(" "));
            }
            return None;
        }
        index += 1;
    }
    None
}

fn split_command_tokens(command_line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;

    for ch in command_line.chars() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else {
                    current.push(ch);
                }
            }
            None => {
                if ch == '"' || ch == '\'' {
                    quote = Some(ch);
                } else if ch.is_whitespace() {
                    if !current.is_empty() {
                        tokens.push(current.clone());
                        current.clear();
                    }
                } else {
                    current.push(ch);
                }
            }
        }
    }

    if !current.is_empty() {
        tokens.push(current);
    }

    tokens
}

fn is_env_token(token: &str) -> bool {
    let (key, _) = match token.split_once('=') {
        Some(parts) => parts,
        None => return false,
    };
    if key.is_empty() {
        return false;
    }
    let mut chars = key.chars();
    let first = match chars.next() {
        Some(value) => value,
        None => return false,
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn normalize_path_for_compare(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let normalized_input = normalize_windows_user_facing_path(trimmed).replace('/', "\\");

    let resolved = std::fs::canonicalize(&normalized_input)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or(normalized_input);

    let resolved = normalize_windows_user_facing_path(&resolved);

    return resolved.to_lowercase();
}

fn is_windows_codex_helper<'a>(executable: &str, args: impl Iterator<Item = &'a str>) -> bool {
    let name = executable.rsplit(['\\', '/']).next().unwrap_or(executable);
    let helper_names = ["crashpad-handler.exe", "crashpad_handler.exe", "chrome_crashpad_handler.exe", "codex-helper.exe"];
    let helper_flags = ["--type", "--utility-sub-type", "--clientprocessid", "--node-ipc", "--crashpad-handler"];
    helper_names.iter().any(|helper| name.eq_ignore_ascii_case(helper))
        || args.take_while(|arg| *arg != "--").any(|arg| {
            let flag = arg.split_once('=').map_or(arg, |(flag, _)| flag);
            helper_flags.iter().any(|helper| flag.eq_ignore_ascii_case(helper))
        })
}

#[cfg(test)]
mod process_path_resolution_tests {
    use super::is_windows_codex_helper;

    #[test]
    fn windows_codex_helper_matches_flags_and_executable_names_only() {
        let exe = r"D:\sandbox\audio-app\ChatGPT.exe";
        assert!(!is_windows_codex_helper(
            exe,
            [r"D:\projects\gpu renderer", "--no-sandbox"].into_iter(),
        ));
        assert!(!is_windows_codex_helper(
            exe,
            ["--file=report --type=renderer"].into_iter()
        ));
        assert!(is_windows_codex_helper(
            exe,
            ["--type=renderer"].into_iter()
        ));
        assert!(is_windows_codex_helper(
            exe,
            ["--utility-sub-type=network"].into_iter()
        ));
        assert!(is_windows_codex_helper(
            r"D:\app\crashpad_handler.exe",
            std::iter::empty()
        ));
    }
}

fn is_helper_command_line(cmdline_lower: &str) -> bool {
    cmdline_lower.contains("--type=")
        || cmdline_lower.contains("helper")
        || cmdline_lower.contains("plugin")
        || cmdline_lower.contains("renderer")
        || cmdline_lower.contains("gpu")
        || cmdline_lower.contains("crashpad")
        || cmdline_lower.contains("utility")
        || cmdline_lower.contains("audio")
        || cmdline_lower.contains("sandbox")
        || cmdline_lower.contains("--node-ipc")
        || cmdline_lower.contains("--clientprocessid=")
        || cmdline_lower.contains("\\resources\\app\\extensions\\")
        || cmdline_lower.contains("/resources/app/extensions/")
}

