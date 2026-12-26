use std::fs;
use std::path::{Path, PathBuf};

fn normalize(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

fn json_version(path: &Path) -> Option<String> {
    let value = serde_json::from_str::<serde_json::Value>(&fs::read_to_string(path).ok()?).ok()?;
    normalize(
        value
            .get("productVersion")
            .and_then(|v| v.as_str())
            .or_else(|| value.get("version").and_then(|v| v.as_str())),
    )
}

#[cfg(target_os = "macos")]
fn plist_version(path: &Path) -> Option<String> {
    let out = std::process::Command::new("plutil")
        .args(["-p"])
        .arg(path)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if line.trim().starts_with("\"CFBundleShortVersionString\"")
            || line.trim().starts_with("\"CFBundleVersion\"")
        {
            if let Some(value) = line.split("=>").nth(1) {
                if let Some(version) = normalize(Some(value.trim().trim_matches('"'))) {
                    return Some(version);
                }
            }
        }
    }
    None
}

fn candidates(product: &str, configured_path: Option<&str>) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(path) = configured_path.and_then(|v| normalize(Some(v))) {
        roots.push(PathBuf::from(path));
    }
    #[cfg(target_os = "macos")]
    roots.push(PathBuf::from(format!("/Applications/{}.app", product)));
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            roots.push(
                PathBuf::from(local)
                    .join("Programs")
                    .join(product)
                    .join(format!("{}.exe", product)),
            );
        }
        if let Ok(program) = std::env::var("ProgramFiles") {
            roots.push(
                PathBuf::from(program)
                    .join(product)
                    .join(format!("{}.exe", product)),
            );
        }
    }
    #[cfg(target_os = "linux")]
    if let Some(home) = dirs::home_dir() {
        roots.push(home.join(".local").join("share").join(product));
    }

    let mut files = Vec::new();
    for root in roots {
        #[cfg(target_os = "macos")]
        {
            let app = if root.extension().and_then(|v| v.to_str()) == Some("app") {
                root.clone()
            } else {
                root.ancestors()
                    .find(|p| p.extension().and_then(|v| v.to_str()) == Some("app"))
                    .map(Path::to_path_buf)
                    .unwrap_or(root.clone())
            };
            files.push(app.join("Contents").join("Info.plist"));
            files.push(app.join("Contents/Resources/app/product.json"));
            files.push(app.join("Contents/Resources/app/package.json"));
        }
        #[cfg(not(target_os = "macos"))]
        {
            if root.is_file() {
                files.push(root.clone());
            }
            let base = if root.is_file() {
                root.parent().unwrap_or(&root)
            } else {
                &root
            };
            files.push(base.join("resources/app/product.json"));
            files.push(base.join("resources/app/package.json"));
            files.push(base.join("product.json"));
            files.push(base.join("package.json"));
        }
    }
    files
}

#[cfg(target_os = "windows")]
fn windows_file_version(path: &Path) -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let script = r#"$p=[Environment]::GetEnvironmentVariable('COCKPIT_CLIENT_EXE','Process'); if ([string]::IsNullOrWhiteSpace($p)) { exit 2 }; $v=(Get-Item $p).VersionInfo; $value=$v.ProductVersion; if ([string]::IsNullOrWhiteSpace($value)) { $value=$v.FileVersion }; [Console]::Write($value)"#;
    let out = std::process::Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .env("COCKPIT_CLIENT_EXE", path)
        .output()
        .ok()?;
    if out.status.success() {
        normalize(Some(&String::from_utf8_lossy(&out.stdout)))
    } else {
        None
    }
}

pub fn detect_client_version(product: &str, configured_path: Option<&str>) -> Option<String> {
    for path in candidates(product, configured_path) {
        if !path.exists() {
            continue;
        }
        #[cfg(target_os = "macos")]
        if path.file_name().and_then(|v| v.to_str()) == Some("Info.plist") {
            if let Some(v) = plist_version(&path) {
                return Some(v);
            }
        }
        #[cfg(target_os = "windows")]
        if path
            .extension()
            .and_then(|v| v.to_str())
            .map(|v| v.eq_ignore_ascii_case("exe"))
            .unwrap_or(false)
        {
            if let Some(v) = windows_file_version(&path) {
                return Some(v);
            }
        }
        if let Some(v) = json_version(&path) {
            return Some(v);
        }
    }
    None
}
