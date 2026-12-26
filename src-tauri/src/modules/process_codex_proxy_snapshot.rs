// A read-only, bounded desktop snapshot for restoring proxy listeners. Kept
// separate from the interactive launch probes so startup cannot inherit their
// unbounded ps calls or macOS sysinfo command-line/TCC behavior.
pub(crate) type CodexProxyProcessSnapshot = (u32, Option<String>, Vec<std::ffi::OsString>);

/// Match an already collected process context without probing the PID again.
/// In particular, `None` is the official default desktop context, not the path
/// of a managed profile that happens to be called "default".
pub(crate) fn codex_proxy_profile_matches(profile: Option<&str>, target: Option<&str>) -> bool {
    let Some((target, allow_none)) = resolve_codex_windows_target_and_fallback(target) else {
        return false;
    };
    return !collect_matching_pids_by_user_data_dir(
        &[(0, profile.map(str::to_string))],
        &target,
        allow_none,
    )
    .is_empty();
}

pub(crate) fn collect_codex_proxy_process_snapshot(
) -> Result<Vec<CodexProxyProcessSnapshot>, String> {
    // Windows's official collector already bounds its PowerShell probe and
    // hides its console; it also associates managed child user-data-dir values
    // with the main process. Linux uses native process metadata only.
    let entries = collect_codex_process_entries();
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let pids: Vec<_> = entries.iter().map(|(pid, _)| Pid::from_u32(*pid)).collect();
    let mut system = System::new();
    system.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::Some(&pids),
        true,
        ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
    );
    Ok(entries
        .into_iter()
        .filter_map(|(pid, profile)| {
            let process = system.process(Pid::from_u32(pid))?;
            Some((pid, profile, process.cmd().to_vec()))
        })
        .collect())
}

#[cfg(test)]
mod codex_proxy_profile_tests {
    use super::*;

    #[test]
    fn windows_default_matches_missing_or_default_app_data_only() {
        // Keep the machine's real APPDATA intact: process matching itself must
        // not write it or turn a default desktop into a managed context.
        let Some(default_dir) = get_default_codex_windows_app_user_data_dir() else {
            return;
        };
        assert!(codex_proxy_profile_matches(None, None));
        assert!(codex_proxy_profile_matches(Some(&default_dir), None));
        assert!(!codex_proxy_profile_matches(
            Some(r"C:\profiles\other"),
            None
        ));
        assert!(!codex_proxy_profile_matches(
            None,
            Some(r"C:\profiles\managed")
        ));
        let home = r"C:\profiles\managed";
        let managed = get_managed_codex_windows_app_user_data_dir(home).unwrap();
        assert!(codex_proxy_profile_matches(Some(&managed), Some(home)));
        assert!(!codex_proxy_profile_matches(Some(&default_dir), Some(home)));
    }
}
