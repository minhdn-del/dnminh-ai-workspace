//! Finds the installed Antigravity IDE and reads its version for quota requests.
#[cfg(target_os = "macos")]
fn normalize_macos_app_root(path: &std::path::Path) -> Option<std::path::PathBuf> {
    let path_str = path.to_string_lossy();
    let app_idx = path_str.find(".app")?;
    let root = &path_str[..app_idx + 4];
    let root_path = std::path::PathBuf::from(root);
    if root_path.exists() {
        Some(root_path)
    } else {
        None
    }
}

fn resolve_configured_antigravity_root(path_str: &str) -> Option<std::path::PathBuf> {
    let raw = path_str.trim();
    if raw.is_empty() {
        return None;
    }

    let original_path = std::path::PathBuf::from(raw);
    let resolved_path =
        std::fs::canonicalize(&original_path).unwrap_or_else(|_| original_path.clone());

    #[cfg(target_os = "macos")]
    {
        if let Some(root) = normalize_macos_app_root(&original_path)
            .or_else(|| normalize_macos_app_root(&resolved_path))
        {
            return Some(root);
        }
    }

    #[cfg(any(target_os = "linux", test))]
    {
        return crate::modules::process::antigravity_install_root_from_path(&resolved_path);
    }

    #[cfg(not(any(target_os = "linux", test)))]
    {
        if resolved_path.is_file() {
            return resolved_path.parent().map(std::path::Path::to_path_buf);
        }
        if resolved_path.is_dir() {
            return Some(resolved_path);
        }
        None
    }
}

#[cfg(target_os = "macos")]
fn default_antigravity_app_root() -> std::path::PathBuf {
    std::path::PathBuf::from("/Applications/Antigravity IDE.app")
}

pub(crate) fn official_antigravity_root_for_version() -> Option<std::path::PathBuf> {
    let user_config = crate::modules::config::get_user_config();
    if let Some(root) = resolve_configured_antigravity_root(user_config.antigravity_app_path.trim())
    {
        return Some(root);
    }

    #[cfg(target_os = "macos")]
    {
        let default_root = default_antigravity_app_root();
        if default_root.exists() {
            return Some(default_root);
        }
    }

    None
}

fn official_antigravity_info_plist_path() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "macos")]
    {
        return official_antigravity_root_for_version()
            .map(|root| root.join("Contents").join("Info.plist"));
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

fn read_json_string_field(path: &std::path::Path, key: &str) -> Option<String> {
    let content = std::fs::read_to_string(path).ok()?;
    let value = serde_json::from_str::<serde_json::Value>(&content).ok()?;
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

fn official_antigravity_product_json_path() -> Option<std::path::PathBuf> {
    let root = official_antigravity_root_for_version()?;
    #[cfg(target_os = "macos")]
    let candidates = [
        root.join("Contents")
            .join("Resources")
            .join("app")
            .join("product.json"),
        root.join("resources").join("app").join("product.json"),
        root.join("app").join("product.json"),
    ];
    #[cfg(not(target_os = "macos"))]
    let candidates = [
        root.join("resources").join("app").join("product.json"),
        root.join("app").join("product.json"),
    ];

    for path in candidates {
        if path.exists() {
            return Some(path);
        }
    }

    None
}

fn parse_version_from_plutil_output(text: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        if !line.starts_with("\"CFBundleShortVersionString\"") {
            continue;
        }
        let Some(version) = line.split("=>").nth(1) else {
            continue;
        };
        let version = version.trim().trim_matches('"');
        if !version.is_empty() {
            return Some(version.to_string());
        }
    }
    None
}

pub(crate) fn official_antigravity_app_version() -> String {
    if let Some(product_json_path) = official_antigravity_product_json_path() {
        if let Some(version) = read_json_string_field(&product_json_path, "ideVersion")
            .or_else(|| read_json_string_field(&product_json_path, "version"))
        {
            return version;
        }
    }

    let plist_path = official_antigravity_info_plist_path();
    if let Some(plist_path) = plist_path {
        let output = std::process::Command::new("plutil")
            .arg("-p")
            .arg(&plist_path)
            .output();
        if let Ok(out) = output {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Some(version) = parse_version_from_plutil_output(&text) {
                    return version;
                }
            }
        }
    }

    // 未读取到官方安装版本时，不再返回写死版本号。
    String::new()
}

#[cfg(test)]
mod configured_antigravity_root_tests {
    use super::resolve_configured_antigravity_root;
    use std::path::{Path, PathBuf};

    struct RootTestDir(PathBuf);

    impl RootTestDir {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "cockpit-tools-antigravity-root-{}-{}",
                std::process::id(),
                name
            ));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("create root test directory");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for RootTestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn bin_antigravity_launcher_resolves_install_root() {
        let install = RootTestDir::new("bin-launcher");
        let launcher = install.path().join("bin").join("antigravity-ide");
        std::fs::create_dir_all(launcher.parent().expect("launcher parent"))
            .expect("create launcher directory");
        std::fs::write(&launcher, b"launcher").expect("write launcher");

        assert_eq!(
            resolve_configured_antigravity_root(&launcher.to_string_lossy()),
            Some(std::fs::canonicalize(install.path()).expect("canonicalize install root"))
        );
    }

    #[test]
    fn bin_directory_resolves_install_root() {
        let install = RootTestDir::new("bin-directory");
        let bin = install.path().join("bin");
        let launcher = bin.join("antigravity-ide");
        std::fs::create_dir_all(&bin).expect("create bin directory");
        std::fs::write(&launcher, b"launcher").expect("write launcher");

        assert_eq!(
            resolve_configured_antigravity_root(&bin.to_string_lossy()),
            Some(std::fs::canonicalize(install.path()).expect("canonicalize install root"))
        );
    }
}
