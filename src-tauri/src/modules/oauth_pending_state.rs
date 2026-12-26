use serde::de::DeserializeOwned;
use serde::Serialize;
use std::fs;
use std::path::{Component, Path, PathBuf};

const OAUTH_PENDING_DIR: &str = "oauth_pending";

fn pending_dir_path() -> Result<PathBuf, String> {
    let data_dir = crate::modules::account::get_data_dir()?;
    let dir = data_dir.join(OAUTH_PENDING_DIR);
    if !dir.exists() {
        fs::create_dir_all(&dir).map_err(|e| format!("Không tạo được thư mục chờ OAuth: {}", e))?;
    }
    Ok(dir)
}

fn write_secure_atomic(path: &Path, content: &str) -> Result<(), String> {
    crate::modules::atomic_write::write_string_atomic(path, content)

}

fn pending_file_path(file_name: &str) -> Result<PathBuf, String> {
    let normalized = file_name.trim();
    if normalized.is_empty() {
        return Err("Tên tệp chờ OAuth không được để trống".to_string());
    }
    let mut components = Path::new(normalized).components();
    let is_single_file =
        matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none();
    if !is_single_file || normalized.contains('/') || normalized.contains('\\') {
        return Err("Tên tệp chờ OAuth không hợp lệ".to_string());
    }
    Ok(pending_dir_path()?.join(normalized))
}

pub fn load<T>(file_name: &str) -> Result<Option<T>, String>
where
    T: DeserializeOwned,
{
    let path = pending_file_path(file_name)?;
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("Không đọc được tệp chờ OAuth ({}): {}", path.display(), e))?;
    if raw.trim().is_empty() {
        return Ok(None);
    }
    match serde_json::from_str::<T>(&raw) {
        Ok(parsed) => Ok(Some(parsed)),
        Err(error) => {
            match crate::modules::atomic_write::quarantine_file(&path, "invalid-json") {
                Ok(Some(backup_path)) => crate::modules::logger::log_warn(&format!(
                    "Tệp chờ OAuth bị hỏng, đã tách riêng và bỏ qua: path={}, backup={}, error={}",
                    path.display(),
                    backup_path.display(),
                    error
                )),
                Ok(None) => crate::modules::logger::log_warn(&format!(
                    "Tệp chờ OAuth bị hỏng và không còn, bỏ qua: path={}, error={}",
                    path.display(),
                    error
                )),
                Err(backup_error) => crate::modules::logger::log_warn(&format!(
                    "Tệp chờ OAuth bị hỏng và không tách riêng được, bỏ qua: path={}, parse_error={}, backup_error={}",
                    path.display(),
                    error,
                    backup_error
                )),
            }
            Ok(None)
        }
    }
}

pub fn save<T>(file_name: &str, value: &T) -> Result<(), String>
where
    T: Serialize,
{
    let path = pending_file_path(file_name)?;
    let content = serde_json::to_string_pretty(value)
        .map_err(|e| format!("Không chuyển được trạng thái chờ OAuth sang JSON: {}", e))?;
    write_secure_atomic(&path, &content)
        .map_err(|e| format!("Không ghi được tệp chờ OAuth ({}): {}", path.display(), e))
}

pub fn clear(file_name: &str) -> Result<(), String> {
    let path = pending_file_path(file_name)?;
    if !path.exists() {
        return Ok(());
    }
    fs::remove_file(&path)
        .map_err(|e| format!("Không xoá được tệp chờ OAuth ({}): {}", path.display(), e))
}

#[cfg(test)]
mod tests {
    use super::pending_file_path;

    #[test]
    fn pending_file_name_rejects_parent_traversal() {
        assert!(pending_file_path("..").is_err());
        assert!(pending_file_path("../codex.json").is_err());
        assert!(pending_file_path("folder/codex.json").is_err());
    }
}
