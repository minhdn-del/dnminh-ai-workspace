fn utf8_command_output_snippet(bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?.trim();
    if text.is_empty() {
        None
    } else {
        Some(summarize_text_for_process_log(text, 240))
    }
}

fn format_kill_command_failure(
    pid: u32,
    command: &str,
    status: ExitStatus,
    stderr: &[u8],
    stdout: &[u8],
) -> String {
    let detail =
        utf8_command_output_snippet(stderr).or_else(|| utf8_command_output_snippet(stdout));
    match detail {
        Some(detail) => format!(
            "pid {}: {} failed with status {}: {}",
            pid, command, status, detail
        ),
        None => format!("pid {}: {} failed with status {}", pid, command, status),
    }
}

pub enum AntigravityCloseMode {
    Restart,
    Stop,
}

/// Close managed Antigravity IDE instances, matched by user-data-dir (the default one included)
pub fn close_antigravity_instances(
    user_data_dirs: &[String],
    timeout_secs: u64,
    mode: AntigravityCloseMode,
) -> Result<(), String> {
    let _ = timeout_secs;
    let default_dir = crate::modules::instance::get_default_user_data_dir()
        .ok()
        .map(|value| normalize_path_for_compare(&value.to_string_lossy()))
        .filter(|value| !value.is_empty());
    crate::modules::logger::log_info(&format!(
        "[AG Close] default_dir={}",
        default_dir
            .as_deref()
            .map(|value| summarize_text_for_process_log(value, 96))
            .unwrap_or_else(|| "-".to_string())
    ));
    let collect_dirs = user_data_dirs.to_vec();
    let collect_default_dir = default_dir.clone();
    let remaining_dirs = user_data_dirs.to_vec();
    let remaining_default_dir = default_dir.clone();
    let graceful = matches!(mode, AntigravityCloseMode::Stop);
    close_managed_instances_common(
        "AG Close",
        "Đang đóng các phiên bản Antigravity IDE do Workspace quản lý...",
        "Không có thư mục phiên bản Antigravity IDE nào để đóng",
        "Phiên bản Antigravity IDE do Workspace quản lý không chạy, không cần đóng",
        "Antigravity IDE do Workspace quản lý ",
        "Không đóng được phiên bản Antigravity IDE do Workspace quản lý, hãy tự đóng rồi thử lại",
        user_data_dirs,
        timeout_secs,
        close_pids,
        move || {
            collect_antigravity_process_entries_for_managed_dirs(
                &collect_dirs,
                collect_default_dir.as_deref(),
            )
        },
        |entries, target_dirs| {
            select_main_pids_by_target_dirs(entries, target_dirs, default_dir.as_deref())
        },
        |target_dirs| {
            filter_entries_by_target_dirs(
                collect_antigravity_process_entries_for_managed_dirs(
                    &remaining_dirs,
                    remaining_default_dir.as_deref(),
                ),
                target_dirs,
                default_dir.as_deref(),
            )
        },
        graceful.then_some(request_antigravity_graceful_close as fn(u32)),
        graceful.then_some(2),
        Some(log_antigravity_process_details_for_pids as fn(&[u32])),
    )
}

pub fn close_antigravity_legacy_instances(
    user_data_dirs: &[String],
    default_user_data_dir: &str,
    timeout_secs: u64,
    mode: AntigravityCloseMode,
) -> Result<(), String> {
    let _ = timeout_secs;
    let default_dir =
        Some(normalize_path_for_compare(default_user_data_dir)).filter(|value| !value.is_empty());
    crate::modules::logger::log_info(&format!(
        "[AG Legacy Close] default_dir={}",
        default_dir
            .as_deref()
            .map(|value| summarize_text_for_process_log(value, 96))
            .unwrap_or_else(|| "-".to_string())
    ));
    let graceful = matches!(mode, AntigravityCloseMode::Stop);
    close_managed_instances_common(
        "AG Legacy Close",
        "Đang đóng các phiên bản Antigravity do Workspace quản lý...",
        "Không có thư mục phiên bản Antigravity nào để đóng",
        "Phiên bản Antigravity do Workspace quản lý không chạy, không cần đóng",
        "Antigravity do Workspace quản lý ",
        "Không đóng được phiên bản Antigravity do Workspace quản lý, hãy tự đóng rồi thử lại",
        user_data_dirs,
        timeout_secs,
        close_pids,
        collect_antigravity_legacy_process_entries,
        |entries, target_dirs| {
            select_main_pids_by_target_dirs(entries, target_dirs, default_dir.as_deref())
        },
        |target_dirs| {
            filter_entries_by_target_dirs(
                collect_antigravity_legacy_process_entries(),
                target_dirs,
                default_dir.as_deref(),
            )
        },
        graceful.then_some(request_antigravity_graceful_close as fn(u32)),
        graceful.then_some(2),
        Some(log_antigravity_process_details_for_pids as fn(&[u32])),
    )
}

fn request_antigravity_graceful_close(pid: u32) {
    if pid == 0 || !is_pid_running(pid) {
        return;
    }

    use std::os::windows::process::CommandExt;

    crate::modules::logger::log_info(&format!(
        "[AG Close] graceful taskkill start pid={}",
        pid
    ));
    let output = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T"])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .output();
    match output {
        Ok(value) => {
            if value.status.success() {
                crate::modules::logger::log_info(&format!(
                    "[AG Close] graceful taskkill success pid={} status={}",
                    pid, value.status
                ));
            } else {
                crate::modules::logger::log_warn(&format!(
                    "[AG Close] graceful taskkill failed pid={} status={}",
                    pid, value.status
                ));
            }
        }
        Err(err) => {
            crate::modules::logger::log_warn(&format!(
                "[AG Close] graceful taskkill error pid={} err={}",
                pid, err
            ));
        }
    }

}

pub fn close_pid(pid: u32, timeout_secs: u64) -> Result<(), String> {
    if pid == 0 {
        return Err("PID không hợp lệ nên không đóng được tiến trình".to_string());
    }
    if !is_pid_running(pid) {
        return Ok(());
    }

    let close_error = send_close_signal(pid);
    if wait_pids_exit(&[pid], timeout_secs) {
        Ok(())
    } else {
        Err(crate::modules::windows_operation::format_error(
            "stop_process",
            "Không đóng được tiến trình của phiên bản",
            close_error
                .as_deref()
                .unwrap_or("Tiến trình vẫn chạy sau khi hết thời gian chờ"),
            None,
            &[pid],
            true,
            true,
            true,
        ))
    }
}

/// Request a normal Windows app shutdown before falling back to force close.
fn request_desktop_graceful_close(pid: u32, log_prefix: &str) -> bool {
    if pid == 0 || !is_pid_running(pid) {
        return true;
    }

    use crate::modules::windows_operation::{taskkill_accepted_or_targets_exited, taskkill_args};

    crate::modules::logger::log_info(&format!(
        "[{log_prefix}] graceful taskkill start pid={}",
        pid
    ));
    let output = crate::modules::process_timeout::output_with_timeout(
        Command::new("taskkill").args(taskkill_args(&[pid], false, false)),
        Duration::from_secs(10),
    );
    match output {
        Ok(value) => {
            if taskkill_accepted_or_targets_exited(value.status.success(), || is_pid_running(pid)) {
                crate::modules::logger::log_info(&format!(
                    "[{log_prefix}] graceful taskkill success pid={} status={}",
                    pid, value.status
                ));
                true
            } else {
                crate::modules::logger::log_warn(&format!(
                    "[{log_prefix}] graceful taskkill failed pid={} status={}",
                    pid, value.status
                ));
                false
            }
        }
        Err(_) if !is_pid_running(pid) => true,
        Err(err) => {
            crate::modules::logger::log_warn(&format!(
                "[{log_prefix}] graceful taskkill error pid={} err={}",
                pid, err
            ));
            false
        }
    }
}

fn send_close_signal(pid: u32) -> Option<String> {
    send_close_signal_with_tree(pid, true)
}

fn send_close_signal_with_tree(pid: u32, include_tree: bool) -> Option<String> {
    if pid == 0 || !is_pid_running(pid) {
        return None;
    }

    use crate::modules::windows_operation::{taskkill_accepted_or_targets_exited, taskkill_args};
    use std::os::windows::process::CommandExt;

    crate::modules::logger::log_info(&format!("[AG Close] taskkill start pid={}", pid));
    let mut command = Command::new("taskkill");
    command.args(taskkill_args(&[pid], true, include_tree));
    let output = if include_tree {
        command.creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null()).output()
    } else {
        crate::modules::process_timeout::output_with_timeout(&mut command, Duration::from_secs(10))
    };
    match output {
        Ok(value) => {
            if taskkill_accepted_or_targets_exited(value.status.success(), || is_pid_running(pid)) {
                crate::modules::logger::log_info(&format!(
                    "[AG Close] taskkill success pid={} status={}",
                    pid, value.status
                ));
                return None;
            } else {
                let stderr = String::from_utf8_lossy(&value.stderr);
                let stdout = String::from_utf8_lossy(&value.stdout);
                crate::modules::logger::log_warn(&format!(
                    "[AG Close] taskkill failed pid={} status={} stderr={} stdout={}",
                    pid,
                    value.status,
                    stderr.trim(),
                    stdout.trim()
                ));
                return Some(format_kill_command_failure(
                    pid,
                    "taskkill",
                    value.status,
                    &value.stderr,
                    &value.stdout,
                ));
            }
        }
        Err(_) if !is_pid_running(pid) => return None,
        Err(err) => {
            crate::modules::logger::log_warn(&format!(
                "[AG Close] taskkill error pid={} err={}",
                pid, err
            ));
            return Some(format!("pid {}: taskkill failed: {}", pid, err));
        }
    }

}

fn log_antigravity_process_details_for_pids(pids: &[u32]) {
    if pids.is_empty() {
        return;
    }
    let mut unique = pids.to_vec();
    unique.sort();
    unique.dedup();
    let pid_list = unique
        .iter()
        .map(|pid| pid.to_string())
        .collect::<Vec<String>>()
        .join(",");
    let script = format!(
        "$ids=@({}); Get-CimInstance Win32_Process -Filter \"Name='Antigravity IDE.exe' OR Name='Antigravity.exe'\" | Where-Object {{$ids -contains $_.ProcessId}} | ForEach-Object {{ \"$($_.ProcessId)|$($_.ParentProcessId)|$($_.CommandLine)\" }}",
        pid_list
    );
    match powershell_output(&["-Command", &script]) {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if stdout.trim().is_empty() {
                crate::modules::logger::log_warn(&format!(
                    "[AG Close] remaining pid details not found for {}",
                    summarize_pid_list_for_log(&unique)
                ));
            } else {
                for line in stdout.lines().filter(|line| !line.trim().is_empty()) {
                    crate::modules::logger::log_warn(&format!(
                        "[AG Close] remaining_pid_detail {}",
                        summarize_text_for_process_log(line.trim(), 240)
                    ));
                }
            }
        }
        Err(err) => {
            crate::modules::logger::log_warn(&format!(
                "[AG Close] read remaining pid details failed: {}",
                err
            ));
        }
    }
}

fn wait_pids_exit(pids: &[u32], timeout_secs: u64) -> bool {
    if pids.is_empty() {
        return true;
    }
    let start = std::time::Instant::now();
    loop {
        let mut any_alive = false;
        for pid in pids {
            if *pid != 0 && is_pid_running(*pid) {
                any_alive = true;
                break;
            }
        }
        if !any_alive {
            return true;
        }
        if start.elapsed() >= Duration::from_secs(timeout_secs) {
            return false;
        }
        thread::sleep(Duration::from_millis(120));
    }
}

fn collect_running_pids(pids: &[u32]) -> Vec<u32> {
    let mut remaining: Vec<u32> = pids
        .iter()
        .copied()
        .filter(|pid| *pid != 0 && is_pid_running(*pid))
        .collect();
    remaining.sort();
    remaining.dedup();
    remaining
}

fn close_pids(pids: &[u32], timeout_secs: u64) -> Result<(), String> {
    close_pids_with_signal(pids, timeout_secs, send_close_signal)
}

fn close_pids_with_signal(
    pids: &[u32],
    timeout_secs: u64,
    send_signal: fn(u32) -> Option<String>,
) -> Result<(), String> {
    if pids.is_empty() {
        return Ok(());
    }
    let mut targets: Vec<u32> = pids
        .iter()
        .copied()
        .filter(|pid| *pid != 0 && is_pid_running(*pid))
        .collect();
    targets.sort();
    targets.dedup();
    if targets.is_empty() {
        return Ok(());
    }
    crate::modules::logger::log_info(&format!(
        "[ClosePids] targets={}, timeout_secs={}",
        summarize_pid_list_for_log(&targets),
        timeout_secs
    ));

    let close_errors = targets
        .iter()
        .filter_map(|pid| send_signal(*pid))
        .collect::<Vec<_>>();

    if wait_pids_exit(&targets, timeout_secs) {
        crate::modules::logger::log_info(&format!(
            "[ClosePids] all exited, targets={}",
            summarize_pid_list_for_log(&targets)
        ));
        Ok(())
    } else {
        let remaining: Vec<u32> = targets
            .iter()
            .copied()
            .filter(|pid| is_pid_running(*pid))
            .collect();
        crate::modules::logger::log_error(&format!(
            "[ClosePids] timeout, remaining={}",
            summarize_pid_list_for_log(&remaining)
        ));
        let original_reason = if close_errors.is_empty() {
            format!(
                "Tiến trình vẫn chạy sau khi hết thời gian chờ: pids={}",
                summarize_pid_list_for_log(&remaining)
            )
        } else {
            close_errors.join(" | ")
        };
        Err(crate::modules::windows_operation::format_error(
            "stop_process",
            "Không đóng được tiến trình của phiên bản",
            &original_reason,
            None,
            &remaining,
            true,
            true,
            true,
        ))
    }
}

pub fn close_processes_by_exact_exe_paths(
    exe_paths: &[std::path::PathBuf],
    timeout_secs: u64,
) -> Result<usize, String> {
    let mut candidates: Vec<(String, String, String)> = Vec::new();
    let mut expected_paths = HashSet::new();
    let mut process_names = HashSet::new();
    for path in exe_paths {
        let raw_path = path.to_string_lossy().to_string();
        let normalized = normalize_path_for_compare(&raw_path);
        if normalized.is_empty() {
            continue;
        }
        let Some(file_name) = path
            .file_name()
            .map(|value| value.to_string_lossy().trim().to_string())
            .filter(|value| !value.is_empty())
        else {
            continue;
        };
        expected_paths.insert(normalized.clone());
        process_names.insert(file_name.to_ascii_lowercase());
        candidates.push((raw_path, normalized, file_name));
    }

    if candidates.is_empty() {
        return Ok(0);
    }

    let current_pid = std::process::id();
    let mut pids = Vec::new();
    for (raw_path, _, process_name) in &candidates {
        let script = build_windows_path_filtered_process_probe_script(process_name, raw_path);
        match powershell_output_with_timeout(
            &["-NoProfile", "-Command", &script],
            WINDOWS_PROCESS_PROBE_TIMEOUT,
        ) {
            Ok(output) if output.status.success() => {
                for line in String::from_utf8_lossy(&output.stdout).lines() {
                    let line = line.trim();
                    if line.is_empty() {
                        continue;
                    }
                    let mut parts = line.splitn(2, '|');
                    let pid_str = parts.next().unwrap_or("").trim();
                    let Ok(pid) = pid_str.parse::<u32>() else {
                        continue;
                    };
                    if pid != current_pid {
                        pids.push(pid);
                    }
                }
            }
            Ok(output) => {
                crate::modules::logger::log_warn(&format!(
                    "[CloseByExe] PowerShell probe failed: name={} status={} stderr={}",
                    process_name,
                    output.status,
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
            }
            Err(err) => {
                crate::modules::logger::log_warn(&format!(
                    "[CloseByExe] PowerShell probe error: name={} err={}",
                    process_name, err
                ));
            }
        }
    }

    let mut system = System::new();
    system.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_cmd(UpdateKind::OnlyIfNotSet),
    );
    for (pid, process) in system.processes() {
        let pid_u32 = pid.as_u32();
        if pid_u32 == current_pid {
            continue;
        }
        let process_name = process.name().to_string_lossy().to_ascii_lowercase();
        if !process_names.contains(&process_name) {
            continue;
        }
        let (resolved_exe, _) = resolve_windows_process_exe_for_match(process);
        if let Some(resolved_exe) = resolved_exe {
            if expected_paths.contains(&resolved_exe) {
                pids.push(pid_u32);
            }
        }
    }

    pids.sort();
    pids.dedup();
    if pids.is_empty() {
        return Ok(0);
    }
    crate::modules::logger::log_info(&format!(
        "[CloseByExe] closing exact-path processes: targets={}, paths={:?}",
        summarize_pid_list_for_log(&pids),
        candidates
            .iter()
            .map(|(_, normalized, _)| summarize_text_for_process_log(normalized, 160))
            .collect::<Vec<_>>()
    ));
    close_pids(&pids, timeout_secs)?;
    Ok(pids.len())

}

pub fn normalize_actual_path_case(path: &std::path::Path) -> std::path::PathBuf {
    use std::fs;
    if let Ok(canonical) = fs::canonicalize(path) {
        let path_str = canonical.to_string_lossy().to_string();
        let stripped = if path_str.to_lowercase().starts_with("\\\\?\\unc\\") {
            format!("\\\\{}", &path_str[8..])
        } else if path_str.to_lowercase().starts_with("\\\\?\\") {
            path_str[4..].to_string()
        } else {
            path_str
        };
        std::path::PathBuf::from(stripped)
    } else {
        path.to_path_buf()
    }
}

/// Start the Antigravity IDE with the account's own proxy (None uses the global one).
pub fn start_antigravity_with_args_proxy(
    user_data_dir: &str,
    extra_args: &[String],
    egress_proxy_url: Option<&str>,
) -> Result<u32, String> {
    crate::modules::logger::log_info("Đang mở Antigravity IDE...");

    let launch_path = resolve_antigravity_launch_path()?;

    use std::os::windows::process::CommandExt;

    let launch_path = normalize_actual_path_case(&launch_path);
    let mut cmd = Command::new(&launch_path);
    if let Some(parent) = launch_path.parent() {
        cmd.current_dir(parent);
    }
    apply_antigravity_proxy_env_to_command(&mut cmd, egress_proxy_url);
    if should_detach_child() {
        cmd.creation_flags(0x08000000 | CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS); // CREATE_NO_WINDOW | detached
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
    } else {
        cmd.creation_flags(0x08000000);
    }
    if !user_data_dir.trim().is_empty() {
        cmd.arg("--user-data-dir");
        cmd.arg(user_data_dir.trim());
    }
    cmd.arg("--reuse-window");
    for arg in extra_args {
        if !arg.trim().is_empty() {
            cmd.arg(arg);
        }
    }
    let child = spawn_command_with_trace(&mut cmd)
        .map_err(|e| format!("Không mở được Antigravity IDE: {}", e))?;
    crate::modules::logger::log_info(&format!(
        "Đã mở Antigravity IDE: {}",
        launch_path.to_string_lossy()
    ));
    return Ok(child.id());

}

/// Start the Antigravity desktop app with the account's own proxy (None uses the global one).
pub fn start_antigravity_legacy_with_args_proxy(
    user_data_dir: &str,
    extra_args: &[String],
    egress_proxy_url: Option<&str>,
) -> Result<u32, String> {
    crate::modules::antigravity_composer_status::launch(user_data_dir, extra_args, |args| {
        start_antigravity_legacy_process(user_data_dir, args, egress_proxy_url)
    })
}

fn start_antigravity_legacy_process(
    user_data_dir: &str,
    extra_args: &[String],
    egress_proxy_url: Option<&str>,
) -> Result<u32, String> {
    crate::modules::logger::log_info("Đang mở Antigravity...");

    let launch_path = resolve_antigravity_legacy_launch_path()?;

    use std::os::windows::process::CommandExt;

    let launch_path = normalize_actual_path_case(&launch_path);
    let mut cmd = Command::new(&launch_path);
    if let Some(parent) = launch_path.parent() {
        cmd.current_dir(parent);
    }
    apply_antigravity_proxy_env_to_command(&mut cmd, egress_proxy_url);
    if should_detach_child() {
        cmd.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
    } else {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    if user_data_dir.trim().is_empty() {
        cmd.arg("--reuse-window").args(extra_args);
    } else {
        let positional_start = extra_args
            .iter()
            .position(|arg| arg == "--")
            .unwrap_or(extra_args.len());
        cmd.args(&extra_args[..positional_start])
            .arg(format!("--user-data-dir={}", user_data_dir.trim()))
            .args(&extra_args[positional_start..]);
    }
    let child = spawn_command_with_trace(&mut cmd)
        .map_err(|e| format!("Không mở được Antigravity: {}", e))?;
    crate::modules::logger::log_info(&format!(
        "Đã mở Antigravity: {}",
        launch_path.to_string_lossy()
    ));
    return Ok(child.id());

}

pub fn collect_codex_app_server_pids_for_profile(_profile_dir: &Path) -> Vec<u32> {
    Vec::new()
}

fn collect_codex_process_entries_from_powershell(
    expected_exe_path: &str,
) -> Vec<(u32, Option<String>)> {
    try_collect_codex_process_entries_from_powershell(expected_exe_path).unwrap_or_default()
}

fn codex_process_probe_script(expected_exe_path: &str) -> String {
    let expected = escape_powershell_single_quoted(expected_exe_path);
    format!(
        r#"$ErrorActionPreference = 'Stop';
$expectedRaw='{expected}';
function Normalize-ExePath([string]$path) {{
  if ([string]::IsNullOrWhiteSpace($path)) {{ return $null }}
  $value = $path.Trim().Trim('"')
  $value = [Environment]::ExpandEnvironmentVariables($value)
  if ($value.StartsWith('\\?\UNC\', [System.StringComparison]::OrdinalIgnoreCase)) {{
    $value = '\\' + $value.Substring(8)
  }} elseif ($value.StartsWith('\\?\', [System.StringComparison]::OrdinalIgnoreCase)) {{
    $value = $value.Substring(4)
  }}
  $value = $value -replace '/', '\'
  try {{ $value = [System.IO.Path]::GetFullPath($value) }} catch {{}}
  if ($value.StartsWith('\\?\UNC\', [System.StringComparison]::OrdinalIgnoreCase)) {{
    $value = '\\' + $value.Substring(8)
  }} elseif ($value.StartsWith('\\?\', [System.StringComparison]::OrdinalIgnoreCase)) {{
    $value = $value.Substring(4)
  }}
  return $value.ToLowerInvariant()
}}
function Get-ExePathFromCmdLine([string]$cmdline) {{
  if ([string]::IsNullOrWhiteSpace($cmdline)) {{ return $null }}
  $value = $cmdline.Trim()
  if ($value.StartsWith('"')) {{
    $end = $value.IndexOf('"', 1)
    if ($end -gt 1) {{ return $value.Substring(1, $end - 1) }}
  }}
  $exeMatch = [regex]::Match($value, '^[^""]+?\.exe', [System.Text.RegularExpressions.RegexOptions]::IgnoreCase)
  if ($exeMatch.Success) {{ return $exeMatch.Value.Trim() }}
  $space = $value.IndexOf(' ')
  if ($space -gt 0) {{ return $value.Substring(0, $space) }}
  return $value
}}
$expected = Normalize-ExePath $expectedRaw
if ([string]::IsNullOrWhiteSpace($expected)) {{ throw 'Invalid Codex executable path' }}
function Get-WindowsAppsFamily([string]$path) {{
  if (-not $path) {{ return $null }}
  $lower = $path.ToLowerInvariant()
  $marker = '\windowsapps\'
  $at = $lower.IndexOf($marker)
  if ($at -lt 0) {{ return $null }}
  $after = $lower.Substring($at + $marker.Length)
  $packageDir = ($after -split '\\')[0]
  $family = ($packageDir -split '_')[0]
  if ([string]::IsNullOrWhiteSpace($family)) {{ return $null }}
  return $family
}}
function Test-CodexExeMatch([string]$exe, [string]$expected) {{
  if (-not $exe -or -not $expected) {{ return $false }}
  if ($exe -eq $expected) {{ return $true }}
  $exeFamily = Get-WindowsAppsFamily $exe
  $expectedFamily = Get-WindowsAppsFamily $expected
  if (-not $exeFamily -or -not $expectedFamily) {{ return $false }}
  if ($exeFamily -ne $expectedFamily) {{ return $false }}
  $exeFile = Split-Path -Leaf $exe
  $expectedFile = Split-Path -Leaf $expected
  if (-not $exeFile) {{ return $false }}
  return ($exeFile.ToLowerInvariant() -eq $expectedFile.ToLowerInvariant())
}}
$rows = foreach ($process in (Get-CimInstance Win32_Process -Filter "Name='ChatGPT.exe'")) {{
  $path = $process.ExecutablePath
  if (-not $path) {{ $path = Get-ExePathFromCmdLine $process.CommandLine }}
  if (-not $path -or $path -notmatch '^(?:[a-z]:[\\/]|[\\/]{{2}})') {{
    $reason = 'Could not identify a potential Codex process'
  }} else {{
    $exe = Normalize-ExePath $path
    if (-not (Test-CodexExeMatch $exe $expected)) {{ continue }}
    if (-not [string]::IsNullOrWhiteSpace($process.CommandLine)) {{
      "$($process.ProcessId)|$($process.ParentProcessId)|$($process.CommandLine)"
      continue
    }}
    $reason = 'Could not read the command line of a Codex process'
  }}
  # CIM may capture a process as it exits, after its identity becomes unreadable.
  # A failed query or a process still present remains an incomplete probe.
  if (Get-CimInstance Win32_Process -Filter "ProcessId=$($process.ProcessId)") {{
    if ($reason -eq 'Could not identify a potential Codex process' -and (Get-WindowsAppsFamily $expected)) {{
      "unidentified|$($process.ProcessId)"
      continue
    }}
    throw $reason
  }}
}}
$bytes = [System.Text.Encoding]::UTF8.GetBytes(($rows -join "`n"))
[Console]::OpenStandardOutput().Write($bytes, 0, $bytes.Length)"#
    )
}

fn try_collect_codex_process_entries_from_powershell(
    expected_exe_path: &str,
) -> Result<Vec<(u32, Option<String>)>, String> {
    let mut entries: Vec<(u32, Option<String>)> = Vec::new();
    let script = codex_process_probe_script(expected_exe_path);
    let output = match powershell_output_with_timeout(
        &["-NoProfile", "-Command", &script],
        WINDOWS_PROCESS_PROBE_TIMEOUT,
    ) {
        Ok(value) => value,
        Err(err) => {
            let reason = if err.kind() == std::io::ErrorKind::TimedOut {
                "PowerShell kiểm tra tiến trình quá thời gian chờ (5 giây)".to_string()
            } else {
                format!("Không chạy được PowerShell để kiểm tra tiến trình: {err}")
            };
            crate::modules::logger::log_warn(&format!("[Codex Probe] {reason}"));
            return Err(reason);
        }
    };
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        crate::modules::logger::log_warn(&format!(
            "[Codex Probe] PowerShell kiểm tra tiến trình trả về mã khác 0: {}, stderr={}",
            output.status,
            stderr.trim()
        ));
        return Err(format!("PowerShell không đọc được danh sách tiến trình Windows ({})", output.status));
    }

    let stdout = std::str::from_utf8(&output.stdout)
        .map_err(|error| format!("Kết quả kiểm tra tiến trình Windows sai bảng mã: {error}"))?;
    let mut main_entries: Vec<(u32, Option<String>)> = Vec::new();
    let mut child_user_data_by_parent: HashMap<u32, String> = HashMap::new();
    for line in stdout.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(pid) = line.strip_prefix("unidentified|") {
            let pid = pid.parse::<u32>().map_err(|_| "Kết quả kiểm tra tiến trình Windows thiếu dữ liệu")?;
            if windows_pid_is_other_packaged_app(pid, expected_exe_path) {
                continue;
            }
            return Err("Kết quả kiểm tra tiến trình Windows thiếu dữ liệu".into());
        }
        let mut parts = line.splitn(3, '|');
        let pid = parts.next().and_then(|part| part.trim().parse::<u32>().ok());
        let parent_pid = parts.next().and_then(|part| part.trim().parse::<u32>().ok());
        let cmdline = parts.next().map(str::trim);
        let (Some(pid), Some(parent_pid), Some(cmdline)) = (pid, parent_pid, cmdline) else {
            return Err("Kết quả kiểm tra tiến trình Windows thiếu dữ liệu".into());
        };
        let tokens = split_command_tokens(cmdline);
        if tokens.is_empty() {
            return Err("Kết quả kiểm tra tiến trình Windows có dòng lệnh trống".into());
        }
        let dir = extract_user_data_dir_from_command_line(cmdline);
        if is_windows_codex_helper(expected_exe_path, tokens.iter().skip(1).map(String::as_str)) {
            if let Some(dir) = dir {
                child_user_data_by_parent.entry(parent_pid).or_insert(dir);
            }
            continue;
        }
        main_entries.push((pid, dir));
    }

    for (pid, dir) in main_entries {
        let resolved_dir = dir.or_else(|| child_user_data_by_parent.get(&pid).cloned());
        entries.push((pid, resolved_dir));
    }

    entries.sort_by_key(|(pid, _)| *pid);
    entries.dedup_by(|a, b| a.0 == b.0);
    Ok(entries)
}

/// Lowercase Windows path with backslashes, so both spellings compare equal.
fn normalized_windows_exe_text(path: &str) -> String {
    path.trim().replace('/', "\\").to_ascii_lowercase()
}

/// Package family name inside a Store path (between `\WindowsApps\` and `_version`).
///
/// `C:\Program Files\WindowsApps\OpenAI.Codex_26.908.4834.0_x64__2p2nqsd0c76g0\app\ChatGPT.exe`
/// gives `openai.codex`; other paths give `None`.
fn windowsapps_package_family(path: &str) -> Option<String> {
    let lower = normalized_windows_exe_text(path);
    let after = lower.split(r"\windowsapps\").nth(1)?;
    let package_dir = after.split('\\').next()?;
    let family = package_dir.split('_').next()?.trim();
    if family.is_empty() {
        return None;
    }
    Some(family.to_string())
}

fn is_other_windows_package(expected_exe: &str, observed_family: &str) -> bool {
    let Some(expected) = windowsapps_package_family(expected_exe) else {
        return false;
    };
    observed_family
        .rsplit_once('_')
        .is_some_and(|(name, publisher)| {
            !name.is_empty() && !publisher.is_empty() && !name.eq_ignore_ascii_case(&expected)
        })
}

fn windows_pid_is_other_packaged_app(pid: u32, expected_exe: &str) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    if windowsapps_package_family(expected_exe).is_none() {
        return false;
    }
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let family = read_windows_process_package_family(handle, pid);
        let _ = CloseHandle(handle);
        family.is_ok_and(|family| is_other_windows_package(expected_exe, &family))
    }
}

/// Whether the path of a running process matches the expected Codex path.
///
/// A Store update moves Codex to a new package folder and may restart it there, so the configured and the real path can be
/// two versions of one package. A strict comparison would report "not started" or "closed" for a running client and
/// make the official sign-in fail.
///
/// Store paths therefore match on the same package family and file name; other paths must be equal.
fn is_matching_codex_windows_exe(actual: &str, expected: &str) -> bool {
    if actual.is_empty() || expected.is_empty() {
        return false;
    }
    let actual = normalized_windows_exe_text(actual);
    let expected = normalized_windows_exe_text(expected);
    if actual == expected {
        return true;
    }
    let actual_family = windowsapps_package_family(&actual);
    let expected_family = windowsapps_package_family(&expected);
    let (Some(actual_family), Some(expected_family)) = (actual_family, expected_family) else {
        return false;
    };
    if actual_family != expected_family {
        return false;
    }
    let actual_file = actual.rsplit('\\').next().unwrap_or(actual.as_str());
    let expected_file = expected.rsplit('\\').next().unwrap_or(expected.as_str());
    !actual_file.is_empty() && actual_file == expected_file
}

fn collect_codex_process_entries_from_sysinfo_fallback(
    expected_exe_path: &str,
) -> Vec<(u32, Option<String>)> {
    collect_codex_process_snapshot_from_sysinfo(expected_exe_path).0
}

/// The native snapshot is authoritative only when all possible Codex processes
/// have readable identities. Missing command lines must never turn a managed
/// instance into a default instance or make a running client look stopped.
fn collect_codex_process_snapshot_from_sysinfo(
    expected_exe_path: &str,
) -> (Vec<(u32, Option<String>)>, bool) {
    let expected = normalize_path_for_compare(expected_exe_path);
    if expected.is_empty() {
        return (Vec::new(), false);
    }

    let mut complete = true;
    let mut entries: Vec<(u32, Option<String>)> = Vec::new();
    let mut system = System::new();
    system.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_cmd(UpdateKind::OnlyIfNotSet),
    );
    let current_pid = std::process::id();
    let mut main_entries: Vec<(u32, Option<String>)> = Vec::new();
    let mut child_user_data_by_parent: HashMap<u32, String> = HashMap::new();
    for (pid, process) in system.processes() {
        let pid_u32 = pid.as_u32();
        if pid_u32 == current_pid {
            continue;
        }

        let name = process.name().to_string_lossy().to_lowercase();
        let exe_path = process
            .exe()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_lowercase();
        if name != "chatgpt.exe" && !exe_path.ends_with("\\chatgpt.exe") {
            continue;
        }
        let (resolved_exe, _) = resolve_windows_process_exe_for_match(process);
        let resolved_exe = resolved_exe.unwrap_or_default();
        if resolved_exe.is_empty() {
            complete &= windows_pid_is_other_packaged_app(pid_u32, &expected);
            continue;
        }
        if !is_matching_codex_windows_exe(&resolved_exe, &expected) {
            continue;
        }

        let args = process.cmd();
        if args.is_empty() {
            complete = false;
            continue;
        }
        let dir = extract_user_data_dir(args);
        if is_windows_codex_helper(&resolved_exe, args.iter().skip(1).filter_map(|arg| arg.to_str())) {
            if let (Some(parent_pid), Some(dir)) = (process.parent(), dir) {
                child_user_data_by_parent
                    .entry(parent_pid.as_u32())
                    .or_insert(dir);
            }
            continue;
        }

        main_entries.push((pid_u32, dir));
    }

    for (pid, dir) in main_entries {
        let resolved_dir = dir.or_else(|| child_user_data_by_parent.get(&pid).cloned());
        entries.push((pid, resolved_dir));
    }
    entries.sort_by_key(|(pid, _)| *pid);
    entries.dedup_by(|a, b| a.0 == b.0);
    (entries, complete)
}

fn collect_codex_main_process_entries_from_sysinfo_fast(
    expected_exe_path: &str,
) -> Vec<(u32, Option<String>)> {
    let expected = normalize_path_for_compare(expected_exe_path);
    if expected.is_empty() {
        return Vec::new();
    }

    let mut entries = Vec::new();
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

        let name = process.name().to_string_lossy().to_ascii_lowercase();
        if name != "chatgpt.exe" {
            continue;
        }
        let (resolved_exe, _) = resolve_windows_process_exe_for_match(process);
        let resolved_exe = resolved_exe.unwrap_or_default();
        if !is_matching_codex_windows_exe(&resolved_exe, &expected) {
            continue;
        }

        let args = process.cmd();
        if args.is_empty()
            || is_windows_codex_helper(&resolved_exe, args.iter().skip(1).filter_map(|arg| arg.to_str()))
        {
            continue;
        }

        entries.push((pid_u32, extract_user_data_dir(process.cmd())));
    }
    entries.sort_by_key(|(pid, _)| *pid);
    entries.dedup_by(|a, b| a.0 == b.0);
    entries
}

fn codex_process_started_at_or_after(pid: u32, min_epoch_secs: u64) -> Option<bool> {
    let mut system = System::new();
    system.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing(),
    );
    let process = system.process(Pid::from(pid as usize))?;
    Some(process.start_time() >= min_epoch_secs)
}

fn merge_codex_process_entries(
    primary: Vec<(u32, Option<String>)>,
    fallback: Vec<(u32, Option<String>)>,
) -> Vec<(u32, Option<String>)> {
    let mut by_pid: HashMap<u32, Option<String>> = HashMap::new();
    for (pid, dir) in primary.into_iter().chain(fallback) {
        match by_pid.get_mut(&pid) {
            Some(existing) => {
                if existing.is_none() && dir.is_some() {
                    *existing = dir;
                }
            }
            None => {
                by_pid.insert(pid, dir);
            }
        }
    }
    let mut entries = by_pid.into_iter().collect::<Vec<_>>();
    entries.sort_by_key(|(pid, _)| *pid);
    entries
}

fn complete_native_codex_entries_or_probe(
    native_entries: Vec<(u32, Option<String>)>,
    complete: bool,
    probe: impl FnOnce() -> Vec<(u32, Option<String>)>,
) -> Vec<(u32, Option<String>)> {
    if complete {
        native_entries
    } else {
        merge_codex_process_entries(probe(), native_entries)
    }
}

fn collect_codex_process_entries_complete() -> Vec<(u32, Option<String>)> {
    try_collect_codex_process_entries_complete().unwrap_or_else(|err| {
        crate::modules::logger::log_warn(&format!("[Codex Probe] Không khớp được PID đầy đủ: {}", err));
        Vec::new()
    })
}

fn fresh_codex_entries_or_probe(
    native_entries: Vec<(u32, Option<String>)>,
    complete: bool,
    probe: impl FnOnce() -> Result<Vec<(u32, Option<String>)>, String>,
) -> Result<Vec<(u32, Option<String>)>, String> {
    if complete {
        return Ok(native_entries);
    }
    let entries = probe().map_err(|reason| format!("CODEX_PROCESS_PROBE_FAILED: {reason}"))?;
    Ok(merge_codex_process_entries(entries, native_entries))
}

fn try_collect_codex_process_entries_complete() -> Result<Vec<(u32, Option<String>)>, String> {
    let launch_path = resolve_codex_launch_path().map_err(|err| {
        crate::modules::logger::log_warn(&format!(
            "[Codex Probe] Chưa đặt đường dẫn mở hoặc đường dẫn không hợp lệ, bỏ qua khớp PID đầy đủ: {}",
            err
        ));
        err
    })?;
    let expected = launch_path.to_string_lossy().to_string();
    let (native_entries, complete) = collect_codex_process_snapshot_from_sysinfo(&expected);
    // Destructive operations and startup verification always read fresh state.
    fresh_codex_entries_or_probe(native_entries, complete, || {
        try_collect_codex_process_entries_from_powershell(&expected)
    })
}

pub fn collect_codex_process_entries() -> Vec<(u32, Option<String>)> {
    let launch_path = match resolve_codex_launch_path() {
        Ok(path) => path,
        Err(err) => {
            crate::modules::logger::log_warn(&format!(
                "[Codex Probe] Chưa đặt đường dẫn mở hoặc đường dẫn không hợp lệ, bỏ qua khớp PID: {}",
                err
            ));
            return Vec::new();
        }
    };
    let expected = launch_path.to_string_lossy().to_string();
    let (native_entries, complete) = collect_codex_process_snapshot_from_sysinfo(&expected);
    static STATUS_CACHE: std::sync::LazyLock<codex_probe_cache::StatusProbeCache> =
        std::sync::LazyLock::new(codex_probe_cache::StatusProbeCache::default);
    complete_native_codex_entries_or_probe(native_entries, complete, || {
        STATUS_CACHE.get_or_probe(&expected, || {
            try_collect_codex_process_entries_from_powershell(&expected).ok()
        })
    })
}

/// Starts a Codex desktop instance with its own CODEX_HOME, Electron user data and extra arguments.
pub fn start_codex_with_args(codex_home: &str, extra_args: &[String]) -> Result<u32, String> {
    start_codex_with_args_and_env(codex_home, extra_args, &[])
}

/// Starts a Codex desktop instance with extra environment variables besides `CODEX_HOME` and the Electron user data.
///
/// The temporary sign-in uses `extra_env` to hook the main process (`NODE_OPTIONS=--require=<hook>`), so the
/// authorization page is shown by this app and not in the browser. Other callers pass an empty list.
pub fn start_codex_with_args_and_env(
    codex_home: &str,
    extra_args: &[String],
    extra_env: &[(String, String)],
) -> Result<u32, String> {
    start_codex_with_args_and_env_and_egress(
        codex_home, extra_args, extra_env, &CodexLaunchProxy::Inherit,
    )
}

/// Starts a Codex desktop instance with the account's own proxy instead of the global one.
pub fn start_codex_with_args_and_env_and_egress(
    codex_home: &str,
    extra_args: &[String],
    extra_env: &[(String, String)],
    launch_proxy: &CodexLaunchProxy,
) -> Result<u32, String> {
    let codex_home_trimmed = codex_home.trim();
    if codex_home_trimmed.is_empty() {
        return Err("Thư mục phiên bản đang trống nên không mở được".to_string());
    }

    let resolved_launch_path = resolve_codex_launch_path()?;
    let app_user_data_dir = crate::modules::codex_instance::get_windows_app_user_data_dir(
        Path::new(codex_home_trimmed),
    )?;
    std::fs::create_dir_all(&app_user_data_dir).map_err(|e| {
        format!(
            "Không tạo được thư mục chạy của phiên bản Codex trên Windows ({}): {}",
            app_user_data_dir.to_string_lossy(),
            e
        )
    })?;
    let mut effective_extra_env: Vec<(String, String)> = extra_env.to_vec();
    effective_extra_env.extend(
        launch_proxy.env_overrides()
            .into_iter()
            .map(|(key, value)| (key.to_string(), value)),
    );

    return launch_windows_codex_managed_instance(
        &resolved_launch_path,
        codex_home_trimmed,
        &app_user_data_dir,
        extra_args,
        &effective_extra_env,
    );

}

/// Command that starts a Codex instance directly on Windows, with its own CODEX_HOME and Electron user-data-dir.
fn build_windows_codex_instance_command(
    launch_path: &Path,
    codex_home: &str,
    app_user_data_dir: &Path,
    extra_args: &[String],
    extra_env: &[(String, String)],
) -> Command {
    use std::os::windows::process::CommandExt;

    let mut cmd = Command::new(launch_path);
    apply_managed_proxy_env_to_command(&mut cmd);
    for (key, value) in extra_env {
        cmd.env(key, value);
    }
    cmd.env_remove("CODEX_CLI_PATH");
    cmd.env("CODEX_HOME", codex_home);
    cmd.env("CODEX_ELECTRON_USER_DATA_PATH", app_user_data_dir);
    if should_detach_child() {
        cmd.creation_flags(CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
    }
    for arg in build_codex_windows_profile_args(extra_args, Some(app_user_data_dir)) {
        cmd.arg(arg);
    }
    cmd
}
