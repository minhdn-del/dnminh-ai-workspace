//! 系统托盘模块
//! 管理系统托盘图标和菜单

#[cfg(not(target_os = "macos"))]
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[cfg(target_os = "macos")]
use tauri::image::Image;
#[cfg(not(target_os = "macos"))]
use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{
    tray::{TrayIcon, TrayIconBuilder},
    Emitter, Runtime,
};
use tracing::info;

#[cfg(target_os = "macos")]
use crate::modules::config::TrayIconStyle;
use crate::modules::logger;

#[path = "tray_click.rs"]
mod tray_click;
use tray_click::handle_tray_event;

/// 托盘菜单 ID
pub const TRAY_ID: &str = "main-tray";

#[cfg(target_os = "macos")]
const MACOS_STATUS_ITEM_AUTOSAVE_NAME: &str = "com.jlcodes.cockpit-tools.main-tray";

#[cfg(target_os = "macos")]
static MACOS_TRAY_SKIP_LOGGED: AtomicBool = AtomicBool::new(false);

/// How long a rebuild request waits for its neighbours before the menu is built.
///
/// Long enough to swallow a quota sweep's fan-out, short enough that a tray the
/// user opens right after switching accounts already shows the new state.
const TRAY_MENU_COALESCE_WINDOW: std::time::Duration = std::time::Duration::from_millis(150);

/// Rebuild requests received since the pending rebuild last took a batch.
static TRAY_MENU_REQUESTS: AtomicUsize = AtomicUsize::new(0);
/// Whether a worker is already committed to serving the outstanding requests.
static TRAY_MENU_REBUILD_SCHEDULED: AtomicBool = AtomicBool::new(false);
/// Newest tray snapshot waiting to be applied on the UI thread.
/// Older queued applies compare against this and drop themselves.
#[cfg(not(target_os = "macos"))]
static TRAY_MENU_APPLY_GENERATION: AtomicUsize = AtomicUsize::new(0);

/// 单层最多直出的平台数量（超出进入“更多平台”子菜单）
#[cfg(any(test, not(target_os = "macos")))]
const TRAY_PLATFORM_MAX_VISIBLE: usize = 6;

#[cfg(any(test, not(target_os = "macos")))]
fn next_tray_menu_apply_generation(slot: &AtomicUsize) -> usize {
    slot.fetch_add(1, Ordering::AcqRel).wrapping_add(1)
}

#[cfg(any(test, not(target_os = "macos")))]
fn is_stale_tray_menu_apply(slot: &AtomicUsize, generation: usize) -> bool {
    slot.load(Ordering::Acquire) != generation
}

#[cfg(any(test, not(target_os = "macos")))]
fn split_tray_menu_visible_overflow<T>(
    mut entries: Vec<T>,
    max_visible: usize,
) -> (Vec<T>, Vec<T>) {
    let split_index = entries.len().min(max_visible);
    let overflow = entries.split_off(split_index);
    (entries, overflow)
}

#[cfg(target_os = "macos")]
const MACOS_TRAY_TEMPLATE_ICON_SIZE: u32 = 36;

#[cfg(target_os = "macos")]
const MACOS_TRAY_TEMPLATE_FALLBACK_RGB: u8 = 225;

#[cfg(target_os = "macos")]
fn build_macos_template_tray_icon() -> Result<Image<'static>, tauri::Error> {
    let source = Image::from_bytes(include_bytes!("../../icons/tray/status-template.png"))?;
    let source_width = source.width();
    let source_height = source.height();
    let source_rgba = source.rgba();
    let target_size = MACOS_TRAY_TEMPLATE_ICON_SIZE;
    let mut target_rgba = Vec::with_capacity((target_size * target_size * 4) as usize);

    for target_y in 0..target_size {
        let src_y_start = target_y * source_height / target_size;
        let src_y_end = ((target_y + 1) * source_height / target_size)
            .max(src_y_start + 1)
            .min(source_height);

        for target_x in 0..target_size {
            let src_x_start = target_x * source_width / target_size;
            let src_x_end = ((target_x + 1) * source_width / target_size)
                .max(src_x_start + 1)
                .min(source_width);

            let mut alpha_sum: u32 = 0;
            let mut sample_count: u32 = 0;
            for src_y in src_y_start..src_y_end {
                for src_x in src_x_start..src_x_end {
                    let index = ((src_y * source_width + src_x) * 4 + 3) as usize;
                    alpha_sum += source_rgba[index] as u32;
                    sample_count += 1;
                }
            }

            let alpha = if sample_count == 0 {
                0
            } else {
                (alpha_sum / sample_count) as u8
            };
            target_rgba.extend_from_slice(&[
                MACOS_TRAY_TEMPLATE_FALLBACK_RGB,
                MACOS_TRAY_TEMPLATE_FALLBACK_RGB,
                MACOS_TRAY_TEMPLATE_FALLBACK_RGB,
                alpha,
            ]);
        }
    }

    Ok(Image::new_owned(target_rgba, target_size, target_size))
}

#[cfg(target_os = "macos")]
fn macos_tray_icon_for_style<'a, R: Runtime>(
    app: &'a tauri::AppHandle<R>,
    style: TrayIconStyle,
) -> Result<(Image<'a>, bool), tauri::Error> {
    match style {
        TrayIconStyle::Template => Ok((build_macos_template_tray_icon()?, true)),
        TrayIconStyle::Color => Ok((
            app.default_window_icon()
                .expect("default window icon should exist")
                .clone(),
            false,
        )),
    }
}

#[cfg(target_os = "macos")]
fn configure_macos_status_item_identity<R: Runtime>(tray: &TrayIcon<R>) {
    let result = tray.with_inner_tray_icon(|tray_icon| {
        let Some(status_item) = tray_icon.ns_status_item() else {
            return "status_item=none".to_string();
        };

        let autosave_name = objc2_foundation::NSString::from_str(MACOS_STATUS_ITEM_AUTOSAVE_NAME);
        status_item.setAutosaveName(Some(&autosave_name));
        status_item.setVisible(true);
        status_item.setLength(objc2_app_kit::NSVariableStatusItemLength);

        let current_autosave_name = status_item.autosaveName().to_string();
        format!(
            "autosave_name={}, visible={}, length={}",
            current_autosave_name,
            status_item.isVisible(),
            status_item.length()
        )
    });

    match result {
        Ok(detail) => logger::log_info(&format!("[Tray] macOS 状态栏项目身份已设置: {}", detail)),
        Err(err) => logger::log_warn(&format!("[Tray] macOS 状态栏项目身份设置失败: {}", err)),
    }
}

#[cfg(target_os = "macos")]
pub fn apply_tray_icon_style<R: Runtime>(app: &tauri::AppHandle<R>) -> Result<(), String> {
    let config = crate::modules::config::get_user_config();
    if !config.show_tray_icon {
        return Ok(());
    }
    let style = config.tray_icon_style;
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let (icon, icon_as_template) =
            macos_tray_icon_for_style(app, style).map_err(|err| err.to_string())?;
        let icon_width = icon.width();
        let icon_height = icon.height();
        tray.set_icon(Some(icon)).map_err(|err| err.to_string())?;
        tray.set_icon_as_template(icon_as_template)
            .map_err(|err| err.to_string())?;
        let rect_log = match tray.rect() {
            Ok(Some(rect)) => format!("rect={:?}", rect),
            Ok(None) => "rect=none".to_string(),
            Err(err) => format!("rect_error={}", err),
        };
        logger::log_info(&format!(
            "[Tray] macOS 菜单栏图标样式已应用: style={}, icon={}x{}, template={}, {}",
            style.as_str(),
            icon_width,
            icon_height,
            icon_as_template,
            rect_log
        ));
    }
    Ok(())
}

pub(crate) fn set_tray_visibility<R: Runtime>(
    app: &tauri::AppHandle<R>,
    visible: bool,
) -> Result<(), String> {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        tray.set_visible(visible).map_err(|err| err.to_string())?;
        #[cfg(target_os = "macos")]
        if visible {
            // Showing the icon again creates a new native status item.
            configure_macos_status_item_identity(&tray);
            apply_tray_icon_style(app)?;
        }
    } else if visible {
        create_tray_skeleton(app).map_err(|err| err.to_string())?;
    }
    if visible {
        update_tray_menu(app)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum PlatformId {
    Antigravity,
    Codex,
    Claude,

    Grok,
    Codebuddy,
    CodebuddyCn,
    Zcode,
    Workbuddy,
}

impl PlatformId {
    pub(crate) fn default_order() -> [Self; 19] {
        [
            Self::Claude,
            Self::Codex,
            Self::Antigravity,
            Self::Grok,
            Self::Codebuddy,
            Self::CodebuddyCn,
            Self::Zcode,
            Self::Workbuddy,
        ]
    }

    pub(crate) fn from_str(value: &str) -> Option<Self> {
        match value {
            crate::modules::tray_layout::PLATFORM_ANTIGRAVITY => Some(Self::Antigravity),
            crate::modules::tray_layout::PLATFORM_CODEX => Some(Self::Codex),
            crate::modules::tray_layout::PLATFORM_CLAUDE_MANAGER => Some(Self::Claude),
            crate::modules::tray_layout::PLATFORM_GROK => Some(Self::Grok),
            crate::modules::tray_layout::PLATFORM_CODEBUDDY => Some(Self::Codebuddy),
            crate::modules::tray_layout::PLATFORM_CODEBUDDY_CN => Some(Self::CodebuddyCn),
            crate::modules::tray_layout::PLATFORM_ZCODE => Some(Self::Zcode),
            crate::modules::tray_layout::PLATFORM_WORKBUDDY => Some(Self::Workbuddy),
            _ => None,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Antigravity => crate::modules::tray_layout::PLATFORM_ANTIGRAVITY,
            Self::Codex => crate::modules::tray_layout::PLATFORM_CODEX,
            Self::Claude => crate::modules::tray_layout::PLATFORM_CLAUDE_MANAGER,
            Self::Grok => crate::modules::tray_layout::PLATFORM_GROK,
            Self::Codebuddy => crate::modules::tray_layout::PLATFORM_CODEBUDDY,
            Self::CodebuddyCn => crate::modules::tray_layout::PLATFORM_CODEBUDDY_CN,
            Self::Zcode => crate::modules::tray_layout::PLATFORM_ZCODE,
            Self::Workbuddy => crate::modules::tray_layout::PLATFORM_WORKBUDDY,
        }
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Antigravity => "Antigravity IDE",
            Self::Codex => "Codex",
            Self::Claude => "Claude",
            Self::Grok => "Grok CLI",
            Self::Codebuddy => "CodeBuddy",
            Self::CodebuddyCn => "CodeBuddy CN",
            Self::Zcode => "ZCode",
            Self::Workbuddy => "WorkBuddy",
        }
    }

    pub(crate) fn nav_target(self) -> &'static str {
        match self {
            Self::Antigravity => "overview",
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::Grok => "grok",
            Self::Codebuddy => "codebuddy",
            Self::CodebuddyCn => "codebuddy-cn",
            Self::Zcode => "zcode",
            Self::Workbuddy => "workbuddy",
        }
    }
}

/// 菜单项 ID
pub mod menu_ids {
    pub const SHOW_WINDOW: &str = "show_window";
    pub const REFRESH_QUOTA: &str = "refresh_quota";
    pub const SETTINGS: &str = "settings";
    pub const QUIT: &str = "quit";
}

/// 账号显示信息
#[cfg(any(test, not(target_os = "macos")))]
struct AccountDisplayInfo {
    account: String,
    quota_lines: Vec<String>,
}

#[derive(Debug, Clone)]
#[cfg(any(test, not(target_os = "macos")))]
enum TrayMenuEntry {
    Platform(PlatformId),
    Group {
        id: String,
        name: String,
        platforms: Vec<PlatformId>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg(any(test, not(target_os = "macos")))]
struct TrayMenuSnapshotPlatform {
    submenu_id: String,
    title: String,
    platform_id: String,
    account: String,
    quota_lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg(any(test, not(target_os = "macos")))]
enum TrayMenuSnapshotEntry {
    Platform(TrayMenuSnapshotPlatform),
    Group {
        submenu_id: String,
        name: String,
        platforms: Vec<TrayMenuSnapshotPlatform>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg(any(test, not(target_os = "macos")))]
struct TrayMenuSnapshot {
    lang: String,
    show_window: String,
    refresh_quota: String,
    settings: String,
    quit: String,
    more_platforms: String,
    no_platform_selected: String,
    visible_entries: Vec<TrayMenuSnapshotEntry>,
    overflow_entries: Vec<TrayMenuSnapshotEntry>,
}

/// 创建系统托盘（完整菜单，包含账号数据加载）
/// 创建骨架托盘（无账号文件 I/O，仅基础菜单项，用于快速启动）
pub fn create_tray_skeleton<R: Runtime>(
    app: &tauri::AppHandle<R>,
) -> Result<TrayIcon<R>, tauri::Error> {
    info!("[Tray] 创建骨架托盘...");

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    {
        *APPLIED_TRAY_MENU_SNAPSHOT
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = None;
    }

    #[cfg(not(target_os = "macos"))]
    let lang = "vi".to_string();

    #[cfg(not(target_os = "macos"))]
    let show_window = MenuItem::with_id(
        app,
        menu_ids::SHOW_WINDOW,
        get_text("show_window", &lang),
        true,
        None::<&str>,
    )?;
    #[cfg(not(target_os = "macos"))]
    let refresh_quota = MenuItem::with_id(
        app,
        menu_ids::REFRESH_QUOTA,
        get_text("refresh_quota", &lang),
        true,
        None::<&str>,
    )?;
    #[cfg(not(target_os = "macos"))]
    let settings = MenuItem::with_id(
        app,
        menu_ids::SETTINGS,
        get_text("settings", &lang),
        true,
        None::<&str>,
    )?;
    #[cfg(not(target_os = "macos"))]
    let quit = MenuItem::with_id(
        app,
        menu_ids::QUIT,
        get_text("quit", &lang),
        true,
        None::<&str>,
    )?;
    #[cfg(not(target_os = "macos"))]
    let loading = MenuItem::with_id(
        app,
        "tray_loading",
        get_text("loading", &lang),
        false,
        None::<&str>,
    )?;

    #[cfg(not(target_os = "macos"))]
    let menu = {
        let menu = Menu::new(app)?;
        menu.append(&show_window)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        menu.append(&loading)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        menu.append(&refresh_quota)?;
        menu.append(&settings)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        menu.append(&quit)?;
        menu
    };

    #[cfg(target_os = "macos")]
    let (tray_icon, tray_icon_as_template) = macos_tray_icon_for_style(
        app,
        crate::modules::config::get_user_config().tray_icon_style,
    )?;
    #[cfg(target_os = "macos")]
    let tray_icon_log = format!(
        "icon={}x{}, template={}",
        tray_icon.width(),
        tray_icon.height(),
        tray_icon_as_template
    );
    #[cfg(not(target_os = "macos"))]
    let tray_icon = app.default_window_icon().unwrap().clone();

    let builder = TrayIconBuilder::with_id(TRAY_ID)
        .icon(tray_icon)
        .show_menu_on_left_click(false)
        .tooltip("DNMINH AI Workspace")
        .on_menu_event(handle_menu_event)
        .on_tray_icon_event(handle_tray_event);

    #[cfg(target_os = "macos")]
    let builder = builder.icon_as_template(tray_icon_as_template);

    #[cfg(not(target_os = "macos"))]
    let builder = builder.menu(&menu);

    let tray = builder.build(app)?;

    #[cfg(target_os = "macos")]
    let _ = tray.set_show_menu_on_left_click(false);
    #[cfg(target_os = "macos")]
    let _ = tray.set_icon_as_template(tray_icon_as_template);
    #[cfg(target_os = "macos")]
    configure_macos_status_item_identity(&tray);

    #[cfg(target_os = "macos")]
    {
        let rect_log = match tray.rect() {
            Ok(Some(rect)) => format!("rect={:?}", rect),
            Ok(None) => "rect=none".to_string(),
            Err(err) => format!("rect_error={}", err),
        };
        logger::log_info(&format!(
            "[Tray] macOS 骨架托盘状态: {}, {}",
            tray_icon_log, rect_log
        ));
    }

    info!("[Tray] 骨架托盘创建完成，等待后台加载完整菜单");
    Ok(tray)
}

/// Collect tray labels and current-account quota text without touching native menus.
#[cfg(not(target_os = "macos"))]
fn collect_tray_menu_snapshot() -> TrayMenuSnapshot {
    let lang = "vi".to_string();
    let ordered_entries = resolve_tray_entries();
    let snapshot_entries: Vec<TrayMenuSnapshotEntry> = ordered_entries
        .iter()
        .map(|entry| snapshot_tray_entry(entry, &lang))
        .collect();
    let (visible_entries, overflow_entries) =
        split_tray_menu_visible_overflow(snapshot_entries, TRAY_PLATFORM_MAX_VISIBLE);

    TrayMenuSnapshot {
        show_window: get_text("show_window", &lang),
        refresh_quota: get_text("refresh_quota", &lang),
        settings: get_text("settings", &lang),
        quit: get_text("quit", &lang),
        more_platforms: get_text("more_platforms", &lang),
        no_platform_selected: get_text("no_platform_selected", &lang),
        lang,
        visible_entries,
        overflow_entries,
    }
}

#[cfg(not(target_os = "macos"))]
fn snapshot_tray_entry(entry: &TrayMenuEntry, lang: &str) -> TrayMenuSnapshotEntry {
    map_tray_entry_to_snapshot(entry, |platform| get_account_display_info(platform, lang))
}

#[cfg(any(test, not(target_os = "macos")))]
fn map_tray_entry_to_snapshot<F>(entry: &TrayMenuEntry, mut lookup: F) -> TrayMenuSnapshotEntry
where
    F: FnMut(PlatformId) -> AccountDisplayInfo,
{
    match entry {
        TrayMenuEntry::Platform(platform) => TrayMenuSnapshotEntry::Platform(snapshot_platform(
            *platform,
            format!("platform:{}:submenu", platform.as_str()),
            platform.title().to_string(),
            lookup(*platform),
        )),
        TrayMenuEntry::Group {
            id,
            name,
            platforms,
        } => {
            if let [platform] = platforms.as_slice() {
                return TrayMenuSnapshotEntry::Platform(snapshot_platform(
                    *platform,
                    format!("group:{}:submenu", id),
                    name.clone(),
                    lookup(*platform),
                ));
            }

            TrayMenuSnapshotEntry::Group {
                submenu_id: format!("group:{}:submenu", id),
                name: name.clone(),
                platforms: platforms
                    .iter()
                    .map(|platform| {
                        snapshot_platform(
                            *platform,
                            format!("platform:{}:submenu", platform.as_str()),
                            platform.title().to_string(),
                            lookup(*platform),
                        )
                    })
                    .collect(),
            }
        }
    }
}

#[cfg(any(test, not(target_os = "macos")))]
fn snapshot_platform(
    platform: PlatformId,
    submenu_id: String,
    title: String,
    info: AccountDisplayInfo,
) -> TrayMenuSnapshotPlatform {
    TrayMenuSnapshotPlatform {
        submenu_id,
        title,
        platform_id: platform.as_str().to_string(),
        account: info.account,
        quota_lines: info.quota_lines,
    }
}

/// 构建托盘菜单
#[cfg(not(target_os = "macos"))]
fn build_tray_menu_from_snapshot<R: Runtime>(
    app: &tauri::AppHandle<R>,
    snapshot: &TrayMenuSnapshot,
) -> Result<Menu<R>, tauri::Error> {
    let show_window = MenuItem::with_id(
        app,
        menu_ids::SHOW_WINDOW,
        &snapshot.show_window,
        true,
        None::<&str>,
    )?;
    let refresh_quota = MenuItem::with_id(
        app,
        menu_ids::REFRESH_QUOTA,
        &snapshot.refresh_quota,
        true,
        None::<&str>,
    )?;
    let settings = MenuItem::with_id(
        app,
        menu_ids::SETTINGS,
        &snapshot.settings,
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, menu_ids::QUIT, &snapshot.quit, true, None::<&str>)?;

    let mut visible_submenus: Vec<Submenu<R>> = Vec::new();
    for entry in &snapshot.visible_entries {
        visible_submenus.push(build_tray_entry_submenu_from_snapshot(app, entry)?);
    }

    let mut overflow_submenus: Vec<Submenu<R>> = Vec::new();
    for entry in &snapshot.overflow_entries {
        overflow_submenus.push(build_tray_entry_submenu_from_snapshot(app, entry)?);
    }

    let overflow_refs: Vec<&dyn IsMenuItem<R>> = overflow_submenus
        .iter()
        .map(|submenu| submenu as &dyn IsMenuItem<R>)
        .collect();
    let more_platforms_submenu = if overflow_refs.is_empty() {
        None
    } else {
        Some(Submenu::with_id_and_items(
            app,
            "tray_more_platforms",
            &snapshot.more_platforms,
            true,
            &overflow_refs,
        )?)
    };

    let no_platform_item = if visible_submenus.is_empty() && overflow_submenus.is_empty() {
        Some(MenuItem::with_id(
            app,
            "tray_no_platform_selected",
            &snapshot.no_platform_selected,
            true,
            None::<&str>,
        )?)
    } else {
        None
    };

    let menu = Menu::with_id(app, "tray_menu")?;
    menu.append(&show_window)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;

    if let Some(item) = &no_platform_item {
        menu.append(item)?;
    } else {
        for submenu in &visible_submenus {
            menu.append(submenu)?;
        }
        if let Some(submenu) = &more_platforms_submenu {
            menu.append(submenu)?;
        }
    }

    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&refresh_quota)?;
    menu.append(&settings)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&quit)?;
    Ok(menu)
}

#[cfg(not(target_os = "macos"))]
fn build_tray_entry_submenu_from_snapshot<R: Runtime>(
    app: &tauri::AppHandle<R>,
    entry: &TrayMenuSnapshotEntry,
) -> Result<Submenu<R>, tauri::Error> {
    match entry {
        TrayMenuSnapshotEntry::Platform(platform) => {
            build_platform_details_submenu_from_snapshot(app, platform)
        }
        TrayMenuSnapshotEntry::Group {
            submenu_id,
            name,
            platforms,
        } => {
            let mut submenus: Vec<Submenu<R>> = Vec::new();
            for platform in platforms {
                submenus.push(build_platform_details_submenu_from_snapshot(app, platform)?);
            }
            let refs: Vec<&dyn IsMenuItem<R>> = submenus
                .iter()
                .map(|submenu| submenu as &dyn IsMenuItem<R>)
                .collect();
            Submenu::with_id_and_items(app, submenu_id, name, true, &refs)
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn build_platform_details_submenu_from_snapshot<R: Runtime>(
    app: &tauri::AppHandle<R>,
    platform: &TrayMenuSnapshotPlatform,
) -> Result<Submenu<R>, tauri::Error> {
    let mut items: Vec<MenuItem<R>> = Vec::new();
    items.push(MenuItem::with_id(
        app,
        format!("platform:{}:account", platform.platform_id),
        &platform.account,
        true,
        None::<&str>,
    )?);
    for (idx, line) in platform.quota_lines.iter().enumerate() {
        items.push(MenuItem::with_id(
            app,
            format!("platform:{}:quota:{}", platform.platform_id, idx),
            line,
            true,
            None::<&str>,
        )?);
    }
    let refs: Vec<&dyn IsMenuItem<R>> = items
        .iter()
        .map(|item| item as &dyn IsMenuItem<R>)
        .collect();
    Submenu::with_id_and_items(app, &platform.submenu_id, &platform.title, true, &refs)
}

#[cfg(not(target_os = "macos"))]
fn resolve_tray_entries() -> Vec<TrayMenuEntry> {
    let layout = crate::modules::tray_layout::load_tray_layout();
    let visible = sanitize_platform_list(&layout.tray_platform_ids);
    // 被隐藏或被禁用的平台都不出现在托盘菜单中，也不触发其账号读取/修复
    let hidden_set: HashSet<PlatformId> = layout
        .hidden_platform_ids
        .iter()
        .chain(layout.disabled_platform_ids.iter())
        .filter_map(|p| PlatformId::from_str(p.trim()))
        .collect();
    let visible = visible
        .into_iter()
        .filter(|p| !hidden_set.contains(p) && !crate::modules::tray_layout::is_retired(p.nav_target()))
        .collect::<Vec<_>>();
    let visible_set: HashSet<PlatformId> = visible.iter().copied().collect();

    if visible_set.is_empty() {
        return Vec::new();
    }

    let mut groups_by_id: HashMap<String, crate::modules::tray_layout::TrayLayoutGroup> =
        HashMap::new();
    for group in layout.platform_groups {
        groups_by_id.insert(group.id.clone(), group);
    }

    let mut entries = Vec::new();
    let mut used_platforms: HashSet<PlatformId> = HashSet::new();

    for raw_entry in &layout.ordered_entry_ids {
        if let Some(platform) = parse_platform_entry_id(raw_entry) {
            if !visible_set.contains(&platform) || !used_platforms.insert(platform) {
                continue;
            }
            entries.push(TrayMenuEntry::Platform(platform));
            continue;
        }

        let Some(group_id) = parse_group_entry_id(raw_entry) else {
            continue;
        };
        let Some(group) = groups_by_id.get(&group_id) else {
            continue;
        };

        let mut group_platforms: Vec<PlatformId> = Vec::new();
        for raw_platform in &group.platform_ids {
            let Some(platform) = PlatformId::from_str(raw_platform.trim()) else {
                continue;
            };
            if !visible_set.contains(&platform) || !used_platforms.insert(platform) {
                continue;
            }
            group_platforms.push(platform);
        }

        if group_platforms.is_empty() {
            continue;
        }

        let group_name = if group.name.trim().is_empty() {
            group.id.clone()
        } else {
            group.name.clone()
        };

        entries.push(TrayMenuEntry::Group {
            id: group.id.clone(),
            name: group_name,
            platforms: group_platforms,
        });
    }

    for platform in normalize_platform_order(&layout.ordered_platform_ids) {
        if !visible_set.contains(&platform) || !used_platforms.insert(platform) {
            continue;
        }
        entries.push(TrayMenuEntry::Platform(platform));
    }

    entries
}

#[cfg(not(target_os = "macos"))]
fn sanitize_platform_list(ids: &[String]) -> Vec<PlatformId> {
    let mut result = Vec::new();
    let mut seen = HashSet::new();

    for raw in ids {
        let Some(platform) = PlatformId::from_str(raw.trim()) else {
            continue;
        };
        if seen.insert(platform) {
            result.push(platform);
        }
    }

    result
}

#[cfg(not(target_os = "macos"))]
fn normalize_platform_order(ids: &[String]) -> Vec<PlatformId> {
    let mut result = sanitize_platform_list(ids);
    let mut seen: HashSet<PlatformId> = result.iter().copied().collect();

    for platform in PlatformId::default_order() {
        if seen.insert(platform) {
            result.push(platform);
        }
    }

    result
}

#[cfg(not(target_os = "macos"))]
fn parse_platform_entry_id(raw: &str) -> Option<PlatformId> {
    let value = raw.strip_prefix("platform:")?;
    PlatformId::from_str(value.trim())
}

#[cfg(not(target_os = "macos"))]
fn parse_group_entry_id(raw: &str) -> Option<String> {
    let value = raw.strip_prefix("group:")?.trim();
    if value.is_empty() {
        return None;
    }
    Some(value.to_string())
}

#[cfg(not(target_os = "macos"))]
fn get_account_display_info(platform: PlatformId, lang: &str) -> AccountDisplayInfo {
    match platform {
        PlatformId::Antigravity => build_antigravity_display_info(lang),
        PlatformId::Codex => build_codex_display_info(lang),
        PlatformId::Claude => build_claude_display_info(lang, true),
        PlatformId::Grok => build_grok_display_info(lang),
        PlatformId::Codebuddy => build_codebuddy_display_info(lang),
        PlatformId::CodebuddyCn => build_codebuddy_cn_display_info(lang),
        PlatformId::Zcode => build_zcode_display_info(lang),
        PlatformId::Workbuddy => build_workbuddy_display_info(lang),
    }
}

#[cfg(not(target_os = "macos"))]
fn build_antigravity_summary_window_lines(
    lang: &str,
    quota: &crate::models::quota::QuotaData,
) -> Vec<String> {
    crate::modules::quota::resolve_antigravity_summary_windows(lang, quota)
        .into_iter()
        .map(|window| {
            let reset_ts = parse_model_reset_ts(&window.reset_time);
            let reset_text = reset_ts.map(|ts| format_reset_time_from_ts(lang, Some(ts)));
            format_quota_line(
                lang,
                &window.label,
                &format_percent_text(window.percentage),
                reset_text.as_deref(),
            )
        })
        .collect()
}

#[cfg(not(target_os = "macos"))]
fn build_antigravity_display_info(lang: &str) -> AccountDisplayInfo {
    match crate::modules::account::get_current_account() {
        Ok(Some(account)) => {
            let quota_lines = if let Some(quota) = &account.quota {
                let window_lines = build_antigravity_summary_window_lines(lang, quota);
                if !window_lines.is_empty() {
                    window_lines
                } else {
                    let grouped_lines = build_antigravity_group_quota_lines(lang, &quota.models);
                    if grouped_lines.is_empty() {
                        build_model_quota_lines(lang, &quota.models)
                    } else {
                        grouped_lines
                    }
                }
            } else {
                vec![get_text("loading", lang)]
            };
            AccountDisplayInfo {
                account: format!("📧 {}", account.email),
                quota_lines,
            }
        }
        _ => AccountDisplayInfo {
            account: format!("📧 {}", get_text("not_logged_in", lang)),
            quota_lines: vec!["—".to_string()],
        },
    }
}

#[cfg(not(target_os = "macos"))]
fn normalize_antigravity_model_for_match(value: &str) -> String {
    let normalized = value.trim().to_lowercase();
    if normalized.starts_with("gemini-4-carbon")
        || matches!(
            normalized.as_str(),
            "carbon:weekly" | "gemini-carbon-wtu-weekly"
        )
    {
        return "gemini-4-carbon".into();
    }
    if normalized.starts_with("gemini-4-argon") {
        return "gemini-4-argon".into();
    }
    if normalized.starts_with("gemini-3.8-flash") {
        return "gemini-3.8-flash".into();
    }
    if normalized.starts_with("gemini-4-hydrogen") {
        return "gemini-4-hydrogen".into();
    }
    if normalized.starts_with("claude-sonnet-5-5") {
        return "claude-sonnet-5-5".into();
    }
    if normalized.starts_with("claude-opus-5-5") {
        return "claude-opus-5-5".into();
    }
    if normalized.is_empty() {
        return normalized;
    }
    if normalized.starts_with("gemini-3.1-flash")
        || normalized.starts_with("gemini-2.5-flash")
        || normalized.starts_with("gemini-3-flash")
    {
        return "gemini-3-flash".to_string();
    }
    if normalized.starts_with("gemini-3.1-pro-high") || normalized.starts_with("gemini-3-pro-high")
    {
        return "gemini-3.1-pro-high".to_string();
    }
    if normalized.starts_with("gemini-3.1-pro-low") || normalized.starts_with("gemini-3-pro-low") {
        return "gemini-3.1-pro-low".to_string();
    }
    if normalized.starts_with("claude-sonnet-4-6") || normalized.starts_with("claude-sonnet-4-5") {
        return "claude-sonnet-4-6".to_string();
    }
    if normalized.starts_with("claude-opus-4-6-thinking")
        || normalized.starts_with("claude-opus-4-5-thinking")
    {
        return "claude-opus-4-6-thinking".to_string();
    }
    match normalized.as_str() {
        "gemini-3-pro-high" => "gemini-3.1-pro-high".to_string(),
        "gemini-3-pro-low" => "gemini-3.1-pro-low".to_string(),
        "claude-sonnet-4-5" => "claude-sonnet-4-6".to_string(),
        "claude-sonnet-4-5-thinking" => "claude-sonnet-4-6".to_string(),
        "claude-opus-4-5-thinking" => "claude-opus-4-6-thinking".to_string(),
        _ => normalized,
    }
}

#[cfg(not(target_os = "macos"))]
fn antigravity_model_matches(model_name: &str, target: &str) -> bool {
    let left = normalize_antigravity_model_for_match(model_name);
    let right = normalize_antigravity_model_for_match(target);
    if left.is_empty() || right.is_empty() {
        return false;
    }
    left == right || left.starts_with(&(right.clone() + "-")) || right.starts_with(&(left + "-"))
}

#[cfg(not(target_os = "macos"))]
fn parse_model_reset_ts(reset_time: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(reset_time)
        .ok()
        .map(|value| value.timestamp())
}

#[cfg(not(target_os = "macos"))]
fn build_antigravity_group_quota_lines(
    lang: &str,
    models: &[crate::models::quota::ModelQuota],
) -> Vec<String> {
    let settings = crate::modules::group_settings::load_group_settings();
    let ordered_groups = settings.get_ordered_groups(None);
    if ordered_groups.is_empty() {
        return Vec::new();
    }

    let mut lines = Vec::new();
    for group_id in ordered_groups {
        let group_models = settings.get_models_in_group(&group_id);
        if group_models.is_empty() {
            continue;
        }

        let mut total_percentage: i64 = 0;
        let mut count: i64 = 0;
        let mut earliest_reset_ts: Option<i64> = None;

        for model in models {
            let belongs = group_models
                .iter()
                .any(|group_model| antigravity_model_matches(&model.name, group_model));
            if !belongs {
                continue;
            }

            total_percentage += i64::from(model.percentage.clamp(0, 100));
            count += 1;
            if let Some(reset_ts) = parse_model_reset_ts(&model.reset_time) {
                earliest_reset_ts = Some(match earliest_reset_ts {
                    Some(current) => current.min(reset_ts),
                    None => reset_ts,
                });
            }
        }

        if count <= 0 {
            continue;
        }

        let avg_percentage = (total_percentage as f64 / count as f64).round() as i32;
        let reset_text = earliest_reset_ts.map(|ts| format_reset_time_from_ts(lang, Some(ts)));
        lines.push(format_quota_line(
            lang,
            &settings.get_group_name(&group_id),
            &format_percent_text(avg_percentage),
            reset_text.as_deref(),
        ));
        if lines.len() >= 3 {
            break;
        }
    }

    lines
}

#[cfg(not(target_os = "macos"))]
fn format_codex_window_label(window_minutes: Option<i64>, fallback: &str) -> String {
    const HOUR_MINUTES: i64 = 60;
    const DAY_MINUTES: i64 = 24 * HOUR_MINUTES;
    const WEEK_MINUTES: i64 = 7 * DAY_MINUTES;

    let Some(minutes) = window_minutes.filter(|value| *value > 0) else {
        return fallback.to_string();
    };

    if minutes >= WEEK_MINUTES - 1 {
        let weeks = (minutes + WEEK_MINUTES - 1) / WEEK_MINUTES;
        return if weeks <= 1 {
            "Weekly".to_string()
        } else {
            format!("{} Week", weeks)
        };
    }

    if minutes >= DAY_MINUTES - 1 {
        let days = (minutes + DAY_MINUTES - 1) / DAY_MINUTES;
        return format!("{}d", days);
    }

    if minutes >= HOUR_MINUTES {
        let hours = (minutes + HOUR_MINUTES - 1) / HOUR_MINUTES;
        return format!("{}h", hours);
    }

    format!("{}m", minutes)
}

#[cfg(not(target_os = "macos"))]
fn build_codex_display_info(lang: &str) -> AccountDisplayInfo {
    if let Some(account) = crate::modules::codex_account::get_current_account() {
        let mut quota_lines = if let Some(quota) = &account.quota {
            let has_presence =
                quota.hourly_window_present.is_some() || quota.weekly_window_present.is_some();
            let mut lines = Vec::new();

            if !has_presence || quota.hourly_window_present.unwrap_or(false) {
                lines.push(format_quota_line(
                    lang,
                    &format_codex_window_label(quota.hourly_window_minutes, "5h"),
                    &format_percent_text(quota.hourly_percentage),
                    Some(&format_reset_time_from_ts(lang, quota.hourly_reset_time)),
                ));
            }

            if !has_presence || quota.weekly_window_present.unwrap_or(false) {
                lines.push(format_quota_line(
                    lang,
                    &format_codex_window_label(quota.weekly_window_minutes, "Weekly"),
                    &format_percent_text(quota.weekly_percentage),
                    Some(&format_reset_time_from_ts(lang, quota.weekly_reset_time)),
                ));
            }

            if lines.is_empty() {
                lines.push(format_quota_line(
                    lang,
                    &format_codex_window_label(quota.hourly_window_minutes, "5h"),
                    &format_percent_text(quota.hourly_percentage),
                    Some(&format_reset_time_from_ts(lang, quota.hourly_reset_time)),
                ));
            }

            lines
        } else {
            vec![get_text("loading", lang)]
        };

        if quota_lines.is_empty() {
            quota_lines.push("—".to_string());
        }

        AccountDisplayInfo {
            account: format!(
                "📧 {}",
                account.display_name(&crate::modules::i18n::translate(
                    lang,
                    "common.apiKeyAccount",
                    &[]
                )),
            ),
            quota_lines,
        }
    } else {
        AccountDisplayInfo {
            account: format!("📧 {}", get_text("not_logged_in", lang)),
            quota_lines: vec!["—".to_string()],
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn is_claude_desktop_account(account: &crate::models::claude::ClaudeAccount) -> bool {
    matches!(
        account.auth_mode,
        crate::models::claude::ClaudeAuthMode::DesktopOAuth
            | crate::models::claude::ClaudeAuthMode::DesktopGateway
    )
}

#[cfg(not(target_os = "macos"))]
fn build_claude_display_info(lang: &str, desktop: bool) -> AccountDisplayInfo {
    let accounts = crate::modules::claude_account::list_accounts()
        .into_iter()
        .filter(|account| is_claude_desktop_account(account) == desktop)
        .collect::<Vec<_>>();
    let current_platform = if desktop {
        "claude_desktop_account"
    } else {
        "claude_code_account"
    };
    let Some(account) = crate::modules::claude_account::resolve_current_account_for_platform(
        current_platform,
        &accounts,
    ) else {
        return AccountDisplayInfo {
            account: format!("📧 {}", get_text("not_logged_in", lang)),
            quota_lines: vec!["—".to_string()],
        };
    };

    let mut quota_lines = Vec::new();
    if let Some(plan) = first_non_empty(&[
        account.plan_type.as_deref(),
        account.organization_name.as_deref(),
    ]) {
        quota_lines.push(format!("{}: {}", get_text("plan", lang), plan));
    }

    if let Some(quota) = &account.quota {
        // Default: used%. Remaining% is opt-in via user config (see claude_quota_display_remaining).
        let show_remaining =
            crate::modules::config::get_user_config().claude_quota_display_remaining;
        let five_hour = quota.five_hour_percentage.clamp(0, 100);
        let seven_day = quota.seven_day_percentage.clamp(0, 100);
        let five_display = if show_remaining {
            (100 - five_hour).clamp(0, 100)
        } else {
            five_hour
        };
        let seven_display = if show_remaining {
            (100 - seven_day).clamp(0, 100)
        } else {
            seven_day
        };
        quota_lines.push(format_quota_line(
            lang,
            &get_text("claude_current_session", lang),
            &format_percent_text(five_display),
            Some(&format_reset_time_from_ts(lang, quota.five_hour_reset_time)),
        ));
        quota_lines.push(format_quota_line(
            lang,
            &get_text("claude_current_week_all_models", lang),
            &format_percent_text(seven_display),
            Some(&format_reset_time_from_ts(lang, quota.seven_day_reset_time)),
        ));
    } else if let Some(error) = &account.quota_error {
        quota_lines.push(error.message.clone());
    }

    if quota_lines.is_empty() {
        quota_lines.push(get_text("loading", lang));
    }

    AccountDisplayInfo {
        account: format!("📧 {}", account.email),
        quota_lines,
    }
}

#[cfg(not(target_os = "macos"))]
fn build_grok_display_info(lang: &str) -> AccountDisplayInfo {
    let accounts = crate::modules::grok_account::list_accounts_checked().unwrap_or_default();
    let current_id = crate::modules::grok_account::current_account_id()
        .ok()
        .flatten();
    let account = current_id
        .as_deref()
        .and_then(|id| accounts.iter().find(|account| account.id == id))
        .or_else(|| accounts.iter().max_by_key(|account| account.last_used));
    let Some(account) = account else {
        return AccountDisplayInfo {
            account: format!("📧 {}", get_text("not_logged_in", lang)),
            quota_lines: vec!["—".to_string()],
        };
    };

    let mut quota_lines = Vec::new();
    if let Some(plan) = account
        .plan_type
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        quota_lines.push(format!("{}: {}", get_text("plan", lang), plan));
    }
    if let Some(quota) = account.quota.as_ref() {
        if let Some(used) = quota.weekly_limit_percent {
            quota_lines.push(format!(
                "{}: {:.0}% {}",
                crate::modules::i18n::translate(lang, "grok.quota.weekly", &[]),
                (100.0 - used.clamp(0.0, 100.0)),
                get_text("left", lang)
            ));
        }
        for product in quota.products.iter().take(3) {
            if let Some(used) = product.usage_percent {
                quota_lines.push(format!(
                    "{}: {:.0}% {}",
                    product.product,
                    (100.0 - used.clamp(0.0, 100.0)),
                    get_text("left", lang)
                ));
            }
        }
    }
    if quota_lines.is_empty() {
        quota_lines.push(get_text("loading", lang));
    }
    AccountDisplayInfo {
        account: format!("📧 {}", account.email),
        quota_lines,
    }
}

#[cfg(not(target_os = "macos"))]
fn build_codebuddy_display_info(lang: &str) -> AccountDisplayInfo {
    let accounts = crate::modules::codebuddy_account::list_accounts();
    build_codebuddy_family_display_info(lang, resolve_codebuddy_current_account(&accounts))
}

#[cfg(not(target_os = "macos"))]
fn build_codebuddy_cn_display_info(lang: &str) -> AccountDisplayInfo {
    let accounts = crate::modules::codebuddy_cn_account::list_accounts();
    build_codebuddy_family_display_info(lang, resolve_codebuddy_cn_current_account(&accounts))
}

#[cfg(not(target_os = "macos"))]
fn build_workbuddy_display_info(lang: &str) -> AccountDisplayInfo {
    let accounts = crate::modules::workbuddy_account::list_accounts();
    build_workbuddy_family_display_info(lang, resolve_workbuddy_current_account(&accounts))
}

#[cfg(not(target_os = "macos"))]
fn build_codebuddy_family_display_info(
    lang: &str,
    account: Option<crate::models::codebuddy::CodebuddyAccount>,
) -> AccountDisplayInfo {
    let Some(account) = account else {
        return AccountDisplayInfo {
            account: format!("📧 {}", get_text("not_logged_in", lang)),
            quota_lines: vec!["—".to_string()],
        };
    };

    let display_email = first_non_empty(&[
        Some(account.email.as_str()),
        account.nickname.as_deref(),
        account.uid.as_deref(),
        Some(account.id.as_str()),
    ])
    .unwrap_or("—");

    AccountDisplayInfo {
        account: format!("📧 {}", display_email),
        quota_lines: vec![build_codebuddy_usage_status_line(lang, &account)],
    }
}

#[cfg(not(target_os = "macos"))]
fn build_workbuddy_family_display_info(
    lang: &str,
    account: Option<crate::models::workbuddy::WorkbuddyAccount>,
) -> AccountDisplayInfo {
    let Some(account) = account else {
        return AccountDisplayInfo {
            account: format!("📧 {}", get_text("not_logged_in", lang)),
            quota_lines: vec!["—".to_string()],
        };
    };

    let display_email = first_non_empty(&[
        Some(account.email.as_str()),
        account.nickname.as_deref(),
        account.uid.as_deref(),
        Some(account.id.as_str()),
    ])
    .unwrap_or("—");

    AccountDisplayInfo {
        account: format!("📧 {}", display_email),
        quota_lines: vec![build_workbuddy_usage_status_line(lang, &account)],
    }
}

#[cfg(not(target_os = "macos"))]
fn build_codebuddy_usage_status_line(
    lang: &str,
    account: &crate::models::codebuddy::CodebuddyAccount,
) -> String {
    build_usage_status_line(
        lang,
        account.dosage_notify_code.as_deref(),
        account.dosage_notify_zh.as_deref(),
        account.dosage_notify_en.as_deref(),
    )
}

#[cfg(not(target_os = "macos"))]
fn build_workbuddy_usage_status_line(
    lang: &str,
    account: &crate::models::workbuddy::WorkbuddyAccount,
) -> String {
    build_usage_status_line(
        lang,
        account.dosage_notify_code.as_deref(),
        account.dosage_notify_zh.as_deref(),
        account.dosage_notify_en.as_deref(),
    )
}

#[cfg(not(target_os = "macos"))]
fn build_usage_status_line(
    lang: &str,
    dosage_notify_code: Option<&str>,
    dosage_notify_zh: Option<&str>,
    dosage_notify_en: Option<&str>,
) -> String {
    let label = get_text("usage_status", lang);
    let code = dosage_notify_code.unwrap_or("").trim();

    if code.is_empty() {
        return format!("{}: --", label);
    }

    if code == "0" || code.eq_ignore_ascii_case("USAGE_NORMAL") {
        return format!("{}: {}", label, get_text("status_normal_short", lang));
    }

    let raw = if is_chinese_lang(lang) {
        dosage_notify_zh.or(dosage_notify_en).unwrap_or(code)
    } else {
        dosage_notify_en.or(dosage_notify_zh).unwrap_or(code)
    };

    format!("{}: {}", label, strip_codebuddy_status_prefix(raw))
}

#[cfg(not(target_os = "macos"))]
fn is_chinese_lang(lang: &str) -> bool {
    lang.to_ascii_lowercase().starts_with("zh")
}

#[cfg(not(target_os = "macos"))]
fn strip_codebuddy_status_prefix(raw: &str) -> String {
    let trimmed = raw.trim();
    for prefix in [
        "用量状态：",
        "用量状态:",
        "用量狀態：",
        "用量狀態:",
        "状态：",
        "状态:",
        "狀態：",
        "狀態:",
        "Usage Status:",
        "Usage:",
        "Status:",
    ] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            return rest.trim().to_string();
        }
    }
    trimmed.to_string()
}

#[cfg(not(target_os = "macos"))]
fn resolve_codebuddy_current_account(
    accounts: &[crate::models::codebuddy::CodebuddyAccount],
) -> Option<crate::models::codebuddy::CodebuddyAccount> {
    crate::modules::codebuddy_account::resolve_current_account_id(accounts).and_then(|account_id| {
        accounts
            .iter()
            .find(|account| account.id == account_id)
            .cloned()
    })
}

#[cfg(not(target_os = "macos"))]
fn resolve_codebuddy_cn_current_account(
    accounts: &[crate::models::codebuddy::CodebuddyAccount],
) -> Option<crate::models::codebuddy::CodebuddyAccount> {
    crate::modules::codebuddy_cn_account::resolve_current_account_id(accounts).and_then(
        |account_id| {
            accounts
                .iter()
                .find(|account| account.id == account_id)
                .cloned()
        },
    )
}

#[cfg(not(target_os = "macos"))]
fn resolve_workbuddy_current_account(
    accounts: &[crate::models::workbuddy::WorkbuddyAccount],
) -> Option<crate::models::workbuddy::WorkbuddyAccount> {
    crate::modules::workbuddy_account::resolve_current_account_id(accounts).and_then(|account_id| {
        accounts
            .iter()
            .find(|account| account.id == account_id)
            .cloned()
    })
}

#[cfg(not(target_os = "macos"))]
fn json_as_f64(value: &serde_json::Value) -> Option<f64> {
    if let Some(v) = value.as_f64() {
        if v.is_finite() {
            return Some(v);
        }
    }
    if let Some(s) = value.as_str() {
        if let Ok(v) = s.trim().parse::<f64>() {
            if v.is_finite() {
                return Some(v);
            }
        }
    }
    None
}

#[cfg(not(target_os = "macos"))]
fn build_zcode_display_info(lang: &str) -> AccountDisplayInfo {
    let accounts = crate::modules::zcode_account::list_accounts_checked().unwrap_or_default();
    let current_id = crate::modules::zcode_account::current_account_id()
        .ok()
        .flatten();
    let account = current_id
        .as_deref()
        .and_then(|id| accounts.iter().find(|item| item.id == id))
        .cloned()
        .or_else(|| {
            accounts
                .iter()
                .max_by_key(|item| item.last_used.max(item.created_at))
                .cloned()
        });

    let Some(account) = account else {
        return AccountDisplayInfo {
            account: format!("📧 {}", get_text("not_logged_in", lang)),
            quota_lines: vec!["—".to_string()],
        };
    };

    let display = if account.email.trim().is_empty()
        || account.email.eq_ignore_ascii_case("unknown@zcode.local")
    {
        first_non_empty(&[
            account.display_name.as_deref(),
            account.user_id.as_deref(),
            Some(account.id.as_str()),
        ])
        .unwrap_or("—")
    } else {
        account.email.as_str()
    };
    let mut quota_lines = Vec::new();
    if let Some(plan) = account
        .plan_type
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        quota_lines.push(format!("{}: {}", get_text("plan", lang), plan));
    }
    if let Some(balances) = account
        .quota_raw
        .as_ref()
        .and_then(serde_json::Value::as_array)
    {
        for balance in balances {
            let name = balance
                .get("show_name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("ZCode");
            let used = balance
                .get("used_units")
                .and_then(json_as_f64)
                .unwrap_or(0.0);
            let total = balance
                .get("total_units")
                .and_then(json_as_f64)
                .unwrap_or(0.0);
            quota_lines.push(format!(
                "{}: {} / {}",
                name,
                format_quota_number(used),
                format_quota_number(total)
            ));
        }
    }
    if quota_lines.is_empty() {
        quota_lines.push("—".to_string());
    }

    AccountDisplayInfo {
        account: format!("📧 {}", display),
        quota_lines,
    }
}

#[cfg(not(target_os = "macos"))]
fn first_non_empty<'a>(values: &[Option<&'a str>]) -> Option<&'a str> {
    values
        .iter()
        .flatten()
        .map(|value| value.trim())
        .find(|value| !value.is_empty())
}

#[cfg(not(target_os = "macos"))]
fn format_percent_text(percentage: i32) -> String {
    format!("{}%", percentage.clamp(0, 100))
}

#[cfg(not(target_os = "macos"))]
fn format_quota_line(
    lang: &str,
    label: &str,
    value_text: &str,
    reset_text: Option<&str>,
) -> String {
    let normalized_reset = reset_text
        .map(|text| text.trim())
        .filter(|text| !text.is_empty() && *text != "—");

    if let Some(reset) = normalized_reset {
        format!(
            "{}: {} · {} {}",
            label,
            value_text,
            get_text("reset", lang),
            reset
        )
    } else {
        format!("{}: {}", label, value_text)
    }
}

#[cfg(not(target_os = "macos"))]
fn format_quota_number(value: f64) -> String {
    let normalized = if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    };
    if (normalized.fract()).abs() < f64::EPSILON {
        format!("{:.0}", normalized)
    } else {
        format!("{:.2}", normalized)
    }
}

#[cfg(not(target_os = "macos"))]
fn build_model_quota_lines(lang: &str, models: &[crate::models::quota::ModelQuota]) -> Vec<String> {
    let mut lines = Vec::new();
    for model in models.iter().take(4) {
        let reset_text = format_reset_time(lang, &model.reset_time);
        lines.push(format_quota_line(
            lang,
            &model.name,
            &format_percent_text(model.percentage),
            Some(&reset_text),
        ));
    }
    if lines.is_empty() {
        lines.push("—".to_string());
    }
    lines
}

#[cfg(not(target_os = "macos"))]
fn format_reset_time_from_ts(lang: &str, reset_ts: Option<i64>) -> String {
    let Some(reset_ts) = reset_ts else {
        return "—".to_string();
    };
    let now = chrono::Utc::now().timestamp();
    let remaining_secs = reset_ts - now;
    if remaining_secs <= 0 {
        return get_text("reset_done", lang);
    }
    format_remaining_duration(remaining_secs)
}

#[cfg(not(target_os = "macos"))]
fn format_remaining_duration(remaining_secs: i64) -> String {
    let mut secs = remaining_secs.max(0);
    let days = secs / 86_400;
    secs %= 86_400;
    let hours = secs / 3_600;
    secs %= 3_600;
    let minutes = (secs / 60).max(1);

    if days > 0 {
        format!("{}d {}h {}m", days, hours, minutes)
    } else if hours > 0 {
        format!("{}h {}m", hours, minutes)
    } else {
        format!("{}m", minutes)
    }
}

/// 格式化重置时间
#[cfg(not(target_os = "macos"))]
fn format_reset_time(lang: &str, reset_time: &str) -> String {
    if let Ok(reset) = chrono::DateTime::parse_from_rfc3339(reset_time) {
        let now = chrono::Utc::now();
        let duration = reset.signed_duration_since(now);

        if duration.num_seconds() <= 0 {
            return get_text("reset_done", lang);
        }

        let hours = duration.num_hours();
        let minutes = duration.num_minutes() % 60;

        if hours > 0 {
            format!("{}h {}m", hours, minutes)
        } else {
            format!("{}m", minutes)
        }
    } else {
        reset_time.to_string()
    }
}

/// 处理菜单事件
fn handle_menu_event<R: Runtime>(app: &tauri::AppHandle<R>, event: tauri::menu::MenuEvent) {
    let id = event.id().as_ref();
    logger::log_info(&format!("[Tray] 菜单点击: {}", id));

    match id {
        menu_ids::SHOW_WINDOW => {
            if let Err(err) = crate::modules::main_window::show_main_window(app) {
                logger::log_warn(&format!("[Tray] 显示主窗口失败: {}", err));
            }
        }
        menu_ids::REFRESH_QUOTA => {
            let _ = app.emit("tray:refresh_quota", ());
        }
        menu_ids::SETTINGS => {
            if let Err(err) =
                crate::modules::main_window::show_main_window_and_navigate(app, "settings")
            {
                logger::log_warn(&format!("[Tray] 打开设置页失败: {}", err));
            }
        }
        menu_ids::QUIT => {
            info!("[Tray] 用户选择退出应用");
            crate::modules::main_window::request_app_exit();
            app.exit(0);
        }
        _ => {
            if let Some(platform) = parse_platform_from_menu_id(id) {
                if let Err(err) =
                    crate::modules::main_window::show_main_window_and_navigate(
                        app,
                        platform.nav_target(),
                    )
                {
                    logger::log_warn(&format!(
                        "[Tray] 打开平台页面失败: platform={}, err={}",
                        platform.as_str(),
                        err
                    ));
                }
            } else if id.starts_with("ag_") {
                if let Err(err) =
                    crate::modules::main_window::show_main_window_and_navigate(
                        app, "overview",
                    )
                {
                    logger::log_warn(&format!("[Tray] 打开 Antigravity IDE 总览失败: {}", err));
                }
            } else if id.starts_with("codex_") {
                if let Err(err) =
                    crate::modules::main_window::show_main_window_and_navigate(
                        app, "codex",
                    )
                {
                    logger::log_warn(&format!("[Tray] 打开 Codex 页面失败: {}", err));
                }
            }
        }
    }
}

fn parse_platform_from_menu_id(id: &str) -> Option<PlatformId> {
    let mut parts = id.split(':');
    if parts.next()? != "platform" {
        return None;
    }
    PlatformId::from_str(parts.next()?)
}

/// 请求更新托盘菜单（合并同一时间窗内的重复请求）
///
/// Rebuilding the menu re-reads every platform's account library from disk, so
/// the ~120 call sites that fire on any account mutation must not each pay for
/// one: a single quota refresh sweep touches a dozen platforms and used to queue
/// a dozen full rebuilds. Requests are collapsed into one trailing rebuild, then
/// native menu construction is applied in a single UI-thread pass.
include!("tray_menu_rebuild.rs");

include!("tray_i18n.rs");

#[cfg(test)]
#[path = "tray_menu_rebuild_tests.rs"]
mod tray_menu_rebuild_tests;
