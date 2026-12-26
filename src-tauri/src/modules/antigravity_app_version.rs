//! Finds the installed Antigravity IDE and reads its version for quota requests.

fn resolve_configured_antigravity_root(path_str: &str) -> Option<std::path::PathBuf> {
    let raw = path_str.trim();
    if raw.is_empty() {
        return None;
    }

    let original_path = std::path::PathBuf::from(raw);
    let resolved_path =
        std::fs::canonicalize(&original_path).unwrap_or_else(|_| original_path.clone());

    if resolved_path.is_file() {
        return resolved_path.parent().map(std::path::Path::to_path_buf);
    }
    if resolved_path.is_dir() {
        return Some(resolved_path);
    }
    None
}

pub(crate) fn official_antigravity_root_for_version() -> Option<std::path::PathBuf> {
    let user_config = crate::modules::config::get_user_config();
    resolve_configured_antigravity_root(&user_config.antigravity_app_path)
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

pub(crate) fn official_antigravity_app_version() -> String {
    if let Some(product_json_path) = official_antigravity_product_json_path() {
        if let Some(version) = read_json_string_field(&product_json_path, "ideVersion")
            .or_else(|| read_json_string_field(&product_json_path, "version"))
        {
            return version;
        }
    }

    // Without an installed official version, no hard-coded version is returned.
    String::new()
}

#[cfg(test)]
mod configured_antigravity_root_tests {
    use super::resolve_configured_antigravity_root;

    #[test]
    fn an_executable_or_its_folder_resolves_to_the_install_root() {
        let install = tempfile::tempdir().expect("create install folder");
        let exe = install.path().join("Antigravity IDE.exe");
        std::fs::write(&exe, b"launcher").expect("write launcher");
        let root = std::fs::canonicalize(install.path()).expect("canonicalize install root");

        for path in [exe.as_path(), install.path()] {
            assert_eq!(
                resolve_configured_antigravity_root(&path.to_string_lossy()).as_ref(),
                Some(&root)
            );
        }
        assert_eq!(resolve_configured_antigravity_root("  "), None);
    }
}
