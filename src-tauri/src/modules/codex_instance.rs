use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::collections::HashSet;

use chrono::Utc;
use uuid::Uuid;

use crate::models::codex::CodexAppSpeed;
use crate::models::{
    CodexInstanceModelRouting, DefaultInstanceSettings, InstanceLaunchMode, InstanceProfile,
    InstanceStore,
};
use crate::modules;
use crate::modules::instance::InstanceDefaults;
use crate::modules::instance_store;

static CODEX_INSTANCE_STORE_LOCK: std::sync::LazyLock<Mutex<()>> =
    std::sync::LazyLock::new(|| Mutex::new(()));
static CODEX_INSTANCE_SAVE_NOTIFY_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
#[path = "codex_instance_switch_tests.rs"]
mod switch_tests;

const CODEX_INSTANCES_FILE: &str = "codex_instances.json";
pub const CODEX_API_SERVICE_BIND_ACCOUNT_ID: &str = "__api_service__";
const CODEX_PROVIDER_GATEWAY_BIND_ACCOUNT_PREFIX: &str = "__provider_gateway__:";
const CODEX_SHARED_SKILLS_DIR_NAME: &str = "skills";
const CODEX_SHARED_RULES_DIR_NAME: &str = "rules";
const CODEX_SHARED_AGENTS_FILE_NAME: &str = "AGENTS.md";
const CODEX_SHARED_VENDOR_IMPORTS_SKILLS_DIR: &str = "vendor_imports/skills";
const CODEX_SHARED_COPY_MARKER_FILE_NAME: &str = ".cockpit-tools-shared-copy";
const CODEX_WINDOWS_APP_DATA_DIR_NAME: &str = "codex-app-data";
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;

pub fn is_api_service_bind_account_id(account_id: &str) -> bool {
    account_id.trim() == CODEX_API_SERVICE_BIND_ACCOUNT_ID
}

pub fn parse_provider_gateway_bind_account_id(account_id: &str) -> Option<String> {
    account_id
        .trim()
        .strip_prefix(CODEX_PROVIDER_GATEWAY_BIND_ACCOUNT_PREFIX)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

pub fn provider_gateway_bind_account_id(account_id: &str) -> Option<String> {
    let account_id = account_id.trim();
    if account_id.is_empty() {
        return None;
    }
    Some(format!(
        "{}{}",
        CODEX_PROVIDER_GATEWAY_BIND_ACCOUNT_PREFIX, account_id
    ))
}

/// Checks the desktop client's proxy. The API service and API key cards have their own client settings.
pub async fn preflight_egress_proxy_for_bind_account(bind_account_id: Option<&str>) -> Result<(), String> {
    let Some(bound) = bind_account_id.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(());
    };
    if is_api_service_bind_account_id(bound) {
        super::codex_client_proxy::resolve(bound).await?;
        return Ok(());
    }
    let normalized = parse_provider_gateway_bind_account_id(bound).unwrap_or_else(|| bound.to_owned());
    let account = super::codex_proxy_runtime::load(&normalized).await?;
    if account.is_api_key_auth() {
        super::codex_client_proxy::resolve(&normalized).await?;
        return Ok(());
    }
    let account_id = parse_provider_gateway_bind_account_id(bound).unwrap_or_else(|| bound.to_owned());
    crate::modules::codex_proxy_engine_preflight::for_account(
        &account_id,
        crate::modules::codex_proxy_engine_preflight::Usage::Desktop,
    ).await?;
    // Prepare the local listener before stopping a working desktop or writing
    // credentials. This opens no upstream connection and does not test a model.
    crate::modules::codex_proxy_desktop_router::ensure(&account_id).await?;
    Ok(())
}

/// Resolves the desktop client's proxy; the API service and API key cards do not use the account proxy.
///
/// Managed clients start through `codex_proxy_desktop_router::ensure`. The fixed entry is injected only for a suitable
/// account with an effective proxy. For a connected client a node change affects new connections only; a client started
/// without the entry must restart. If the entry cannot be created, return an error instead of using another route.
/// An explicit "no proxy" returns Direct and creates no entry.
pub async fn resolve_egress_proxy_for_bind_account(
    bind_account_id: Option<&str>,
) -> Result<crate::modules::process::CodexLaunchProxy, String> {
    use crate::modules::process::CodexLaunchProxy;
    let Some(bind_account_id) = bind_account_id.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(CodexLaunchProxy::Inherit);
    };
    if is_api_service_bind_account_id(bind_account_id) {
        return super::codex_client_proxy::resolve(bind_account_id).await;
    }
    let account_id =
        parse_provider_gateway_bind_account_id(bind_account_id).unwrap_or_else(|| bind_account_id.to_string());
    let account = crate::modules::codex_proxy_runtime::load(&account_id).await?;
    if account.is_api_key_auth() { return super::codex_client_proxy::resolve(&account_id).await; }
    if crate::modules::codex_account_proxy::eligible(&account) && account.egress_proxy_client_defaults {
        return Ok(CodexLaunchProxy::ClientDefaults);
    }
    if crate::modules::codex_account_proxy::eligible(&account) && account.egress_proxy_disabled {
        return Ok(CodexLaunchProxy::Direct);
    }
    Ok(match crate::modules::codex_proxy_desktop_router::ensure(&account_id).await? {
        Some(port) => CodexLaunchProxy::Managed(port),
        None => CodexLaunchProxy::Inherit,
    })
}

#[derive(Debug, Clone)]
pub struct CreateInstanceParams {
    pub name: String,
    pub user_data_dir: String,
    pub working_dir: Option<String>,
    pub extra_args: String,
    pub bind_account_id: Option<String>,
    pub model_routing: Option<CodexInstanceModelRouting>,
    pub copy_source_instance_id: Option<String>,
    pub init_mode: Option<String>,
    pub launch_mode: Option<InstanceLaunchMode>,
    pub app_speed: Option<CodexAppSpeed>,
}

#[derive(Debug, Clone)]
pub struct UpdateInstanceParams {
    pub instance_id: String,
    pub name: Option<String>,
    pub working_dir: Option<String>,
    pub extra_args: Option<String>,
    pub bind_account_id: Option<Option<String>>,
    pub model_routing: Option<Option<CodexInstanceModelRouting>>,
    pub launch_mode: Option<InstanceLaunchMode>,
    pub app_speed: Option<CodexAppSpeed>,
}

fn instances_path() -> Result<PathBuf, String> {
    let data_dir = modules::account::get_data_dir()?;
    Ok(data_dir.join(CODEX_INSTANCES_FILE))
}

pub fn load_instance_store() -> Result<InstanceStore, String> {
    let _creation_guard = crate::modules::instance_storage_cleanup::protect_instance_creation()?;
    let path = instances_path()?;
    let mut store = instance_store::load_instance_store(&path, CODEX_INSTANCES_FILE)?;
    if normalize_managed_instance_dirs(&mut store)? {
        save_instance_store_raw(&store)?;
    }
    Ok(store)
}

pub fn save_instance_store(store: &InstanceStore) -> Result<(), String> {
    let _guard = CODEX_INSTANCE_SAVE_NOTIFY_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    save_instance_store_raw(store)?;
    modules::ssh_server::default_binding_saved(store.default_settings.bind_account_id.as_deref());
    crate::commands::codex_instance_gateway_watchdog::instance_store_saved(store);
    Ok(())
}

fn save_instance_store_raw(store: &InstanceStore) -> Result<(), String> {
    let path = instances_path()?;
    instance_store::save_instance_store(&path, CODEX_INSTANCES_FILE, store)
}

pub fn load_default_settings() -> Result<DefaultInstanceSettings, String> {
    let store = load_instance_store()?;
    Ok(store.default_settings)
}

/// A prepared profile must not launch through a different account's proxy.
pub(crate) fn verify_prepared_launch_binding(
    expected: Option<&str>,
    actual: Option<&str>,
) -> Result<(), String> {
    if expected.is_some() && expected != actual {
        return Err("CODEX_SWITCH_BINDING_FAILED".into());
    }
    Ok(())
}

pub(crate) fn bind_default_account_for_switch(account_id: &str) -> Result<(), String> {
    let updated = update_default_settings(
        Some(Some(account_id.to_owned())), None, None, Some(false), None, None,
    ).map_err(|error| {
        modules::logger::log_warn(&format!("Không cập nhật được tài khoản gắn với phiên bản mặc định của Codex, đã dừng mở: {error}"));
        "CODEX_SWITCH_BINDING_FAILED".to_owned()
    })?;
    verify_prepared_launch_binding(Some(account_id), updated.bind_account_id.as_deref())?;
    let persisted = load_default_settings().map_err(|_| "CODEX_SWITCH_BINDING_FAILED")?;
    verify_prepared_launch_binding(Some(account_id), persisted.bind_account_id.as_deref())
}

/// Persist and verify the API Service binding before returning the expected launch identity.
/// The caller's pre-activation account snapshot is no longer valid after this switch.
pub(crate) fn bind_default_api_service_for_launch() -> Result<&'static str, String> {
    bind_default_account_for_switch(CODEX_API_SERVICE_BIND_ACCOUNT_ID)?;
    Ok(CODEX_API_SERVICE_BIND_ACCOUNT_ID)
}

pub fn update_default_settings(
    bind_account_id: Option<Option<String>>,
    model_routing: Option<Option<CodexInstanceModelRouting>>,
    extra_args: Option<String>,
    follow_local_account: Option<bool>,
    launch_mode: Option<InstanceLaunchMode>,
    auto_sync_threads: Option<bool>,
) -> Result<DefaultInstanceSettings, String> {
    let _lock = CODEX_INSTANCE_STORE_LOCK
        .lock()
        .map_err(|_| "Không lấy được khoá phiên bản")?;
    let mut store = load_instance_store()?;
    let settings = &mut store.default_settings;

    if follow_local_account == Some(true) {
        settings.follow_local_account = true;
        settings.bind_account_id = None;
    }

    if let Some(bind) = bind_account_id {
        settings.bind_account_id = bind;
        settings.follow_local_account = false;
    }

    if let Some(routing) = model_routing {
        settings.model_routing = routing;
    }

    if follow_local_account == Some(false) && settings.bind_account_id.is_none() {
        settings.follow_local_account = false;
    }

    if let Some(args) = extra_args {
        settings.extra_args = args.trim().to_string();
    }

    if let Some(mode) = launch_mode {
        settings.launch_mode = mode;
    }

    if let Some(enabled) = auto_sync_threads {
        settings.auto_sync_threads = enabled;
    }

    let updated = settings.clone();
    save_instance_store(&store)?;
    Ok(updated)
}

pub fn update_default_app_speed(speed: CodexAppSpeed) -> Result<DefaultInstanceSettings, String> {
    let _lock = CODEX_INSTANCE_STORE_LOCK
        .lock()
        .map_err(|_| "Không lấy được khoá phiên bản")?;
    let mut store = load_instance_store()?;
    store.default_settings.app_speed = speed;
    let updated = store.default_settings.clone();
    save_instance_store(&store)?;
    Ok(updated)
}

pub fn get_default_codex_home() -> Result<PathBuf, String> {
    Ok(modules::codex_account::get_codex_home())
}

pub fn get_default_instances_root_dir() -> Result<PathBuf, String> {
    Ok(modules::account::get_data_dir()?
        .join("instances")
        .join("codex"))
}

fn managed_home_comparison_path(path: &Path) -> PathBuf {
    return PathBuf::from(path.to_string_lossy().to_lowercase());
}

pub(crate) fn is_inherited_managed_codex_home(home: &Path) -> bool {
    let comparison_home = managed_home_comparison_path(home);
    let canonical_home = fs::canonicalize(home)
        .ok()
        .as_deref()
        .map(managed_home_comparison_path);
    let within_managed_root = [
        get_default_instances_root_dir().ok(),
        legacy_hardcoded_instances_root_dir().ok().flatten(),
    ]
    .into_iter()
    .flatten()
    .any(|root| {
        comparison_home.starts_with(managed_home_comparison_path(&root))
            || canonical_home.as_ref().is_some_and(|home| {
                fs::canonicalize(&root)
                    .is_ok_and(|root| home.starts_with(managed_home_comparison_path(&root)))
            })
    });
    if within_managed_root {
        return true;
    }
    let Some(app_data) = std::env::var_os("CODEX_ELECTRON_USER_DATA_PATH") else {
        return false;
    };
    // Managed profiles can also be created outside the default instances root.
    let managed_app_data = get_windows_app_user_data_dir(home);
    managed_app_data.is_ok_and(|expected| {
        managed_home_comparison_path(Path::new(&app_data)) == managed_home_comparison_path(&expected)
    })
}

#[cfg(test)]
#[test]
fn inherited_managed_codex_home_matches_managed_profiles_only() {
    let root = get_default_instances_root_dir().unwrap();
    let legacy_root = legacy_hardcoded_instances_root_dir().unwrap().unwrap();
    assert!(is_inherited_managed_codex_home(&root.join("managed-profile")));
    assert!(is_inherited_managed_codex_home(&legacy_root.join("managed-profile")));
    assert!(!is_inherited_managed_codex_home(&root.with_file_name("codex-custom")));
    assert!(!is_inherited_managed_codex_home(&dirs::home_dir().unwrap().join(".codex")));
}

fn legacy_hardcoded_instances_root_dir() -> Result<Option<PathBuf>, String> {
    let appdata =
        std::env::var("APPDATA").map_err(|_| "Không lấy được biến môi trường APPDATA".to_string())?;
    return Ok(Some(
        PathBuf::from(appdata).join(".antigravity_cockpit\\instances\\codex"),
    ));

}

fn migrate_managed_instance_dir(
    instance: &mut InstanceProfile,
    active_root: &Path,
    legacy_root: &Path,
) -> Result<bool, String> {
    let current = PathBuf::from(instance.user_data_dir.trim());
    let relative_path = match current.strip_prefix(legacy_root) {
        Ok(path) if path.components().next().is_some() => path.to_path_buf(),
        _ => return Ok(false),
    };
    let next = active_root.join(relative_path);
    if paths_point_to_same_location(&current, &next) {
        return Ok(false);
    }

    if current.exists() && !next.exists() {
        instance_store::copy_dir_recursive(&current, &next)?;
    }

    instance.user_data_dir = next.to_string_lossy().to_string();
    Ok(true)
}

fn normalize_managed_instance_dirs(store: &mut InstanceStore) -> Result<bool, String> {
    let active_root = get_default_instances_root_dir()?;
    let Some(legacy_root) = legacy_hardcoded_instances_root_dir()? else {
        return Ok(false);
    };
    if paths_point_to_same_location(&active_root, &legacy_root) {
        return Ok(false);
    }

    let mut changed = false;
    for instance in &mut store.instances {
        if migrate_managed_instance_dir(instance, &active_root, &legacy_root)? {
            changed = true;
        }
    }
    Ok(changed)
}

pub fn get_instance_defaults() -> Result<InstanceDefaults, String> {
    let root_dir = get_default_instances_root_dir()?;
    let default_user_data_dir = get_default_codex_home()?;
    Ok(InstanceDefaults {
        root_dir: root_dir.to_string_lossy().to_string(),
        default_user_data_dir: default_user_data_dir.to_string_lossy().to_string(),
    })
}

fn normalize_windows_codex_home_for_hash(path: &Path) -> String {
    let resolved = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    resolved.to_string_lossy().replace('/', "\\").to_lowercase()
}

pub fn get_windows_app_user_data_dir(codex_home: &Path) -> Result<PathBuf, String> {
    let root = get_default_instances_root_dir()?
        .parent()
        .ok_or("Không lấy được thư mục gốc của phiên bản Codex")?
        .join(CODEX_WINDOWS_APP_DATA_DIR_NAME);
    let normalized = normalize_windows_codex_home_for_hash(codex_home);
    let digest = format!("{:x}", md5::compute(normalized.as_bytes()));
    Ok(root.join(digest))
}

fn create_directory_symlink(source: &Path, target: &Path) -> Result<(), String> {
    create_directory_shared_link_or_copy(
        source,
        target,
        |source, target| junction::create(source, target).map_err(|e| e.to_string()),
        |source, target| instance_store::copy_dir_recursive(source, target),
    )
}

fn create_directory_shared_link_or_copy<J, C>(
    source: &Path,
    target: &Path,
    create_junction: J,
    copy_directory: C,
) -> Result<(), String>
where
    J: FnOnce(&Path, &Path) -> Result<(), String>,
    C: FnOnce(&Path, &Path) -> Result<(), String>,
{
    if let Err(junction_error) = create_junction(source, target) {
        modules::logger::log_warn(&format!(
            "Windows directory junction failed, copying shared directory instead: source={}, target={}, error={}",
            display_abs_path(source),
            display_abs_path(target),
            junction_error
        ));
        prepare_directory_copy_fallback_target(target)?;
        copy_directory(source, target).map_err(|copy_error| {
            format!(
                "Không tạo được thư mục dùng chung: junction_error={}, copy_error={}, source={}, target={}",
                junction_error,
                copy_error,
                display_abs_path(source),
                display_abs_path(target)
            )
        })?;
        mark_directory_copy_fallback(target).map_err(|marker_error| {
            format!(
                "Đã chép thư mục dùng chung nhưng không ghi được dấu dự phòng: junction_error={}, marker_error={}, source={}, target={}",
                junction_error,
                marker_error,
                display_abs_path(source),
                display_abs_path(target)
            )
        })?;
        return Ok(());
    }
    Ok(())
}

fn prepare_directory_copy_fallback_target(target: &Path) -> Result<(), String> {
    let Ok(metadata) = fs::symlink_metadata(target) else {
        return Ok(());
    };
    if is_shared_directory_link(&metadata) {
        return remove_symlink(target);
    }
    if metadata.is_dir() && is_directory_empty(target)? {
        return fs::remove_dir(target).map_err(|e| {
            format!(
                "Không dọn được thư mục trống còn lại sau khi tạo liên kết thư mục ({}): {}",
                display_abs_path(target),
                e
            )
        });
    }
    Err(format!(
        "Đường dẫn đích đã có và không trống sau khi tạo liên kết thất bại, từ chối ghi đè: {}",
        display_abs_path(target)
    ))
}

fn mark_directory_copy_fallback(target: &Path) -> Result<(), String> {
    fs::write(
        target.join(CODEX_SHARED_COPY_MARKER_FILE_NAME),
        "cockpit-tools-shared-copy-v1\n",
    )
    .map_err(|e| format!("Không ghi được dấu dự phòng khi chép thư mục: {}", e))
}

fn is_directory_copy_fallback(target: &Path) -> bool {
    target.join(CODEX_SHARED_COPY_MARKER_FILE_NAME).is_file()
}

fn create_file_symlink(source: &Path, target: &Path) -> Result<(), String> {
    fs::copy(source, target)
        .map(|_| ())
        .map_err(|e| format!("Không chép được tệp dùng chung: {}", e))
}

fn remove_symlink(path: &Path) -> Result<(), String> {
    fs::remove_file(path)
        .or_else(|_| fs::remove_dir(path))
        .map_err(|e| format!("Không gỡ được liên kết dùng chung sẵn có: {}", e))
}

fn is_windows_reparse_point(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;

    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

fn is_shared_directory_link(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink() || is_windows_reparse_point(metadata)
}

fn is_directory_empty(path: &Path) -> Result<bool, String> {
    let mut iter = fs::read_dir(path).map_err(|e| format!("Không đọc được thư mục: {}", e))?;
    Ok(iter.next().is_none())
}

fn files_have_same_content(a: &Path, b: &Path) -> Result<bool, String> {
    let meta_a = fs::metadata(a).map_err(|e| format!("Không đọc được thông tin tệp: {}", e))?;
    let meta_b = fs::metadata(b).map_err(|e| format!("Không đọc được thông tin tệp: {}", e))?;
    if meta_a.len() != meta_b.len() {
        return Ok(false);
    }
    let bytes_a = fs::read(a).map_err(|e| format!("Không đọc được tệp: {}", e))?;
    let bytes_b = fs::read(b).map_err(|e| format!("Không đọc được tệp: {}", e))?;
    Ok(bytes_a == bytes_b)
}

fn sorted_entries(path: &Path) -> Result<Vec<fs::DirEntry>, String> {
    let mut entries: Vec<fs::DirEntry> = fs::read_dir(path)
        .map_err(|e| format!("Không đọc được thư mục: {}", e))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Không đọc được mục trong thư mục: {}", e))?;
    entries.sort_by(|a, b| {
        a.file_name()
            .to_string_lossy()
            .cmp(&b.file_name().to_string_lossy())
    });
    Ok(entries)
}

fn directories_are_equivalent(a: &Path, b: &Path) -> Result<bool, String> {
    let entries_a = sorted_entries(a)?;
    let entries_b = sorted_entries(b)?;
    if entries_a.len() != entries_b.len() {
        return Ok(false);
    }

    for (entry_a, entry_b) in entries_a.into_iter().zip(entries_b.into_iter()) {
        if entry_a.file_name() != entry_b.file_name() {
            return Ok(false);
        }

        let path_a = entry_a.path();
        let path_b = entry_b.path();
        let meta_a =
            fs::symlink_metadata(&path_a).map_err(|e| format!("Không đọc được thông tin đường dẫn: {}", e))?;
        let meta_b =
            fs::symlink_metadata(&path_b).map_err(|e| format!("Không đọc được thông tin đường dẫn: {}", e))?;
        let type_a = meta_a.file_type();
        let type_b = meta_b.file_type();

        if type_a.is_symlink() || type_b.is_symlink() {
            return Ok(false);
        }

        if type_a.is_dir() && type_b.is_dir() {
            if !directories_are_equivalent(&path_a, &path_b)? {
                return Ok(false);
            }
            continue;
        }

        if type_a.is_file() && type_b.is_file() {
            if !files_have_same_content(&path_a, &path_b)? {
                return Ok(false);
            }
            continue;
        }

        return Ok(false);
    }

    Ok(true)
}

fn paths_point_to_same_location(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(left), Ok(right)) => left == right,
        _ => a == b,
    }
}

fn display_abs_path(path: &Path) -> String {
    instance_store::display_path(path)
}

fn resolve_link_target(link_path: &Path, target: PathBuf) -> PathBuf {
    if target.is_absolute() {
        target
    } else {
        link_path
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .join(target)
    }
}

fn ensure_instance_skill_directory(
    profile_dir: &Path,
    default_codex_home: &Path,
    relative_path: &Path,
) -> Result<(), String> {
    let instance_dir = profile_dir.join(relative_path);
    let global_dir = default_codex_home.join(relative_path);
    let needs_link = match fs::symlink_metadata(&instance_dir) {
        Ok(metadata) if is_shared_directory_link(&metadata) => {
            let target = fs::read_link(&instance_dir).map_err(|error| {
                format!(
                    "Không đọc được liên kết thư mục Skills của phiên bản ({}): {error}",
                    display_abs_path(&instance_dir)
                )
            })?;
            if !paths_point_to_same_location(&resolve_link_target(&instance_dir, target), &global_dir)
            {
                return Ok(());
            }
            false
        }
        // A real directory is the instance's own choice, even if empty or identical to the default.
        Ok(metadata) if metadata.is_dir() => return Ok(()),
        Ok(_) => {
            return Err(format!(
                "Đường dẫn Skills của phiên bản không phải thư mục ({})",
                display_abs_path(&instance_dir)
            ));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
        Err(error) => {
            return Err(format!(
                "Không đọc được thư mục Skills của phiên bản ({}): {error}",
                display_abs_path(&instance_dir)
            ));
        }
    };
    fs::create_dir_all(&global_dir).map_err(|error| {
        format!("Không tạo được thư mục Skills dùng chung ({}): {error}", display_abs_path(&global_dir))
    })?;
    if !needs_link {
        return Ok(());
    }
    if let Some(parent) = instance_dir.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            format!("Không tạo được thư mục cha của Skills cho phiên bản ({}): {error}", display_abs_path(parent))
        })?;
    }
    create_directory_symlink(&global_dir, &instance_dir)
}

fn sync_shared_directory(
    profile_dir: &Path,
    default_codex_home: &Path,
    relative_path: &Path,
) -> Result<(), String> {
    let global_dir = default_codex_home.join(relative_path);
    let instance_dir = profile_dir.join(relative_path);
    let relative_display = relative_path.to_string_lossy();

    fs::create_dir_all(&global_dir).map_err(|e| {
        format!(
            "Không tạo được thư mục dùng chung ({}): {}",
            display_abs_path(&global_dir),
            e
        )
    })?;
    if let Some(parent) = instance_dir.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            format!(
                "Không tạo được thư mục cha của thư mục dùng chung cho phiên bản ({}): {}",
                display_abs_path(parent),
                e
            )
        })?;
    }

    if !instance_dir.exists() {
        return create_directory_symlink(&global_dir, &instance_dir);
    }

    let metadata = fs::symlink_metadata(&instance_dir).map_err(|e| {
        format!(
            "Không đọc được thông tin thư mục dùng chung của phiên bản ({}): {}",
            display_abs_path(&instance_dir),
            e
        )
    })?;
    if is_shared_directory_link(&metadata) {
        let current_target = fs::read_link(&instance_dir).map_err(|e| {
            format!(
                "Không đọc được liên kết thư mục dùng chung của phiên bản ({}): {}",
                display_abs_path(&instance_dir),
                e
            )
        })?;
        let resolved_target = resolve_link_target(&instance_dir, current_target);
        if paths_point_to_same_location(&resolved_target, &global_dir) {
            return Ok(());
        }
        remove_symlink(&instance_dir)?;
        return create_directory_symlink(&global_dir, &instance_dir);
    }

    if is_directory_copy_fallback(&instance_dir) {
        modules::logger::log_warn(&format!(
            "Windows shared directory is using a generated copy fallback; keeping it without destructive resync: path={}",
            display_abs_path(&instance_dir)
        ));
        return Ok(());
    }

    if !metadata.is_dir() {
        return Err(format!(
            "Đường dẫn dùng chung của phiên bản không phải thư mục ({}): {}",
            relative_display,
            display_abs_path(&instance_dir)
        ));
    }

    let instance_empty = is_directory_empty(&instance_dir)?;
    let global_empty = is_directory_empty(&global_dir)?;
    if instance_empty {
        fs::remove_dir(&instance_dir).map_err(|e| {
            format!(
                "Không dọn được thư mục dùng chung trống của phiên bản ({}): {}",
                display_abs_path(&instance_dir),
                e
            )
        })?;
        return create_directory_symlink(&global_dir, &instance_dir);
    }

    if global_empty {
        fs::remove_dir(&global_dir).map_err(|e| {
            format!(
                "Không xoá được thư mục dùng chung trống ({}): {}",
                display_abs_path(&global_dir),
                e
            )
        })?;
        instance_store::copy_dir_recursive(&instance_dir, &global_dir).map_err(|e| {
            format!(
                "Không chuyển được thư mục của phiên bản sang chỗ dùng chung ({}): {}",
                display_abs_path(&instance_dir),
                e
            )
        })?;
        fs::remove_dir_all(&instance_dir).map_err(|e| {
            format!(
                "Không dọn được thư mục dùng chung của phiên bản ({}): {}",
                display_abs_path(&instance_dir),
                e
            )
        })?;
        return create_directory_symlink(&global_dir, &instance_dir);
    }

    if directories_are_equivalent(&instance_dir, &global_dir)? {
        fs::remove_dir_all(&instance_dir).map_err(|e| {
            format!(
                "Không dọn được thư mục dùng chung của phiên bản ({}): {}",
                display_abs_path(&instance_dir),
                e
            )
        })?;
        return create_directory_symlink(&global_dir, &instance_dir);
    }

    // Both directories contain different user data. Keep the instance's local
    // skills/rules intact instead of replacing them with the default profile.
    modules::logger::log_info(&format!(
        "[Codex Instance] Preserving distinct instance directory: path={}, shared={}",
        display_abs_path(&instance_dir),
        relative_display,
    ));
    Ok(())
}

fn sync_shared_file(
    profile_dir: &Path,
    default_codex_home: &Path,
    relative_path: &Path,
) -> Result<(), String> {
    let global_file = default_codex_home.join(relative_path);
    let instance_file = profile_dir.join(relative_path);
    let relative_display = relative_path.to_string_lossy();

    if let Some(parent) = global_file.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            format!(
                "Không tạo được thư mục cha của tệp dùng chung ({}): {}",
                display_abs_path(parent),
                e
            )
        })?;
    }
    if let Some(parent) = instance_file.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            format!(
                "Không tạo được thư mục cha của tệp dùng chung cho phiên bản ({}): {}",
                display_abs_path(parent),
                e
            )
        })?;
    }

    if !global_file.exists() {
        if instance_file.exists() {
            let meta = fs::symlink_metadata(&instance_file).map_err(|e| {
                format!(
                    "Không đọc được thông tin tệp dùng chung của phiên bản ({}): {}",
                    display_abs_path(&instance_file),
                    e
                )
            })?;
            if meta.file_type().is_symlink() {
                remove_symlink(&instance_file)?;
            } else if meta.is_file() {
                fs::copy(&instance_file, &global_file).map_err(|e| {
                    format!(
                        "Không chuyển được tệp của phiên bản sang chỗ dùng chung ({} -> {}): {}",
                        display_abs_path(&instance_file),
                        display_abs_path(&global_file),
                        e
                    )
                })?;
                fs::remove_file(&instance_file).map_err(|e| {
                    format!(
                        "Không dọn được tệp dùng chung của phiên bản ({}): {}",
                        display_abs_path(&instance_file),
                        e
                    )
                })?;
            } else {
                return Err(format!(
                    "Đường dẫn tệp dùng chung của phiên bản không phải tệp ({}): {}",
                    relative_display,
                    display_abs_path(&instance_file)
                ));
            }
        } else {
            return Ok(());
        }
    }

    let global_meta = fs::metadata(&global_file).map_err(|e| {
        format!(
            "Không đọc được thông tin tệp dùng chung ({}): {}",
            display_abs_path(&global_file),
            e
        )
    })?;
    if !global_meta.is_file() {
        return Err(format!(
            "Đường dẫn tệp dùng chung không phải tệp ({}): {}",
            relative_display,
            display_abs_path(&global_file)
        ));
    }

    if !instance_file.exists() {
        return create_file_symlink(&global_file, &instance_file);
    }

    let instance_meta = fs::symlink_metadata(&instance_file).map_err(|e| {
        format!(
            "Không đọc được thông tin tệp dùng chung của phiên bản ({}): {}",
            display_abs_path(&instance_file),
            e
        )
    })?;
    if instance_meta.file_type().is_symlink() {
        let current_target = fs::read_link(&instance_file).map_err(|e| {
            format!(
                "Không đọc được liên kết tệp dùng chung của phiên bản ({}): {}",
                display_abs_path(&instance_file),
                e
            )
        })?;
        let resolved_target = resolve_link_target(&instance_file, current_target);
        if paths_point_to_same_location(&resolved_target, &global_file) {
            return Ok(());
        }
        remove_symlink(&instance_file)?;
        return create_file_symlink(&global_file, &instance_file);
    }

    if !instance_meta.is_file() {
        return Err(format!(
            "Đường dẫn tệp dùng chung của phiên bản không phải tệp ({}): {}",
            relative_display,
            display_abs_path(&instance_file)
        ));
    }

    if files_have_same_content(&instance_file, &global_file)? {
        fs::remove_file(&instance_file).map_err(|e| {
            format!(
                "Không dọn được tệp dùng chung của phiên bản ({}): {}",
                display_abs_path(&instance_file),
                e
            )
        })?;
        return create_file_symlink(&global_file, &instance_file);
    }

    modules::logger::log_info(&format!(
        "[Codex Instance] Preserving distinct instance file: path={}, shared={}",
        display_abs_path(&instance_file),
        relative_display,
    ));
    Ok(())
}

#[cfg(test)]
mod shared_preservation_tests {
    include!("codex_instance_shared_preservation_tests.rs");
}

pub fn ensure_instance_shared_skills(profile_dir: &Path) -> Result<(), String> {
    let default_codex_home = get_default_codex_home()?;
    if paths_point_to_same_location(profile_dir, &default_codex_home) {
        return Ok(());
    }
    fs::create_dir_all(profile_dir).map_err(|e| format!("Không tạo được thư mục phiên bản: {}", e))?;

    ensure_instance_skill_directory(
        profile_dir,
        &default_codex_home,
        Path::new(CODEX_SHARED_SKILLS_DIR_NAME),
    )?;
    sync_shared_directory(
        profile_dir,
        &default_codex_home,
        Path::new(CODEX_SHARED_RULES_DIR_NAME),
    )?;
    let vendor_skills = Path::new(CODEX_SHARED_VENDOR_IMPORTS_SKILLS_DIR);
    let global_vendor_skills = default_codex_home.join(vendor_skills);
    // An occupied optional path must survive copying, including a regular file in the source.
    let vendor_skills_unavailable = match fs::symlink_metadata(&global_vendor_skills) {
        Ok(metadata) if is_shared_directory_link(&metadata) => {
            match fs::metadata(&global_vendor_skills) {
                Ok(target) => target.is_file(),
                Err(error) => error.kind() == std::io::ErrorKind::NotFound,
            }
        }
        Ok(metadata) => metadata.is_file(),
        Err(_) => false,
    };
    if vendor_skills_unavailable {
        modules::logger::log_warn(&format!(
            "[Codex Instance] Skipping vendor skills sharing: {}",
            display_abs_path(&global_vendor_skills)
        ));
    } else {
        ensure_instance_skill_directory(profile_dir, &default_codex_home, vendor_skills)?;
    }
    sync_shared_file(
        profile_dir,
        &default_codex_home,
        Path::new(CODEX_SHARED_AGENTS_FILE_NAME),
    )?;

    Ok(())
}

include!("codex_instance_creation.rs");

pub fn update_instance(params: UpdateInstanceParams) -> Result<InstanceProfile, String> {
    let _lock = CODEX_INSTANCE_STORE_LOCK
        .lock()
        .map_err(|_| "Không lấy được khoá phiên bản")?;
    let mut store = load_instance_store()?;
    let index = store
        .instances
        .iter()
        .position(|instance| instance.id == params.instance_id)
        .ok_or("Phiên bản không tồn tại")?;

    let current_id = store.instances[index].id.clone();
    let current_dir = store.instances[index].user_data_dir.clone();
    let next_name = params
        .name
        .as_ref()
        .map(|name| instance_store::normalize_name(name))
        .transpose()?;

    if let Some(ref normalized) = next_name {
        instance_store::ensure_unique(&store, normalized, &current_dir, Some(&current_id))?;
    }

    let instance = &mut store.instances[index];
    if let Some(normalized) = next_name {
        instance.name = normalized;
    }
    if let Some(ref extra_args) = params.extra_args {
        instance.extra_args = extra_args.trim().to_string();
    }
    if let Some(working_dir) = params.working_dir {
        instance.working_dir = if working_dir.trim().is_empty() {
            None
        } else {
            Some(working_dir.trim().to_string())
        };
    }
    if let Some(bind) = params.bind_account_id.clone() {
        instance.bind_account_id = bind;
    }
    if let Some(routing) = params.model_routing.clone() {
        instance.model_routing = routing;
    }
    if let Some(mode) = params.launch_mode {
        instance.launch_mode = mode;
    }
    if let Some(speed) = params.app_speed {
        instance.app_speed = speed;
    }

    let updated = instance.clone();
    save_instance_store(&store)?;
    Ok(updated)
}

pub fn update_bound_instances_app_speed(
    account_id: &str,
    speed: CodexAppSpeed,
) -> Result<Vec<InstanceProfile>, String> {
    let target_account_id = account_id.trim();
    if target_account_id.is_empty() {
        return Ok(Vec::new());
    }

    let _lock = CODEX_INSTANCE_STORE_LOCK
        .lock()
        .map_err(|_| "Không lấy được khoá phiên bản")?;
    let mut store = load_instance_store()?;
    let mut changed = false;
    let mut updated_instances = Vec::new();

    for instance in &mut store.instances {
        if instance.bind_account_id.as_deref() != Some(target_account_id) {
            continue;
        }
        if instance.app_speed != speed {
            instance.app_speed = speed.clone();
            changed = true;
        }
        updated_instances.push(instance.clone());
    }

    if changed {
        save_instance_store(&store)?;
    }

    Ok(updated_instances)
}

pub fn delete_instance(instance_id: &str) -> Result<(), String> {
    delete_instance_with(instance_id, modules::instance::delete_instance_directory)
}

fn delete_instance_with(
    instance_id: &str,
    delete_directory: impl Fn(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let _creation_guard = crate::modules::instance_storage_cleanup::protect_instance_creation()?;
    let user_data_dir = {
        let _lock = CODEX_INSTANCE_STORE_LOCK.lock().map_err(|_| "Không lấy được khoá phiên bản")?;
        load_instance_store()?
            .instances
            .into_iter()
            .find(|instance| instance.id == instance_id)
            .ok_or("Phiên bản không tồn tại")?
            .user_data_dir
    };

    if !user_data_dir.trim().is_empty() {
        let dir_path = PathBuf::from(&user_data_dir);
        // Resolve the canonical home before moving it to the trash: desktop data
        // is keyed by the original resolved path, including symlinked homes.
        let app_user_data_dir = get_windows_app_user_data_dir(&dir_path)?;
        delete_directory(&dir_path)?;
        delete_directory(&app_user_data_dir)?;
    }

    let _lock = CODEX_INSTANCE_STORE_LOCK.lock().map_err(|_| "Không lấy được khoá phiên bản")?;
    let mut store = load_instance_store()?;
    store.instances.retain(|instance| instance.id != instance_id);
    save_instance_store(&store)?;
    Ok(())
}

pub fn update_instance_after_start(instance_id: &str, pid: u32) -> Result<InstanceProfile, String> {
    let _lock = CODEX_INSTANCE_STORE_LOCK
        .lock()
        .map_err(|_| "Không lấy được khoá phiên bản")?;
    let mut store = load_instance_store()?;
    let mut updated = None;
    for instance in &mut store.instances {
        if instance.id == instance_id {
            instance.last_launched_at = Some(Utc::now().timestamp_millis());
            instance.last_pid = Some(pid);
            updated = Some(instance.clone());
            break;
        }
    }
    let updated = updated.ok_or("Phiên bản không tồn tại")?;
    save_instance_store(&store)?;
    Ok(updated)
}

pub fn update_instance_after_cli_prepare(instance_id: &str) -> Result<InstanceProfile, String> {
    let _lock = CODEX_INSTANCE_STORE_LOCK
        .lock()
        .map_err(|_| "Không lấy được khoá phiên bản")?;
    let mut store = load_instance_store()?;
    let mut updated = None;
    for instance in &mut store.instances {
        if instance.id == instance_id {
            instance.last_launched_at = Some(Utc::now().timestamp_millis());
            instance.last_pid = None;
            updated = Some(instance.clone());
            break;
        }
    }
    let updated = updated.ok_or("Phiên bản không tồn tại")?;
    save_instance_store(&store)?;
    Ok(updated)
}

pub fn update_instance_pid(instance_id: &str, pid: Option<u32>) -> Result<InstanceProfile, String> {
    let _lock = CODEX_INSTANCE_STORE_LOCK
        .lock()
        .map_err(|_| "Không lấy được khoá phiên bản")?;
    let mut store = load_instance_store()?;
    let mut updated = None;
    for instance in &mut store.instances {
        if instance.id == instance_id {
            instance.last_pid = pid;
            updated = Some(instance.clone());
            break;
        }
    }
    let updated = updated.ok_or("Phiên bản không tồn tại")?;
    save_instance_store(&store)?;
    Ok(updated)
}

/// Id of the default instance, the same as in the frontend and other modules.
pub(crate) const CODEX_DEFAULT_INSTANCE_ID: &str = "__default__";

/// Turns off the mixed routing of an instance and keeps the channel settings.
///
/// Used when the bound account becomes a plain API key or API service account, or when the user stops the gateway.
/// Routing has to step aside instead of blocking a switch or launch.
pub fn disable_model_routing(instance_id: &str) -> Result<bool, String> {
    let instance_id = instance_id.trim();
    if instance_id.is_empty() {
        return Ok(false);
    }
    if instance_id == CODEX_DEFAULT_INSTANCE_ID {
        let current = load_default_settings()?;
        let Some(routing) = current.model_routing.clone().filter(|routing| routing.enabled) else {
            return Ok(false);
        };
        update_default_settings(
            None,
            Some(Some(CodexInstanceModelRouting {
                enabled: false,
                ..routing
            })),
            None,
            None,
            None,
            None,
        )?;
        return Ok(true);
    }
    let store = load_instance_store()?;
    let Some(routing) = store
        .instances
        .iter()
        .find(|item| item.id == instance_id)
        .and_then(|item| item.model_routing.clone())
        .filter(|routing| routing.enabled)
    else {
        return Ok(false);
    };
    update_instance(UpdateInstanceParams {
        instance_id: instance_id.to_string(),
        name: None,
        working_dir: None,
        extra_args: None,
        bind_account_id: None,
        model_routing: Some(Some(CodexInstanceModelRouting {
            enabled: false,
            ..routing
        })),
        launch_mode: None,
        app_speed: None,
    })?;
    Ok(true)
}

/// Mixed routing settings of an instance, if routing is on.
pub fn load_enabled_model_routing(
    instance_id: &str,
) -> Result<CodexInstanceModelRouting, String> {
    let instance_id = instance_id.trim();
    if instance_id == CODEX_DEFAULT_INSTANCE_ID {
        return load_default_settings()?
            .model_routing
            .filter(|routing| routing.enabled)
            .ok_or_else(|| "Phiên bản này chưa bật định tuyến kết hợp".to_string());
    }
    load_instance_store()?
        .instances
        .into_iter()
        .find(|item| item.id == instance_id)
        .and_then(|item| item.model_routing)
        .filter(|routing| routing.enabled)
        .ok_or_else(|| "Phiên bản này chưa bật định tuyến kết hợp".to_string())
}

/// Profile folder of the given or the default instance.
pub fn profile_dir_for_instance(instance_id: &str) -> Result<PathBuf, String> {
    let instance_id = instance_id.trim();
    if instance_id == CODEX_DEFAULT_INSTANCE_ID {
        return get_default_codex_home();
    }
    load_instance_store()?
        .instances
        .into_iter()
        .find(|item| item.id == instance_id)
        .map(|item| PathBuf::from(item.user_data_dir))
        .ok_or_else(|| "Phiên bản không tồn tại".to_string())
}

/// Whether the routing or its base account uses one of the given accounts.
fn routing_references_accounts(
    routing: &CodexInstanceModelRouting,
    bind_account_id: Option<&str>,
    deleted: &HashSet<&str>,
) -> bool {
    if let Some(bind_account_id) = bind_account_id.map(str::trim).filter(|value| !value.is_empty()) {
        let resolved = parse_provider_gateway_bind_account_id(bind_account_id)
            .unwrap_or_else(|| bind_account_id.to_string());
        if deleted.contains(resolved.trim()) {
            return true;
        }
    }
    routing
        .routes
        .iter()
        .any(|route| deleted.contains(route.provider_account_id.trim()))
}

/// After accounts are deleted, turns off mixed routing that uses them and keeps the channel settings.
/// Returns the ids of the instances.
///
/// Leaving it on would only make the monitor retry a gateway that cannot work.
pub fn disable_model_routing_for_deleted_accounts(
    deleted_account_ids: &[String],
) -> Result<Vec<String>, String> {
    let deleted: HashSet<&str> = deleted_account_ids
        .iter()
        .map(|id| id.trim())
        .filter(|id| !id.is_empty())
        .collect();
    if deleted.is_empty() {
        return Ok(Vec::new());
    }

    let mut affected = Vec::new();
    let settings = load_default_settings()?;
    if settings.model_routing.as_ref().is_some_and(|routing| {
        routing.enabled
            && routing_references_accounts(
                routing,
                settings.bind_account_id.as_deref(),
                &deleted,
            )
    }) {
        disable_model_routing(CODEX_DEFAULT_INSTANCE_ID)?;
        affected.push(CODEX_DEFAULT_INSTANCE_ID.to_string());
    }
    for instance in load_instance_store()?.instances {
        let Some(routing) = instance.model_routing.as_ref().filter(|r| r.enabled) else {
            continue;
        };
        if routing_references_accounts(routing, instance.bind_account_id.as_deref(), &deleted) {
            disable_model_routing(&instance.id)?;
            affected.push(instance.id.clone());
        }
    }
    Ok(affected)
}

pub fn update_default_pid(pid: Option<u32>) -> Result<DefaultInstanceSettings, String> {
    let _lock = CODEX_INSTANCE_STORE_LOCK
        .lock()
        .map_err(|_| "Không lấy được khoá phiên bản")?;
    let mut store = load_instance_store()?;
    store.default_settings.last_pid = pid;
    let updated = store.default_settings.clone();
    save_instance_store(&store)?;
    Ok(updated)
}

pub fn clear_all_pids() -> Result<(), String> {
    let _lock = CODEX_INSTANCE_STORE_LOCK
        .lock()
        .map_err(|_| "Không lấy được khoá phiên bản")?;
    let mut store = load_instance_store()?;
    store.default_settings.last_pid = None;
    for instance in &mut store.instances {
        instance.last_pid = None;
    }
    save_instance_store(&store)?;
    Ok(())
}

fn replace_instance_account_reference(value: &mut Option<String>, old_id: &str, new_id: &str) -> bool {
    let Some(current) = value.as_deref() else { return false; };
    let replacement = if current.trim() == old_id {
        Some(new_id.to_string())
    } else if parse_provider_gateway_bind_account_id(current).as_deref() == Some(old_id) {
        provider_gateway_bind_account_id(new_id)
    } else { None };
    if let Some(replacement) = replacement { *value = Some(replacement); true } else { false }
}

fn replace_instance_routing_references(routing: &mut Option<CodexInstanceModelRouting>, old_id: &str, new_id: &str) -> bool {
    let mut changed = false;
    if let Some(routing) = routing {
        for route in &mut routing.routes {
            if route.provider_account_id.trim() == old_id {
                route.provider_account_id = new_id.to_string();
                changed = true;
            }
        }
    }
    changed
}

fn replace_instance_store_account_references(store: &mut InstanceStore, old_id: &str, new_id: &str) -> bool {
    let settings = &mut store.default_settings;
    let mut changed = replace_instance_account_reference(&mut settings.bind_account_id, old_id, new_id);
    if changed { settings.follow_local_account = false; }
    changed |= replace_instance_routing_references(&mut settings.model_routing, old_id, new_id);
    for instance in &mut store.instances {
        changed |= replace_instance_account_reference(&mut instance.bind_account_id, old_id, new_id);
        changed |= replace_instance_routing_references(&mut instance.model_routing, old_id, new_id);
    }
    changed
}

pub fn replace_bind_account_references(old_account_id: &str, new_account_id: &str) -> Result<(), String> {
    let old_id = old_account_id.trim();
    let new_id = new_account_id.trim();
    if old_id.is_empty() || new_id.is_empty() || old_id == new_id { return Ok(()); }
    let _lock = CODEX_INSTANCE_STORE_LOCK.lock().map_err(|_| "Không lấy được khoá phiên bản")?;
    let mut store = load_instance_store()?;
    if replace_instance_store_account_references(&mut store, old_id, new_id) {
        save_instance_store(&store)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "codex_instance_account_reference_tests.rs"]
mod account_reference_tests;

pub async fn inject_account_to_profile(profile_dir: &Path, account_id: &str) -> Result<(), String> {
    modules::codex_account::prepare_account_for_injection_from_auth_dir(
        account_id,
        Some(profile_dir),
    )
    .await
    .map(|_| ())
}

/// For a launch by the user: check the credentials again and ignore an earlier refresh failure.
pub async fn inject_account_to_profile_for_launch(
    profile_dir: &Path,
    account_id: &str,
) -> Result<(), String> {
    modules::codex_account::prepare_account_for_instance_launch_from_auth_dir(
        account_id,
        Some(profile_dir),
    )
    .await
    .map(|_| ())
}

/// The access_token was refreshed before the launch, so only write the newest credentials and do not use
/// refresh_token again. The official online check belongs to a switch.
pub async fn project_preflighted_account_to_profile_for_launch(
    profile_dir: &Path,
    account_id: &str,
) -> Result<(), String> {
    modules::codex_account::project_preflighted_account_for_instance_launch(account_id, profile_dir)
        .await
        .map(|_| ())
}

#[cfg(test)]
mod windows_shared_directory_tests {
    use super::*;

    #[test]
    fn failed_junction_copies_shared_directory_with_fallback_marker() {
        let root =
            std::env::temp_dir().join(format!("codex-junction-copy-fallback-{}", Uuid::new_v4()));
        let source = root.join("source");
        let target = root.join("target");
        fs::create_dir_all(source.join("nested")).expect("create source directory");
        fs::write(source.join("nested").join("probe.txt"), "shared").expect("write source probe");

        create_directory_shared_link_or_copy(
            &source,
            &target,
            |_, _| Err("junction unavailable".to_string()),
            |source, target| instance_store::copy_dir_recursive(source, target),
        )
        .expect("copy fallback");
        assert!(is_directory_copy_fallback(&target));

        fs::write(target.join("user-added.txt"), "keep").expect("write fallback user file");
        assert!(is_directory_copy_fallback(&target));
        assert!(target.join("user-added.txt").exists());

        fs::remove_dir_all(root).expect("remove test directory");
    }
}

#[cfg(test)]
include!("codex_instance_profile_copy_tests.rs");
