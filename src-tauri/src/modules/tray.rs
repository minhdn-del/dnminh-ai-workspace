use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{
    tray::{TrayIcon, TrayIconBuilder},
    Emitter, Runtime,
};
use tracing::info;

use crate::modules::logger;

#[path = "tray_click.rs"]
mod tray_click;
use tray_click::handle_tray_event;

pub const TRAY_ID: &str = "main-tray";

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
static TRAY_MENU_APPLY_GENERATION: AtomicUsize = AtomicUsize::new(0);

/// Platforms shown directly; the rest go into the "more platforms" submenu
const TRAY_PLATFORM_MAX_VISIBLE: usize = 6;

fn next_tray_menu_apply_generation(slot: &AtomicUsize) -> usize {
    slot.fetch_add(1, Ordering::AcqRel).wrapping_add(1)
}

fn is_stale_tray_menu_apply(slot: &AtomicUsize, generation: usize) -> bool {
    slot.load(Ordering::Acquire) != generation
}

fn split_tray_menu_visible_overflow<T>(
    mut entries: Vec<T>,
    max_visible: usize,
) -> (Vec<T>, Vec<T>) {
    let split_index = entries.len().min(max_visible);
    let overflow = entries.split_off(split_index);
    (entries, overflow)
}

pub(crate) fn set_tray_visibility<R: Runtime>(
    app: &tauri::AppHandle<R>,
    visible: bool,
) -> Result<(), String> {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        tray.set_visible(visible).map_err(|err| err.to_string())?;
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
}

impl PlatformId {
    pub(crate) fn default_order() -> [Self; 3] {
        [
            Self::Claude,
            Self::Codex,
            Self::Antigravity,
        ]
    }

    pub(crate) fn from_str(value: &str) -> Option<Self> {
        match value {
            crate::modules::tray_layout::PLATFORM_ANTIGRAVITY => Some(Self::Antigravity),
            crate::modules::tray_layout::PLATFORM_CODEX => Some(Self::Codex),
            crate::modules::tray_layout::PLATFORM_CLAUDE_MANAGER => Some(Self::Claude),
            _ => None,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Antigravity => crate::modules::tray_layout::PLATFORM_ANTIGRAVITY,
            Self::Codex => crate::modules::tray_layout::PLATFORM_CODEX,
            Self::Claude => crate::modules::tray_layout::PLATFORM_CLAUDE_MANAGER,
        }
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Antigravity => "Antigravity IDE",
            Self::Codex => "Codex",
            Self::Claude => "Claude",
        }
    }

    pub(crate) fn nav_target(self) -> &'static str {
        match self {
            Self::Antigravity => "overview",
            Self::Codex => "codex",
            Self::Claude => "claude",
        }
    }
}

pub mod menu_ids {
    pub const SHOW_WINDOW: &str = "show_window";
    pub const REFRESH_QUOTA: &str = "refresh_quota";
    pub const SETTINGS: &str = "settings";
    pub const QUIT: &str = "quit";
}

struct AccountDisplayInfo {
    account: String,
    quota_lines: Vec<String>,
}

#[derive(Debug, Clone)]
enum TrayMenuEntry {
    Platform(PlatformId),
    Group {
        id: String,
        name: String,
        platforms: Vec<PlatformId>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TrayMenuSnapshotPlatform {
    submenu_id: String,
    title: String,
    platform_id: String,
    account: String,
    quota_lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TrayMenuSnapshotEntry {
    Platform(TrayMenuSnapshotPlatform),
    Group {
        submenu_id: String,
        name: String,
        platforms: Vec<TrayMenuSnapshotPlatform>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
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

/// Create the full tray with account data.
/// Create a skeleton tray without account file I/O, for a fast start
pub fn create_tray_skeleton<R: Runtime>(
    app: &tauri::AppHandle<R>,
) -> Result<TrayIcon<R>, tauri::Error> {
    info!("[Tray] Đang tạo khay tối giản...");

    *APPLIED_TRAY_MENU_SNAPSHOT
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = None;

    let lang = "vi".to_string();

    let show_window = MenuItem::with_id(
        app,
        menu_ids::SHOW_WINDOW,
        get_text("show_window", &lang),
        true,
        None::<&str>,
    )?;
    let refresh_quota = MenuItem::with_id(
        app,
        menu_ids::REFRESH_QUOTA,
        get_text("refresh_quota", &lang),
        true,
        None::<&str>,
    )?;
    let settings = MenuItem::with_id(
        app,
        menu_ids::SETTINGS,
        get_text("settings", &lang),
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(
        app,
        menu_ids::QUIT,
        get_text("quit", &lang),
        true,
        None::<&str>,
    )?;
    let loading = MenuItem::with_id(
        app,
        "tray_loading",
        get_text("loading", &lang),
        false,
        None::<&str>,
    )?;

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

    let tray_icon = app.default_window_icon().unwrap().clone();

    let builder = TrayIconBuilder::with_id(TRAY_ID)
        .icon(tray_icon)
        .show_menu_on_left_click(false)
        .tooltip("DNMINH AI Workspace")
        .on_menu_event(handle_menu_event)
        .on_tray_icon_event(handle_tray_event);

    let builder = builder.menu(&menu);

    let tray = builder.build(app)?;


    info!("[Tray] Đã tạo khay tối giản, chờ nạp đủ mục ở nền");
    Ok(tray)
}

/// Collect tray labels and current-account quota text without touching native menus.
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

fn snapshot_tray_entry(entry: &TrayMenuEntry, lang: &str) -> TrayMenuSnapshotEntry {
    map_tray_entry_to_snapshot(entry, |platform| get_account_display_info(platform, lang))
}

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

fn resolve_tray_entries() -> Vec<TrayMenuEntry> {
    let layout = crate::modules::tray_layout::load_tray_layout();
    let visible = sanitize_platform_list(&layout.tray_platform_ids);
    // Hidden and disabled platforms are not in the menu, and their accounts are not read or repaired
    let hidden_set: HashSet<PlatformId> = layout
        .hidden_platform_ids
        .iter()
        .chain(layout.disabled_platform_ids.iter())
        .filter_map(|p| PlatformId::from_str(p.trim()))
        .collect();
    let visible = visible
        .into_iter()
        .filter(|p| !hidden_set.contains(p))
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

fn parse_platform_entry_id(raw: &str) -> Option<PlatformId> {
    let value = raw.strip_prefix("platform:")?;
    PlatformId::from_str(value.trim())
}

fn parse_group_entry_id(raw: &str) -> Option<String> {
    let value = raw.strip_prefix("group:")?.trim();
    if value.is_empty() {
        return None;
    }
    Some(value.to_string())
}

fn get_account_display_info(platform: PlatformId, lang: &str) -> AccountDisplayInfo {
    match platform {
        PlatformId::Antigravity => build_antigravity_display_info(lang),
        PlatformId::Codex => build_codex_display_info(lang),
        PlatformId::Claude => build_claude_display_info(lang, true),
    }
}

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

fn antigravity_model_matches(model_name: &str, target: &str) -> bool {
    let left = normalize_antigravity_model_for_match(model_name);
    let right = normalize_antigravity_model_for_match(target);
    if left.is_empty() || right.is_empty() {
        return false;
    }
    left == right || left.starts_with(&(right.clone() + "-")) || right.starts_with(&(left + "-"))
}

fn parse_model_reset_ts(reset_time: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(reset_time)
        .ok()
        .map(|value| value.timestamp())
}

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

fn is_claude_desktop_account(account: &crate::models::claude::ClaudeAccount) -> bool {
    matches!(
        account.auth_mode,
        crate::models::claude::ClaudeAuthMode::DesktopOAuth
            | crate::models::claude::ClaudeAuthMode::DesktopGateway
    )
}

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

fn first_non_empty<'a>(values: &[Option<&'a str>]) -> Option<&'a str> {
    values
        .iter()
        .flatten()
        .map(|value| value.trim())
        .find(|value| !value.is_empty())
}

fn format_percent_text(percentage: i32) -> String {
    format!("{}%", percentage.clamp(0, 100))
}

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

fn handle_menu_event<R: Runtime>(app: &tauri::AppHandle<R>, event: tauri::menu::MenuEvent) {
    let id = event.id().as_ref();
    logger::log_info(&format!("[Tray] Bấm mục khay: {}", id));

    match id {
        menu_ids::SHOW_WINDOW => {
            if let Err(err) = crate::modules::main_window::show_main_window(app) {
                logger::log_warn(&format!("[Tray] Không hiện được cửa sổ chính: {}", err));
            }
        }
        menu_ids::REFRESH_QUOTA => {
            let _ = app.emit("tray:refresh_quota", ());
        }
        menu_ids::SETTINGS => {
            if let Err(err) =
                crate::modules::main_window::show_main_window_and_navigate(app, "settings")
            {
                logger::log_warn(&format!("[Tray] Không mở được trang cài đặt: {}", err));
            }
        }
        menu_ids::QUIT => {
            info!("[Tray] Người dùng chọn thoát ứng dụng");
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
                        "[Tray] Không mở được trang nền tảng: platform={}, err={}",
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
                    logger::log_warn(&format!("[Tray] Không mở được tổng quan Antigravity IDE: {}", err));
                }
            } else if id.starts_with("codex_") {
                if let Err(err) =
                    crate::modules::main_window::show_main_window_and_navigate(
                        app, "codex",
                    )
                {
                    logger::log_warn(&format!("[Tray] Không mở được trang Codex: {}", err));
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

/// Ask for a tray update; requests within one time window are merged.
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
