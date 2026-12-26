use std::path::{Path, PathBuf};

pub fn vscode_data_root_candidates() -> Result<Vec<PathBuf>, String> {
    let appdata =
        std::env::var("APPDATA").map_err(|_| "Không lấy được biến môi trường APPDATA".to_string())?;
    let appdata = PathBuf::from(appdata);
    Ok(vec![appdata.join("Code"), appdata.join("Code - Insiders")])
}

pub fn resolve_vscode_data_root_for_state_db() -> Result<PathBuf, String> {
    let candidates = vscode_data_root_candidates()?;
    for root in &candidates {
        if vscode_state_db_path(root).exists() || vscode_shared_storage_db_exists(root) {
            return Ok(root.clone());
        }
    }
    for root in &candidates {
        if root.exists() {
            return Ok(root.clone());
        }
    }
    candidates
        .into_iter()
        .next()
        .ok_or_else(|| "Không tìm thấy thư mục VS Code nào".to_string())
}

pub fn resolve_vscode_data_root(user_data_dir: Option<&str>) -> Result<PathBuf, String> {
    if let Some(raw) = user_data_dir {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }
    resolve_vscode_data_root_for_state_db()
}

pub fn vscode_state_db_path(data_root: &Path) -> PathBuf {
    data_root
        .join("User")
        .join("globalStorage")
        .join("state.vscdb")
}

pub fn vscode_local_state_path(data_root: &Path) -> PathBuf {
    data_root.join("Local State")
}

pub fn vscode_shared_storage_db_path(data_root: &Path) -> Option<PathBuf> {
    let folder_name = data_root
        .file_name()
        .and_then(|value| value.to_str())
        .map(|name| {
            if name.eq_ignore_ascii_case("Code - Insiders") {
                ".vscode-shared-insiders"
            } else {
                ".vscode-shared"
            }
        })?;

    Some(
        dirs::home_dir()?
            .join(folder_name)
            .join("sharedStorage")
            .join("state.vscdb"),
    )
}

pub fn vscode_shared_storage_db_exists(data_root: &Path) -> bool {
    vscode_shared_storage_db_path(data_root)
        .map(|path| path.exists())
        .unwrap_or(false)

}
