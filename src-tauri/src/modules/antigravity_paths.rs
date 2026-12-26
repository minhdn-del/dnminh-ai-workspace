use std::path::Path;
use std::path::PathBuf;

fn roaming_app_data_dir() -> Result<PathBuf, String> {
    use std::ffi::c_void;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{
        FOLDERID_RoamingAppData, SHGetKnownFolderPath, KF_FLAG_DEFAULT,
    };

    unsafe {
        let raw =
            SHGetKnownFolderPath(&FOLDERID_RoamingAppData, KF_FLAG_DEFAULT, HANDLE::default())
                .map_err(|e| format!("Không lấy được thư mục Roaming AppData: {}", e))?;
        let path = raw
            .to_string()
            .map_err(|e| format!("Không đọc được đường dẫn Roaming AppData: {}", e));
        CoTaskMemFree(Some(raw.as_ptr().cast::<c_void>()));
        path.map(PathBuf::from)
    }
}

/// Windows may have both `Antigravity IDE` and `Antigravity` folders.
fn windows_user_data_candidates(roaming_dir: &Path) -> Vec<PathBuf> {
    vec![
        roaming_dir.join("Antigravity IDE"),
        roaming_dir.join("Antigravity"),
    ]
}

/// Prefer a folder that really has User/globalStorage/state.vscdb over an empty install path.
pub fn prefer_user_data_dir_with_state_db(candidates: &[PathBuf], fallback: PathBuf) -> PathBuf {
    for candidate in candidates {
        let state_db = candidate
            .join("User")
            .join("globalStorage")
            .join("state.vscdb");
        if state_db.is_file() {
            return candidate.clone();
        }
    }
    for candidate in candidates {
        if candidate.exists() {
            return candidate.clone();
        }
    }
    fallback
}

pub fn default_user_data_dir() -> Result<PathBuf, String> {
    let roaming_dir = roaming_app_data_dir()?;
    let candidates = windows_user_data_candidates(&roaming_dir);
    let fallback = candidates
        .first()
        .cloned()
        .unwrap_or_else(|| roaming_dir.join("Antigravity IDE"));
    Ok(prefer_user_data_dir_with_state_db(&candidates, fallback))
}

pub fn legacy_default_user_data_dir() -> Result<PathBuf, String> {
    let roaming_dir = roaming_app_data_dir()?;
    Ok(roaming_dir.join("Antigravity"))
}

/// Every existing Antigravity user data folder (`Antigravity` and `Antigravity IDE`).
/// A switch writes to all of them so each client version sees the new account.
pub fn all_antigravity_user_data_dirs() -> Vec<PathBuf> {
    let mut results = Vec::new();
    if let Ok(roaming_dir) = roaming_app_data_dir() {
        for candidate in windows_user_data_candidates(&roaming_dir) {
            if candidate.exists() {
                results.push(candidate);
            }
        }
    }
    if results.is_empty() {
        if let Ok(default_dir) = default_user_data_dir() {
            results.push(default_dir);
        }
    }
    results
}

pub fn managed_instances_root_dir() -> Result<PathBuf, String> {
    crate::modules::data_paths::managed_instances_root_dir("antigravity")
}

pub fn legacy_managed_instances_root_dir() -> Result<PathBuf, String> {
    crate::modules::data_paths::managed_instances_root_dir("antigravity-legacy")
}

pub fn global_storage_dir() -> Result<PathBuf, String> {
    Ok(default_user_data_dir()?.join("User").join("globalStorage"))
}

pub fn state_db_path() -> Result<PathBuf, String> {
    Ok(global_storage_dir()?.join("state.vscdb"))
}

pub fn legacy_global_storage_dir() -> Result<PathBuf, String> {
    Ok(legacy_default_user_data_dir()?
        .join("User")
        .join("globalStorage"))
}

pub fn legacy_state_db_path() -> Result<PathBuf, String> {
    Ok(legacy_global_storage_dir()?.join("state.vscdb"))
}

#[cfg(test)]
mod tests {
    use super::prefer_user_data_dir_with_state_db;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn prefers_candidate_that_contains_state_vscdb() {
        let root = std::env::temp_dir().join(format!(
            "ag-path-prefer-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let empty = root.join("empty");
        let with_db = root.join("with-db");
        fs::create_dir_all(empty.join("User").join("globalStorage")).unwrap();
        fs::create_dir_all(with_db.join("User").join("globalStorage")).unwrap();
        fs::write(
            with_db
                .join("User")
                .join("globalStorage")
                .join("state.vscdb"),
            b"db",
        )
        .unwrap();

        let picked = prefer_user_data_dir_with_state_db(
            &[empty.clone(), with_db.clone()],
            PathBuf::from("fallback"),
        );
        assert_eq!(picked, with_db);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn falls_back_to_existing_dir_when_no_state_db() {
        let root = std::env::temp_dir().join(format!(
            "ag-path-fallback-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let first = root.join("first");
        let second = root.join("second");
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        let picked =
            prefer_user_data_dir_with_state_db(&[first.clone(), second.clone()], second.clone());
        assert_eq!(picked, first);
        let _ = fs::remove_dir_all(root);
    }
}
