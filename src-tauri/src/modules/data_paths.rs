//! Shared desktop/CLI storage paths. Upgrade by adding an alias, never by moving
//! live profiles: their canonical paths also identify Codex window storage.
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, OnceLock};
use std::time::Duration;

pub const DATA_DIR: &str = ".cockpit_tools";
pub const DEV_DATA_DIR: &str = ".cockpit_tools_dev";
const LEGACY_DATA_DIR: &str = ".antigravity_cockpit";
const LEGACY_DEV_DATA_DIR: &str = ".antigravity_cockpit_dev";
static DATA_ROOT: OnceLock<PathBuf> = OnceLock::new();
static DEV_ROOT: OnceLock<PathBuf> = OnceLock::new();
static DATA_ROOT_PREFERENCE: OnceLock<Result<Option<PathBuf>, String>> = OnceLock::new();
static DEV_ROOT_PREFERENCE: OnceLock<Result<Option<PathBuf>, String>> = OnceLock::new();
static WINDOWS_INSTANCE_ROOT: OnceLock<PathBuf> = OnceLock::new();
static COMPATIBILITY_TASKS: LazyLock<Mutex<HashSet<PathBuf>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

pub fn is_dev_profile() -> bool {
    std::env::var("COCKPIT_TOOLS_PROFILE")
        .map(|value| value.trim().eq_ignore_ascii_case("dev"))
        .unwrap_or(false)
}

pub fn environment_data_dir() -> Option<PathBuf> {
    std::env::var("COCKPIT_TOOLS_DATA_DIR")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn data_dir_preference_path(home: &Path, dev: bool) -> PathBuf {
    home.join(if dev {
        ".cockpit_tools_dev-data-root.json"
    } else {
        ".cockpit_tools-data-root.json"
    })
}

fn read_data_dir_preference_at(path: &Path) -> Result<Option<PathBuf>, String> {
    let content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("Không đọc được cài đặt thư mục dữ liệu ({}): {error}", path.display())),
    };
    let selected: Option<PathBuf> = serde_json::from_str(&content)
        .map_err(|error| format!("Cài đặt thư mục dữ liệu không hợp lệ ({}): {error}", path.display()))?;
    if selected.as_ref().is_some_and(|selected| !selected.is_absolute()) {
        return Err(format!("Cài đặt thư mục dữ liệu phải là đường dẫn đầy đủ: {}", path.display()));
    }
    Ok(selected)
}

pub fn read_data_dir_preference() -> Result<Option<PathBuf>, String> {
    let home = dirs::home_dir().ok_or("Không lấy được thư mục người dùng")?;
    read_data_dir_preference_at(&data_dir_preference_path(&home, is_dev_profile()))
}

fn active_data_dir_preference() -> Result<Option<PathBuf>, String> {
    let cache = if is_dev_profile() {
        &DEV_ROOT_PREFERENCE
    } else {
        &DATA_ROOT_PREFERENCE
    };
    cache.get_or_init(read_data_dir_preference).clone()
}

pub fn save_data_dir_preference(selected: Option<&Path>) -> Result<(), String> {
    if let Some(directory) = selected {
        if !directory.is_absolute() {
            return Err("Thư mục dữ liệu phải là đường dẫn đầy đủ".into());
        }
        let metadata = fs::metadata(directory).map_err(|error| {
            format!("Không mở được thư mục dữ liệu ({}): {error}", directory.display())
        })?;
        if !metadata.is_dir() {
            return Err(format!("Đường dẫn đã chọn không phải thư mục: {}", directory.display()));
        }
    }
    let home = dirs::home_dir().ok_or("Không lấy được thư mục người dùng")?;
    // Pin this process to its original root before changing the next launch's preference.
    let _ = active_data_dir_preference();
    let preference = data_dir_preference_path(&home, is_dev_profile());
    let content = serde_json::to_string(&selected).map_err(|error| error.to_string())?;
    crate::modules::atomic_write::write_string_atomic(&preference, &content)
}

pub fn active_custom_data_dir() -> Result<Option<PathBuf>, String> {
    if let Some(path) = environment_data_dir() {
        return Ok(Some(path));
    }
    active_data_dir_preference()
}

pub fn resolve_data_dir() -> Result<PathBuf, String> {
    if let Some(path) = active_custom_data_dir()? {
        return Ok(path);
    }
    let home = dirs::home_dir().ok_or("Không lấy được thư mục người dùng")?;
    let dev = is_dev_profile();
    resolve_cached_root(if dev { &DEV_ROOT } else { &DATA_ROOT }, &home, dev)
}

pub fn fallback_data_dir() -> PathBuf {
    if let Ok(path) = resolve_data_dir() {
        return path;
    }
    let base = dirs::home_dir().unwrap_or_default();
    let dev = is_dev_profile();
    let legacy = base.join(if dev {
        LEGACY_DEV_DATA_DIR
    } else {
        LEGACY_DATA_DIR
    });
    // A failed read must not redirect a legacy installation into an empty store.
    match fs::symlink_metadata(&legacy) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            base.join(if dev { DEV_DATA_DIR } else { DATA_DIR })
        }
        _ => legacy,
    }
}

/// Keep the historical Windows Roaming location for these platform profiles.
/// Custom/development storage is isolated beneath its explicitly selected root.
pub fn managed_instances_root_dir(platform: &str) -> Result<PathBuf, String> {
    let root = if active_custom_data_dir()?.is_some() || is_dev_profile() {
        resolve_data_dir()?
    } else {
        let roaming = std::env::var_os("APPDATA").ok_or("Không lấy được biến môi trường APPDATA")?;
        resolve_cached_root(&WINDOWS_INSTANCE_ROOT, Path::new(&roaming), false)?
    };
    return Ok(root.join("instances").join(platform));
}

struct RootSelection {
    path: PathBuf,
    compatibility: Option<(PathBuf, PathBuf)>,
}

fn metadata_if_present(path: &Path) -> Result<Option<fs::Metadata>, String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!(
            "Không đọc được trạng thái thư mục dữ liệu ({}): {error}",
            path.display()
        )),
    }
}

fn same_directory(left: &Path, right: &Path) -> bool {
    match (fs::canonicalize(left), fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

fn is_directory_link(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes() & 0x400 != 0
}

/// Remove only our verified public alias prefix for fail-closed cleanup checks.
/// Never canonicalize the remainder: linked profiles/ancestors must stay visible.
pub fn without_compatibility_alias(path: &Path) -> PathBuf {
    // Custom roots keep their existing fail-closed link policy. A matching
    // directory name inside a profile is never enough to authorize cleanup.
    if !matches!(active_custom_data_dir(), Ok(None)) {
        return path.to_path_buf();
    }
    if let Some(home) = dirs::home_dir() {
        let resolved = without_compatibility_alias_at(path, &home);
        if resolved != path {
            return resolved;
        }
    }
    if let Some(roaming) = std::env::var_os("APPDATA") {
        return without_compatibility_alias_at(path, Path::new(&roaming));
    }
    path.to_path_buf()
}

fn without_compatibility_alias_at(path: &Path, base: &Path) -> PathBuf {
    for (current_name, legacy_name) in [
        (DATA_DIR, LEGACY_DATA_DIR),
        (DEV_DATA_DIR, LEGACY_DEV_DATA_DIR),
    ] {
        let alias = base.join(current_name);
        let Ok(relative) = path.strip_prefix(&alias) else {
            continue;
        };
        let legacy = base.join(legacy_name);
        let (Ok(alias_metadata), Ok(legacy_metadata)) =
            (fs::symlink_metadata(&alias), fs::symlink_metadata(&legacy))
        else {
            continue;
        };
        if is_directory_link(&alias_metadata)
            && legacy_metadata.is_dir()
            && !is_directory_link(&legacy_metadata)
            && same_directory(&alias, &legacy)
        {
            return legacy.join(relative);
        }
    }
    path.to_path_buf()
}

fn select_root(base: &Path, dev: bool) -> Result<RootSelection, String> {
    // Windows can report NotFound for children of an existing regular file.
    match fs::metadata(base) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Err(format!("Không dùng được thư mục dữ liệu: {}", base.display())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(format!(
                "Không đọc được trạng thái thư mục dữ liệu ({}): {error}",
                base.display()
            ))
        }
    }
    let current = base.join(if dev { DEV_DATA_DIR } else { DATA_DIR });
    let legacy = base.join(if dev {
        LEGACY_DEV_DATA_DIR
    } else {
        LEGACY_DATA_DIR
    });
    // symlink_metadata also detects dangling aliases; they must never be
    // mistaken for fresh installs or overwritten with an empty directory.
    let current_metadata = metadata_if_present(&current)?;
    let legacy_metadata = metadata_if_present(&legacy)?;
    if legacy_metadata.is_some() {
        if !legacy.is_dir() {
            return Err(format!("Không dùng được thư mục dữ liệu cũ: {}", legacy.display()));
        }
        if current_metadata.is_some() && same_directory(&current, &legacy) {
            return Ok(RootSelection {
                path: current,
                compatibility: None,
            });
        }
        // Even when both independent directories exist, retain the established
        // store and let the background task report the conflict without merging.
        return Ok(RootSelection {
            path: legacy.clone(),
            compatibility: Some((current, legacy)),
        });
    }
    if current_metadata.is_some() && !current.is_dir() {
        return Err(format!("Không dùng được thư mục dữ liệu: {}", current.display()));
    }
    Ok(RootSelection {
        path: current,
        compatibility: None,
    })
}

fn resolve_cached_root(
    cache: &OnceLock<PathBuf>,
    base: &Path,
    dev: bool,
) -> Result<PathBuf, String> {
    if let Some(path) = cache.get() {
        return Ok(path.clone());
    }
    // Cache only successful choices, so a transient filesystem failure can be
    // retried instead of making this session permanently unable to load accounts.
    let selection = select_root(base, dev)?;
    if cache.set(selection.path).is_ok() {
        if let Some((alias, legacy)) = selection.compatibility {
            schedule_compatibility_link(alias, legacy);
        }
    }
    // Concurrent callers always return the winning choice. Open log files and
    // cached absolute paths remain stable until the next process adopts the alias.
    Ok(cache.get().expect("successful root initialization").clone())
}

fn create_directory_link(target: &Path, alias: &Path) -> io::Result<()> {
    // Junctions do not require Windows Developer Mode or elevated privileges.
    junction::create(target, alias)
}

fn ensure_compatibility_link(alias: &Path, legacy: &Path) -> Result<(), String> {
    ensure_compatibility_link_with(alias, legacy, create_directory_link)
}

fn ensure_compatibility_link_with(
    alias: &Path,
    legacy: &Path,
    create: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> Result<(), String> {
    if metadata_if_present(alias)?.is_some() {
        return if same_directory(alias, legacy) {
            Ok(())
        } else {
            Err(format!("Thư mục mới đang được dùng, giữ thư mục cũ: {}", alias.display()))
        };
    }
    let target =
        fs::canonicalize(legacy).map_err(|error| format!("Không xác định được thư mục dữ liệu cũ: {error}"))?;
    if !target.is_dir() {
        return Err("Không dùng được thư mục dữ liệu cũ".to_owned());
    }
    // Creating a directory link is exclusive. Another desktop/CLI process may
    // win the race, but an independently occupied destination is never replaced.
    let result = create(&target, alias);
    if same_directory(alias, legacy) {
        return Ok(());
    }
    Err(format!(
        "Không tạo được liên kết tương thích cho thư mục dữ liệu ({}): {}",
        alias.display(),
        result
            .err()
            .map(|error| error.to_string())
            .unwrap_or_else(|| "đích của liên kết không khớp".into())
    ))
}

fn claim_compatibility_task(alias: &Path) -> bool {
    COMPATIBILITY_TASKS
        .lock()
        .map(|mut tasks| tasks.insert(alias.to_path_buf()))
        .unwrap_or(false)
}

fn schedule_compatibility_link(alias: PathBuf, legacy: PathBuf) {
    if !claim_compatibility_task(&alias) {
        return;
    }
    let task_alias = alias.clone();
    let result = std::thread::Builder::new()
        .name("cockpit-data-path-compat".into())
        .spawn(move || {
            for attempt in 0..3 {
                match ensure_compatibility_link(&task_alias, &legacy) {
                    Ok(()) => {
                        crate::modules::logger::log_info(&format!(
                            "[DataPaths] Thư mục mới đã sẵn sàng, giữ nguyên dữ liệu và đường dẫn phiên bản hiện có: {}",
                            task_alias.display()
                        ));
                        return;
                    }
                    Err(error) => {
                        if attempt == 2 {
                            crate::modules::logger::log_warn(&format!(
                                "[DataPaths] Chưa chuyển xong sang thư mục mới, tiếp tục dùng thư mục cũ, lần mở sau sẽ thử lại: {error}"
                            ));
                            return;
                        }
                    }
                }
                std::thread::sleep(Duration::from_secs(1 << attempt));
            }
        });
    if result.is_err() {
        if let Ok(mut tasks) = COMPATIBILITY_TASKS.lock() {
            tasks.remove(&alias);
        }
    }
}

#[cfg(test)]
#[path = "data_paths_tests.rs"]
mod tests;
