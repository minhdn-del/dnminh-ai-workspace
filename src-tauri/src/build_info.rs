//! What the program tells the core about its own build. The core never reads these from
//! its environment or the files themselves: that would compile all of it again for
//! every commit, version, release note and changed word of the interface.
#[cfg(not(test))]
use std::sync::OnceLock;

pub struct Build {
    pub version: &'static str,
    pub commit: &'static str,
    /// CHANGELOG.md and CHANGELOG.vi.md
    pub changelog_en: &'static str,
    pub changelog_vi: &'static str,
    /// src/locales/en.json and src/locales/vi.json
    pub words_en: &'static str,
    pub words_vi: &'static str,
}

#[cfg(not(test))]
static BUILD: OnceLock<Build> = OnceLock::new();

/// Called once, before anything else in `main`.
#[cfg(not(test))]
pub fn set_build_info(build: Build) {
    let _ = BUILD.set(build);
}

#[cfg(not(test))]
pub(crate) fn build() -> &'static Build {
    BUILD.get().expect("main tells the core about its build first")
}

/// Unit tests have no program around them, so they read the files it is built from.
#[cfg(test)]
pub(crate) fn build() -> &'static Build {
    static BUILD: std::sync::LazyLock<Build> = std::sync::LazyLock::new(|| Build {
        version: include_str!("../Cargo.toml")
            .lines()
            .find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"'))
            .expect("src-tauri/Cargo.toml names a version"),
        commit: "khong-ro",
        changelog_en: include_str!("../../CHANGELOG.md"),
        changelog_vi: include_str!("../../CHANGELOG.vi.md"),
        words_en: include_str!("../../src/locales/en.json"),
        words_vi: include_str!("../../src/locales/vi.json"),
    });
    &BUILD
}

pub(crate) fn app_version() -> &'static str {
    build().version
}
