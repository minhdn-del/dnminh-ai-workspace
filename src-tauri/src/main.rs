// Both normal startup and the early package launcher must never allocate a console.
#![windows_subsystem = "windows"]

fn main() {
    antigravity_cockpit_tools_lib::set_build_info(antigravity_cockpit_tools_lib::Build {
        version: env!("CARGO_PKG_VERSION"),
        commit: env!("DNMINH_SOURCE_COMMIT"),
        changelog_en: include_str!("../../CHANGELOG.md"),
        changelog_vi: include_str!("../../CHANGELOG.vi.md"),
        words_en: include_str!("../../src/locales/en.json"),
        words_vi: include_str!("../../src/locales/vi.json"),
    });
    if let Some(code) = antigravity_cockpit_tools_lib::try_run_codex_package_launcher() {
        std::process::exit(code);
    }
    if let Some(code) = antigravity_cockpit_tools_lib::try_run_codex_cli_resume() {
        std::process::exit(code);
    }
    // The macro embeds the built interface, so it stays out of the core.
    antigravity_cockpit_tools_lib::run(|| tauri::generate_context!())
}
