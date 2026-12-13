//! Windows renderer ownership. All WRY/COM objects stay on the GUI thread.
use super::{EmbeddedAction, EmbeddedActivation, EmbeddedSession, EmbeddedStatus};
use crate::modules::ai_browser_embedded_policy::{
    self as policy, EmbeddedBounds, NavigationDecision,
};
use crate::modules::ai_browser_embedded_scheduling::{activate_with_warm_fast_path, PendingCloses};
use crate::modules::ai_browser_embedded_security_windows::configure_webview_security;
use crate::modules::ai_browser_native_dispatch_windows as native_dispatch;
use crate::modules::ai_browser_profiles::{validate_id, validate_url, ProfileStore};
use serde::Serialize;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Window, WindowBuilder};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::oneshot;
use webview2_com::{
    AcceleratorKeyPressedEventHandler,
    Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler, ProcessFailedEventHandler,
    SourceChangedEventHandler, WindowCloseRequestedEventHandler,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows_core::Interface;
use wry::{MemoryUsageLevel, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

#[path = "ai_browser_downloads_windows.rs"]
mod downloads;

fn memory_hint(view: &WebView, visible: bool) {
    // A cache/memory target only, NOT TrySuspend. Streaming, uploads, audio and
    // JS timers continue. Older runtimes simply keep their existing behavior.
    let _ = view.set_memory_usage_level(if visible { MemoryUsageLevel::Normal } else { MemoryUsageLevel::Low });
}

const ADAPTER: &str = include_str!("../../resources/lightsession-safe.js");
static OPERATIONS: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(|| tokio::sync::Mutex::new(()));
static PENDING_CLOSES: LazyLock<Arc<PendingCloses>> =
    LazyLock::new(|| Arc::new(PendingCloses::default()));
static LATEST_REQUEST: AtomicU64 = AtomicU64::new(0);
static LATEST_BOUNDS_REQUEST: AtomicU64 = AtomicU64::new(0);
static NEXT_INSTANCE: AtomicU64 = AtomicU64::new(1);
static OPEN_COUNT: AtomicUsize = AtomicUsize::new(0);

struct Session {
    // Declaration/drop order is intentional: renderer before its WebContext.
    webview: WebView,
    _context: wry::WebContext,
    info: EmbeddedSession,
    instance: u64,
    last_event: u64,
    last_origin_event: u64,
}
struct Popup {
    webview: WebView,
    window: Window,
    profile_id: String,
}
struct PendingPopup {
    profile_id: String,
    instance: u64,
    from_chatgpt: bool,
    args: ICoreWebView2NewWindowRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
}
impl Drop for PendingPopup {
    fn drop(&mut self) {
        // Also complete a deferral after cancellation, scheduling failure or an
        // unwound native build, so its source renderer never waits forever.
        unsafe { let _ = self.deferral.Complete(); }
    }
}
struct ExternalLink {
    url: String,
    profile_id: String,
    created: Instant,
}
#[derive(Default)]
struct Host {
    sessions: HashMap<String, Session>,
    creating: HashMap<String, u64>,
    popups: HashMap<String, Popup>,
    pending_popups: HashMap<String, PendingPopup>,
    building_popups: HashMap<String, String>,
    external: HashMap<String, ExternalLink>,
    active: Option<String>,
    visible: bool,
}
thread_local! { static HOST: RefCell<Host> = RefCell::new(Host::default()); }

struct CreationGuard {
    profile: String,
    request: u64,
}
impl Drop for CreationGuard {
    fn drop(&mut self) {
        HOST.with(|host| {
            let mut host = host.borrow_mut();
            if host.creating.get(&self.profile) == Some(&self.request) {
                host.creating.remove(&self.profile);
            }
        });
    }
}

struct PopupCreationGuard(String);
impl Drop for PopupCreationGuard {
    fn drop(&mut self) {
        HOST.with(|host| { host.borrow_mut().building_popups.remove(&self.0); });
    }
}

fn native_error() -> String {
    "AI_BROWSER_EMBEDDED_NATIVE: WebView2 could not complete this operation. Retry or use Chrome/Edge.".into()
}
fn missing() -> String {
    "AI_BROWSER_EMBEDDED_NOT_OPEN: Open this profile in the app first.".into()
}
fn superseded() -> String {
    "AI_BROWSER_EMBEDDED_SUPERSEDED: A newer view request replaced this operation.".into()
}
fn closing() -> String {
    "AI_BROWSER_EMBEDDED_BUSY: This profile is closing. Retry shortly.".into()
}
fn note_request(request: u64) -> Result<(), String> {
    if request == 0 || request > 9_007_199_254_740_991 {
        return Err("AI_BROWSER_EMBEDDED_REQUEST: Invalid view request.".into());
    }
    if LATEST_REQUEST.fetch_max(request, Ordering::SeqCst) > request {
        return Err(superseded());
    }
    Ok(())
}
fn current(request: u64) -> bool {
    LATEST_REQUEST.load(Ordering::SeqCst) == request
}
fn rect(bounds: EmbeddedBounds) -> wry::Rect {
    wry::Rect {
        position: wry::dpi::LogicalPosition::new(bounds.x, bounds.y).into(),
        size: wry::dpi::LogicalSize::new(bounds.width, bounds.height).into(),
    }
}
fn store(app: &AppHandle) -> Result<ProfileStore, String> {
    Ok(ProfileStore::new(
        app.path()
            .app_local_data_dir()
            .map_err(|_| native_error())?
            .join("ai-browser"),
    ))
}
async fn on_main<T: Send + 'static>(
    app: &AppHandle,
    task: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    on_main_scheduled(app, false, move |_| task()).await
}
async fn on_main_cancellable<T: Send + 'static>(
    app: &AppHandle,
    task: impl FnOnce(Arc<AtomicBool>) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    on_main_scheduled(app, true, task).await
}
async fn on_main_scheduled<T: Send + 'static>(
    app: &AppHandle,
    native_build: bool,
    task: impl FnOnce(Arc<AtomicBool>) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let (tx, rx) = oneshot::channel();
    let cancelled = Arc::new(AtomicBool::new(false));
    let task_cancelled = cancelled.clone();
    app.run_on_main_thread(move || {
        let run = move || {
            if tx.is_closed() { return; }
            let result = task(task_cancelled);
            let _ = tx.send(result);
        };
        if native_build {
            // Return from Tao's callback BEFORE WRY starts its nested pump.
            // On a posting failure the captured sender drops, reporting error.
            let _ = native_dispatch::post(run);
        } else {
            run();
        }
    })
    .map_err(|_| native_error())?;
    match tokio::time::timeout(Duration::from_secs(45), rx).await {
        Ok(result) => result.map_err(|_| native_error())?,
        Err(_) => {
            cancelled.store(true, Ordering::SeqCst);
            Err("AI_BROWSER_EMBEDDED_TIMEOUT: WebView2 initialization timed out. Retry or use Chrome/Edge.".into())
        }
    }
}
fn emit(app: &AppHandle, info: &EmbeddedSession) {
    // Target only the trusted shell; no titles, full URLs or authentication claims.
    let _ = app.emit_to("main", "ai-browser:embedded-status", info);
}
fn update_status(
    app: AppHandle,
    profile: String,
    instance: u64,
    sequence: u64,
    state: Option<&'static str>,
    origin: Option<String>,
) {
    let target = app.clone();
    // WebView2 can invoke events synchronously inside load_url/reload. Bounce
    // through the async runtime so run_on_main_thread never reenters HOST's borrow.
    tauri::async_runtime::spawn(async move {
        let _ = app.run_on_main_thread(move || {
            HOST.with(|host| {
                let mut host = host.borrow_mut();
                if let Some(session) = host.sessions.get_mut(&profile) {
                    if session.instance != instance || (state.is_some() && sequence < session.last_event) {
                        return;
                    }
                    if let Some(state) = state {
                        session.last_event = sequence;
                        session.info.status = state.into();
                    }
                    if let Some(origin) = origin {
                        if sequence >= session.last_origin_event {
                            session.last_origin_event = sequence;
                            session.info.current_origin = Some(origin);
                        }
                    }
                    if state == Some("ready") {
                        let _ = apply_adapter(&session.webview, session.info.light_session_enabled);
                    }
                    emit(&target, &session.info);
                }
            })
        });
    });
}
fn apply_adapter(view: &WebView, enabled: bool) -> Result<(), String> {
    let url = view.url().map_err(|_| native_error())?;
    if !policy::is_chatgpt_origin(&url) {
        return Ok(());
    }
    let call = if enabled {
        "window.__DNMINH_LIGHTSESSION__?.setEnabled(true);"
    } else {
        "window.__DNMINH_LIGHTSESSION__?.setEnabled(false);"
    };
    view.evaluate_script(call).map_err(|_| native_error())
}

#[derive(Clone, Serialize)]
struct ExternalNotice {
    profile_id: String,
    request_id: String,
    origin: String,
}
fn queue_external(app: &AppHandle, profile: &str, url: String) {
    let Some(origin) = policy::external_origin(&url) else {
        return;
    };
    let app = app.clone();
    let profile = profile.to_string();
    let target = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = app.run_on_main_thread(move || {
            HOST.with(|host| {
                let mut host = host.borrow_mut();
                host.external.retain(|_, entry| {
                    entry.created.elapsed() < Duration::from_secs(120)
                        && entry.profile_id != profile
                });
                if host.external.len() >= 16 {
                    return;
                }
                let request_id = uuid::Uuid::new_v4().to_string();
                host.external.insert(
                    request_id.clone(),
                    ExternalLink {
                        url,
                        profile_id: profile.clone(),
                        created: Instant::now(),
                    },
                );
                let _ = target.emit_to(
                    "main",
                    "ai-browser:external-link",
                    ExternalNotice {
                        profile_id: profile,
                        request_id,
                        origin,
                    },
                );
            })
        });
    });
}

fn build_options<'a>(
    builder: WebViewBuilder<'a>,
    app: AppHandle,
    profile: String,
    from_chatgpt_popup: bool,
) -> WebViewBuilder<'a> {
    builder
        // Override WRY .54's default argument string, which otherwise disables
        // msSmartScreenProtection. An explicit empty string preserves browser security.
        .with_additional_browser_args("")
        .with_visible(false)
        .with_focused(false)
        .with_background_color((255, 255, 255, 255))
        .with_devtools(false)
        .with_clipboard(false)
        .with_autoplay(false)
        .with_hotkeys_zoom(true)
        // WRY .54 on Windows injects into all frames; ADAPTER independently checks
        // window.top === window and the exact ChatGPT origin before doing anything.
        .with_initialization_script_for_main_only(ADAPTER, true)
        .with_navigation_handler(move |url| {
            // Attachment redirects and blob downloads must reach WebView2's
            // native download pipeline; otherwise the navigation guard turns a
            // Download click into an external-link prompt or silently blocks it.
            if policy::attachment_navigation_allowed(&url) { return true; }
            match policy::popup_navigation_decision(&url, from_chatgpt_popup) {
                NavigationDecision::Embedded => true,
                NavigationDecision::ConfirmExternal => {
                    queue_external(&app, &profile, url);
                    false
                }
                NavigationDecision::Block => url == "about:blank",
            }
        })
    // No with_ipc_handler, custom protocol, user agent or autoplay grant.
}

fn attach_events(
    view: &WebView,
    app: &AppHandle,
    profile: &str,
    is_popup: bool,
    instance: u64,
) -> Result<(), String> {
    let core = view.webview();
    unsafe {
        let mut token = 0;
        if !is_popup {
            let shortcut_app = app.clone();
            view.controller()
                .add_AcceleratorKeyPressed(
                    &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                        let Some(args) = args else {
                            return Ok(());
                        };
                        let mut key = 0;
                        args.VirtualKey(&mut key)?;
                        let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                        args.KeyEventKind(&mut kind)?;
                        if key != u32::from(b'K')
                            || kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                            || GetKeyState(i32::from(VK_CONTROL.0)) >= 0
                            || GetKeyState(i32::from(VK_MENU.0)) < 0
                            || GetKeyState(i32::from(VK_SHIFT.0)) < 0
                        {
                            return Ok(());
                        }
                        args.SetHandled(true)?;
                        let mut physical = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
                        args.PhysicalKeyStatus(&mut physical)?;
                        if physical.WasKeyDown.as_bool() {
                            return Ok(());
                        }
                        let app = shortcut_app.clone();
                        tauri::async_runtime::spawn(async move {
                            let target = app.clone();
                            let _ = app.run_on_main_thread(move || {
                                LATEST_REQUEST.fetch_add(1, Ordering::SeqCst);
                                HOST.with(|host| {
                                    let mut host = host.borrow_mut();
                                    for session in host.sessions.values_mut() {
                                        let was_visible = session.info.visible;
                                        if !was_visible { continue; }
                                        let _ = session.webview.set_visible(false);
                                        memory_hint(&session.webview, false);
                                        if was_visible {
                                            let _ = session.webview.focus_parent();
                                        }
                                        session.info.visible = false;
                                        emit(&target, &session.info);
                                    }
                                    host.visible = false;
                                });
                                let _ = target.emit_to("main", "ai-browser:command-palette", ());
                            });
                        });
                        Ok(())
                    })),
                    &mut token,
                )
                .map_err(|_| native_error())?;
            let event_sequence = Arc::new(AtomicU64::new(0));
            let latest_navigation = Arc::new(AtomicU64::new(0));
            let (source_app, source_profile, source_sequence) = (app.clone(), profile.to_string(), event_sequence.clone());
            core.add_SourceChanged(
                &SourceChangedEventHandler::create(Box::new(move |sender, _| {
                    let Some(sender) = sender else { return Ok(()); };
                    let mut source = Default::default();
                    sender.Source(&mut source)?;
                    let source = webview2_com::take_pwstr(source);
                    // A storage URL can render inline instead of downloading.
                    // Always show the actual native origin, never a stale
                    // ChatGPT label over a downloaded HTML/document preview.
                    if policy::navigation_decision(&source) == NavigationDecision::Embedded
                        || policy::attachment_navigation_allowed(&source)
                    {
                        update_status(source_app.clone(), source_profile.clone(), instance,
                            source_sequence.fetch_add(1, Ordering::SeqCst), None,
                            url::Url::parse(&source).ok().map(|url| url.origin().ascii_serialization()));
                    }
                    Ok(())
                })), &mut token,
            ).map_err(|_| native_error())?;
            let (sequence_start, navigation_start) =
                (event_sequence.clone(), latest_navigation.clone());
            let (app_start, profile_start) = (app.clone(), profile.to_string());
            core.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else {
                        return Ok(());
                    };
                    let mut uri = Default::default();
                    args.Uri(&mut uri)?;
                    let uri = webview2_com::take_pwstr(uri);
                    if policy::navigation_decision(&uri) == NavigationDecision::Embedded {
                        let mut navigation = 0;
                        args.NavigationId(&mut navigation)?;
                        navigation_start.store(navigation, Ordering::SeqCst);
                        let origin = url::Url::parse(&uri)
                            .ok()
                            .map(|url| url.origin().ascii_serialization());
                        update_status(
                            app_start.clone(),
                            profile_start.clone(),
                            instance,
                            sequence_start.fetch_add(1, Ordering::SeqCst),
                            Some("loading"),
                            origin,
                        );
                    }
                    Ok(())
                })),
                &mut token,
            )
            .map_err(|_| native_error())?;
            let (app_complete, profile_complete) = (app.clone(), profile.to_string());
            let (sequence_complete, navigation_complete) =
                (event_sequence.clone(), latest_navigation);
            core.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                    let (Some(sender), Some(args)) = (sender, args) else {
                        return Ok(());
                    };
                    let mut uri = Default::default();
                    sender.Source(&mut uri)?;
                    let uri = webview2_com::take_pwstr(uri);
                    if policy::navigation_decision(&uri) != NavigationDecision::Embedded {
                        return Ok(());
                    }
                    let mut success = Default::default();
                    args.IsSuccess(&mut success)?;
                    let mut navigation = 0;
                    args.NavigationId(&mut navigation)?;
                    if navigation != navigation_complete.load(Ordering::SeqCst) {
                        return Ok(());
                    }
                    update_status(
                        app_complete.clone(),
                        profile_complete.clone(),
                        instance,
                        sequence_complete.fetch_add(1, Ordering::SeqCst),
                        Some(if success.as_bool() { "ready" } else { "error" }),
                        url::Url::parse(&uri)
                            .ok()
                            .map(|url| url.origin().ascii_serialization()),
                    );
                    Ok(())
                })),
                &mut token,
            )
            .map_err(|_| native_error())?;
            let (app_failed, profile_failed) = (app.clone(), profile.to_string());
            let sequence_failed = event_sequence.clone();
            core.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |_, _| {
                    update_status(
                        app_failed.clone(),
                        profile_failed.clone(),
                        instance,
                        sequence_failed.fetch_add(1, Ordering::SeqCst),
                        Some("error"),
                        None,
                    );
                    Ok(())
                })),
                &mut token,
            )
            .map_err(|_| native_error())?;
            let (app_closed, profile_closed) = (app.clone(), profile.to_string());
            core.add_WindowCloseRequested(
                &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                    update_status(
                        app_closed.clone(),
                        profile_closed.clone(),
                        instance,
                        event_sequence.fetch_add(1, Ordering::SeqCst),
                        Some("error"),
                        None,
                    );
                    Ok(())
                })),
                &mut token,
            )
            .map_err(|_| native_error())?;
        }
        downloads::attach(view, app, profile)?;

        let (app, profile) = (app.clone(), profile.to_string());
        // WRY's default handler denies windows. Our handler then supplies a
        // same-environment raw child only after a real user gesture. The event
        // arguments and deferral stay in GUI-thread storage (no unsafe Send).
        core.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                args.SetHandled(true)?;
                let mut initiated = Default::default();
                args.IsUserInitiated(&mut initiated)?;
                if !initiated.as_bool() {
                    return Ok(());
                }
                let mut uri = Default::default();
                args.Uri(&mut uri)?;
                let uri = webview2_com::take_pwstr(uri);
                // ChatGPT may open about:blank first and set the GitHub URL
                // later. Bind the popup policy to its initiating frame.
                let from_chatgpt = args
                    .cast::<ICoreWebView2NewWindowRequestedEventArgs3>()
                    .and_then(|args| args.OriginalSourceFrameInfo())
                    .is_ok_and(|frame| {
                        let mut source = Default::default();
                        frame.Source(&mut source).is_ok()
                            && policy::is_chatgpt_origin(&webview2_com::take_pwstr(source))
                    });
                let navigation = if policy::attachment_navigation_allowed(&uri) {
                    NavigationDecision::Embedded
                } else {
                    policy::popup_navigation_decision(&uri, from_chatgpt)
                };
                match navigation {
                    NavigationDecision::ConfirmExternal => {
                        queue_external(&app, &profile, uri);
                        return Ok(());
                    }
                    NavigationDecision::Block if uri != "about:blank" => return Ok(()),
                    NavigationDecision::Block => {}
                    NavigationDecision::Embedded => {}
                }
                let accepted = HOST.with(|host| {
                    let host = host.borrow();
                    host.sessions
                        .get(&profile)
                        .is_some_and(|s| s.instance == instance)
                        && host
                            .popups
                            .values()
                            .filter(|p| p.profile_id == profile)
                            .count()
                            + host
                                .pending_popups
                                .values()
                                .filter(|p| p.profile_id == profile)
                                .count()
                            + host
                                .building_popups
                                .values()
                                .filter(|id| *id == &profile)
                                .count()
                            < policy::MAX_POPUPS_PER_PROFILE
                });
                if !accepted {
                    return Ok(());
                }
                let key = uuid::Uuid::new_v4().to_string();
                let deferral = args.GetDeferral()?;
                HOST.with(|host| {
                    host.borrow_mut().pending_popups.insert(
                        key.clone(),
                        PendingPopup {
                            profile_id: profile.clone(),
                            instance,
                            from_chatgpt,
                            args,
                            deferral,
                        },
                    );
                });
                let target = app.clone();
                let queued_key = key.clone();
                // Return this WebView2 callback before creating another
                // controller; the deferral remains in GUI-owned HOST storage.
                if native_dispatch::post(move || create_popup(&target, &queued_key)).is_err() {
                    let pending = HOST.with(|host| host.borrow_mut().pending_popups.remove(&key));
                    drop(pending);
                }
                Ok(())
            })),
            &mut token,
        )
        .map_err(|_| native_error())?;
    }
    Ok(())
}

fn create_popup(app: &AppHandle, key: &str) {
    let pending = HOST.with(|host| {
        let mut host = host.borrow_mut();
        let pending = host.pending_popups.remove(key);
        if let Some(pending) = &pending {
            // WRY construction pumps messages: keep this popup counted while
            // other user gestures are processed before its controller exists.
            host.building_popups.insert(key.to_string(), pending.profile_id.clone());
        }
        pending
    });
    let Some(pending) = pending else {
        return;
    };
    let building = PopupCreationGuard(key.to_string());
    let result = (|| -> Result<(), String> {
        let env = HOST
            .with(|host| {
                host.borrow()
                    .sessions
                    .get(&pending.profile_id)
                    .filter(|s| s.instance == pending.instance)
                    .map(|s| s.webview.environment())
            })
            .ok_or_else(missing)?;
        let label = format!("ai-browser-popup-{key}");
        let window = WindowBuilder::new(app, &label)
            .title("DNMINH AI Workspace")
            .inner_size(540.0, 720.0)
            .min_inner_size(360.0, 420.0)
            .visible(false)
            .build()
            .map_err(|_| native_error())?;
        let built = (|| -> Result<WebView, String> {
            let title_window = window.clone();
            let from_chatgpt = pending.from_chatgpt;
            let view = build_options(
                WebViewBuilder::new().with_environment(env),
                app.clone(),
                pending.profile_id.clone(),
                from_chatgpt,
            )
            .with_on_page_load_handler(move |_, uri| {
                if let Some(origin) = policy::popup_display_origin(&uri, from_chatgpt) {
                    let _ = title_window.set_title(&format!("{origin} — DNMINH AI Workspace"));
                }
            })
            .build(&window)
            .map_err(|_| native_error())?;
            configure_webview_security(&view)?;
            attach_events(&view, app, &pending.profile_id, true, pending.instance)?;
            let source_window = window.clone();
            unsafe {
                let mut token = 0;
                view.webview().add_SourceChanged(
                    &SourceChangedEventHandler::create(Box::new(move |sender, _| {
                        let Some(sender) = sender else { return Ok(()); };
                        let mut source = Default::default();
                        sender.Source(&mut source)?;
                        let source = webview2_com::take_pwstr(source);
                        if let Some(origin) = policy::popup_display_origin(&source, from_chatgpt) {
                            let _ = source_window.set_title(&format!("{origin} — DNMINH AI Workspace"));
                        } else {
                            let _ = source_window.set_title("DNMINH AI Workspace");
                        }
                        Ok(())
                    })), &mut token,
                ).map_err(|_| native_error())?;
            }
            let close_app = app.clone();
            let close_label = label.clone();
            unsafe {
                let mut token = 0;
                view.webview()
                    .add_WindowCloseRequested(
                        &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                            let (app, label) = (close_app.clone(), close_label.clone());
                            tauri::async_runtime::spawn(async move {
                                let _ = app.run_on_main_thread(move || {
                                    let popup =
                                        HOST.with(|host| host.borrow_mut().popups.remove(&label));
                                    if let Some(popup) = popup {
                                        let _ = popup.window.destroy();
                                    }
                                });
                            });
                            Ok(())
                        })),
                        &mut token,
                    )
                    .map_err(|_| native_error())?;
            }
            if !HOST.with(|host| {
                host.borrow()
                    .sessions
                    .get(&pending.profile_id)
                    .is_some_and(|s| s.instance == pending.instance)
            }) {
                return Err(superseded());
            }
            unsafe {
                pending
                    .args
                    .SetNewWindow(&view.webview())
                    .map_err(|_| native_error())?;
            }
            view.set_visible(true).map_err(|_| native_error())?;
            Ok(view)
        })();
        let view = match built {
            Ok(view) => view,
            Err(error) => {
                let _ = window.destroy();
                return Err(error);
            }
        };
        if !HOST.with(|host| {
            host.borrow()
                .sessions
                .get(&pending.profile_id)
                .is_some_and(|s| s.instance == pending.instance)
        }) {
            let _ = window.destroy();
            return Err(superseded());
        }
        let app_events = app.clone();
        let popup_label = label.clone();
        window.on_window_event(move |event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                let label = popup_label.clone();
                let app = app_events.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = app.run_on_main_thread(move || {
                        let popup = HOST.with(|host| host.borrow_mut().popups.remove(&label));
                        // WRY/COM teardown can pump callbacks. Drop the owned
                        // renderer only after releasing HOST's mutable borrow.
                        drop(popup);
                    });
                });
            }
        });
        let _ = window.show();
        let _ = window.set_focus();
        HOST.with(|host| {
            host.borrow_mut().popups.insert(
                label,
                Popup {
                    webview: view,
                    window,
                    profile_id: pending.profile_id.clone(),
                },
            );
        });
        Ok(())
    })();
    // Do not expose OAuth URLs or native errors in diagnostics.
    if result.is_err() {
        let _ = app.emit_to(
            "main",
            "ai-browser:popup-blocked",
            serde_json::json!({"profile_id":pending.profile_id,"reason":"native"}),
        );
    }
    drop(building);
    drop(pending);
}

pub async fn status(app: &AppHandle) -> Result<EmbeddedStatus, String> {
    on_main(app, || {
        HOST.with(|host| {
            let host = host.borrow();
            let mut sessions: Vec<_> = host.sessions.values().map(|s| s.info.clone()).collect();
            sessions.sort_by(|a, b| a.profile_id.cmp(&b.profile_id));
            Ok(EmbeddedStatus {
                supported: true,
                engine: "webview2",
                lightsession_supported: true,
                active_profile_id: host.active.clone(),
                visible: host.visible,
                sessions,
            })
        })
    })
    .await
}

fn prepare_selection(app: &AppHandle, profile: &str) -> Result<bool, String> {
    HOST.with(|host| {
        let mut host = host.borrow_mut();
        // The shell has selected this profile already. Hide any other account
        // before even joining the cold queue; its drafts and renderer stay warm.
        if host.active.as_deref() != Some(profile) {
            for session in host.sessions.values_mut() {
                if session.info.visible {
                    session
                        .webview
                        .set_visible(false)
                        .map_err(|_| native_error())?;
                    memory_hint(&session.webview, false);
                    let _ = session.webview.focus_parent();
                    session.info.visible = false;
                    emit(app, &session.info);
                }
            }
            host.visible = false;
            host.active = None;
        }
        Ok(host.sessions.contains_key(profile))
    })
}

fn show_session(
    app: &AppHandle,
    profile: &str,
    bounds: EmbeddedBounds,
    request: u64,
    url: Option<&str>,
) -> Result<EmbeddedSession, String> {
    if !current(request) {
        return Err(superseded());
    }
    if PENDING_CLOSES.contains(profile) {
        return Err(closing());
    }
    HOST.with(|host| {
        let mut host = host.borrow_mut();
        if !host.sessions.contains_key(profile) {
            return Err(missing());
        }
        for (id, session) in &mut host.sessions {
            if id != profile && session.info.visible {
                session
                    .webview
                    .set_visible(false)
                    .map_err(|_| native_error())?;
                memory_hint(&session.webview, false);
                session.info.visible = false;
                emit(app, &session.info);
            }
        }
        let session = host.sessions.get_mut(profile).ok_or_else(missing)?;
        session
            .webview
            .set_bounds(rect(bounds))
            .map_err(|_| native_error())?;
        if let Some(url) = url {
            session.webview.load_url(url).map_err(|_| native_error())?;
        }
        memory_hint(&session.webview, true);
        session
            .webview
            .set_visible(true)
            .map_err(|_| native_error())?;
        session.webview.focus().map_err(|_| native_error())?;
        session.info.visible = true;
        session.info.last_activated_at = chrono::Utc::now().timestamp();
        let info = session.info.clone();
        host.active = Some(profile.into());
        host.visible = true;
        emit(app, &info);
        Ok(info)
    })
}

pub async fn activate(
    app: &AppHandle,
    profile: String,
    bounds: EmbeddedBounds,
    request: u64,
    url: Option<String>,
) -> Result<EmbeddedActivation, String> {
    validate_id(&profile)?;
    let bounds = bounds.validate()?;
    let url = url.as_deref().map(validate_url).transpose()?;
    note_request(request)?;
    let started = Instant::now();
    let target = app.clone();
    let warm_profile = profile.clone();
    let warm_url = url.clone();
    activate_with_warm_fast_path(
        &OPERATIONS,
        || async {
            on_main(app, move || {
                if !current(request) {
                    return Err(superseded());
                }
                // Do not add cold-operation mutex waiting to a warm switch.
                // Native construction starts outside Tao's event callback, so
                // its nested Win32 pump can deliver this warm-selection task.
                // Recheck pending releases on the GUI thread, and end the HOST
                // borrow before show_session performs native operations.
                let warm = HOST.with(|host| host.borrow().sessions.contains_key(&warm_profile));
                if PENDING_CLOSES.contains(&warm_profile) || !warm {
                    prepare_selection(&target, &warm_profile)?;
                    return Ok(None);
                }
                let info =
                    show_session(&target, &warm_profile, bounds, request, warm_url.as_deref())?;
                Ok(Some(EmbeddedActivation {
                    session: info,
                    cold_start: false,
                    elapsed_ms: started.elapsed().as_secs_f64() * 1000.0,
                }))
            })
            .await
        },
        || activate_serialized(app, profile, bounds, request, url, started),
    )
    .await
}

async fn activate_serialized(
    app: &AppHandle,
    profile: String,
    bounds: EmbeddedBounds,
    request: u64,
    url: Option<String>,
    started: Instant,
) -> Result<EmbeddedActivation, String> {
    if !current(request) {
        return Err(superseded());
    }
    let check = profile.clone();
    let hide_target = app.clone();
    let warm = on_main(app, move || {
        if !current(request) {
            return Err(superseded());
        }
        // A duplicate release can be queued behind this activation. Never show
        // or recreate a profile until every accepted release has finished.
        if PENDING_CLOSES.contains(&check) {
            return Err(closing());
        }
        prepare_selection(&hide_target, &check)
    })
    .await?;
    if !warm {
        let checked = profile.clone();
        let root = store(app)?;
        let (metadata, directory) = tauri::async_runtime::spawn_blocking(move || {
            let metadata = root.get(&checked)?;
            if metadata.archived {
                return Err("AI_BROWSER_ARCHIVED: Restore this profile before opening it.".into());
            }
            let directory = root.embedded_directory(&checked)?;
            root.mark_opened(&checked)?;
            Ok::<_, String>((metadata, directory))
        })
        .await
        .map_err(|_| native_error())??;
        if !current(request) {
            return Err(superseded());
        }
        let target = app.clone();
        let id = profile.clone();
        let first_url = url.clone().unwrap_or_else(|| policy::CHATGPT_HOME.into());
        on_main_cancellable(app, move |cancelled| {
            if !current(request) { return Err(superseded()); }
            if PENDING_CLOSES.contains(&id) { return Err(closing()); }
            HOST.with(|host| {
                let mut host = host.borrow_mut();
                if host.creating.contains_key(&id) { return Err("AI_BROWSER_EMBEDDED_BUSY: This profile is still initializing. Retry shortly.".to_string()); }
                if host.sessions.len() + host.creating.len() >= policy::MAX_OPEN_SESSIONS {
                    return Err("AI_BROWSER_EMBEDDED_LIMIT: Close an unused embedded session to free memory before opening another.".into());
                }
                host.creating.insert(id.clone(), request);
                Ok(())
            })?;
            let _creation = CreationGuard { profile: id.clone(), request };
            let window = target.get_webview_window("main").ok_or_else(missing)?;
            let mut context = wry::WebContext::new(Some(directory));
            // Start without a URL. Apply native security BEFORE first network navigation.
            let view = build_options(
                WebViewBuilder::new_with_web_context(&mut context),
                target.clone(),
                id.clone(),
                false,
            )
            .with_bounds(rect(bounds))
            .build_as_child(&window)
            .map_err(|_| native_error())?;
            // WRY pumps a nested native event loop while creating WebView2.
            // A newer selection, hidden shell or timeout may have arrived there.
            if cancelled.load(Ordering::SeqCst) || !current(request) { return Err(superseded()); }
            if PENDING_CLOSES.contains(&id) { return Err(closing()); }
            configure_webview_security(&view)?;
            // A cold build may be superseded before its first show. Give that
            // retained, initially hidden page the same low-memory target.
            memory_hint(&view, false);
            let instance = NEXT_INSTANCE.fetch_add(1, Ordering::SeqCst);
            attach_events(&view, &target, &id, false, instance)?;
            if cancelled.load(Ordering::SeqCst) || !current(request) { return Err(superseded()); }
            if PENDING_CLOSES.contains(&id) { return Err(closing()); }
            let now = chrono::Utc::now().timestamp();
            let info = EmbeddedSession { profile_id: id.clone(), status: "loading".into(), visible: false,
                light_session_enabled: metadata.light_session_enabled, zoom_factor: 1.0,
                created_at: now, last_activated_at: now, current_origin: Some("https://chatgpt.com".into()) };
            HOST.with(|host| {
                let mut host = host.borrow_mut();
                host.sessions.insert(id.clone(), Session { webview: view, _context: context, info, instance, last_event: 0, last_origin_event: 0 });
                OPEN_COUNT.store(host.sessions.len(), Ordering::SeqCst);
            });
            HOST.with(|host| host.borrow().sessions.get(&id).ok_or_else(missing)?.webview.load_url(&first_url).map_err(|_| native_error()))?;
            Ok(())
        }).await?;
    }
    let target = app.clone();
    let info = on_main(app, move || {
        show_session(
            &target,
            &profile,
            bounds,
            request,
            if warm { url.as_deref() } else { None },
        )
    })
    .await?;
    Ok(EmbeddedActivation {
        session: info,
        cold_start: !warm,
        elapsed_ms: started.elapsed().as_secs_f64() * 1000.0,
    })
}

pub async fn set_bounds(
    app: &AppHandle,
    bounds: EmbeddedBounds,
    profile: Option<String>,
    request: Option<u64>,
) -> Result<(), String> {
    let bounds = bounds.validate()?;
    if let Some(profile) = &profile {
        validate_id(profile)?;
    }
    if let Some(request) = request {
        if request == 0 || request > 9_007_199_254_740_991 {
            return Err("AI_BROWSER_EMBEDDED_REQUEST".into());
        }
        if LATEST_BOUNDS_REQUEST.fetch_max(request, Ordering::SeqCst) > request {
            return Ok(());
        }
    }
    on_main(app, move || {
        HOST.with(|host| {
            let host = host.borrow();
            if request.is_some_and(|request| {
                request < LATEST_BOUNDS_REQUEST.load(Ordering::SeqCst)
                    || request < LATEST_REQUEST.load(Ordering::SeqCst)
            }) || profile
                .as_ref()
                .is_some_and(|profile| host.active.as_ref() != Some(profile))
            {
                return Ok(());
            }
            if let Some(session) = host.active.as_ref().and_then(|id| host.sessions.get(id)) {
                session
                    .webview
                    .set_bounds(rect(bounds))
                    .map_err(|_| native_error())?;
            }
            Ok(())
        })
    })
    .await
}
pub async fn set_visible(app: &AppHandle, visible: bool, request: u64) -> Result<(), String> {
    note_request(request)?;
    // Bypass the cold-operation mutex and invalidate a pending create immediately.
    // Native construction's pump can deliver this GUI task because construction
    // no longer occupies Tao's event-handler callback.
    let target = app.clone();
    on_main(app, move || {
        if !current(request) {
            return Err(superseded());
        }
        HOST.with(|host| {
            let mut host = host.borrow_mut();
            let active = host.active.clone();
            for (id, session) in &mut host.sessions {
                let show = visible && active.as_deref() == Some(id.as_str());
                let was_visible = session.info.visible;
                if show == was_visible { continue; }
                if show { memory_hint(&session.webview, true); }
                session
                    .webview
                    .set_visible(show)
                    .map_err(|_| native_error())?;
                if !show { memory_hint(&session.webview, false); }
                session.info.visible = show;
                if show {
                    session.webview.focus().map_err(|_| native_error())?;
                } else if was_visible && !visible {
                    let _ = session.webview.focus_parent();
                }
                emit(&target, &session.info);
            }
            host.visible = visible && active.is_some();
            Ok(())
        })
    })
    .await
}
pub async fn action(
    app: &AppHandle,
    profile: String,
    action: EmbeddedAction,
    zoom: Option<f64>,
) -> Result<(), String> {
    validate_id(&profile)?;
    let _guard = OPERATIONS.lock().await;
    let target = app.clone();
    on_main(app, move || {
        HOST.with(|host| {
            let mut host = host.borrow_mut();
            let session = host.sessions.get_mut(&profile).ok_or_else(missing)?;
            match action {
                EmbeddedAction::Back => unsafe {
                    session
                        .webview
                        .webview()
                        .GoBack()
                        .map_err(|_| native_error())?;
                },
                EmbeddedAction::Forward => unsafe {
                    session
                        .webview
                        .webview()
                        .GoForward()
                        .map_err(|_| native_error())?;
                },
                EmbeddedAction::Reload => session.webview.reload().map_err(|_| native_error())?,
                EmbeddedAction::Home => session
                    .webview
                    .load_url(policy::CHATGPT_HOME)
                    .map_err(|_| native_error())?,
                EmbeddedAction::Zoom => {
                    let zoom = zoom
                        .filter(|z| z.is_finite() && (0.5..=2.0).contains(z))
                        .ok_or("AI_BROWSER_EMBEDDED_ZOOM: Choose 50–200%.")?;
                    session.webview.zoom(zoom).map_err(|_| native_error())?;
                    session.info.zoom_factor = zoom;
                    emit(&target, &session.info);
                }
            }
            Ok(())
        })
    })
    .await
}
pub async fn close(app: &AppHandle, profile: String) -> Result<(), String> {
    validate_id(&profile)?;
    // Register before awaiting the operation queue. Move the guard into the
    // actual GUI callback so a caller timeout cannot expose a renderer that a
    // delayed release could still destroy. Duplicate releases are counted.
    let pending_close = PENDING_CLOSES.register(&profile)?;
    let _guard = OPERATIONS.lock().await;
    on_main(app, move || {
        let _pending_close = pending_close;
        if downloads::has_active_profile(&profile) {
            return Err("AI_BROWSER_DOWNLOAD_ACTIVE: Finish or cancel downloads before releasing this profile.".into());
        }
        let (session, popups, pending) = HOST.with(|host| {
            let mut host = host.borrow_mut();
            let labels: Vec<_> = host
                .popups
                .iter()
                .filter(|(_, p)| p.profile_id == profile)
                .map(|(id, _)| id.clone())
                .collect();
            let popups: Vec<_> = labels
                .iter()
                .filter_map(|id| host.popups.remove(id))
                .collect();
            let ids: Vec<_> = host
                .pending_popups
                .iter()
                .filter(|(_, p)| p.profile_id == profile)
                .map(|(id, _)| id.clone())
                .collect();
            let pending: Vec<_> = ids
                .iter()
                .filter_map(|id| host.pending_popups.remove(id))
                .collect();
            let session = host.sessions.remove(&profile);
            if host.active.as_deref() == Some(&profile) {
                host.active = None;
                host.visible = false;
            }
            host.external.retain(|_, entry| entry.profile_id != profile);
            OPEN_COUNT.store(host.sessions.len(), Ordering::SeqCst);
            (session, popups, pending)
        });
        drop(pending);
        for popup in popups {
            let _ = popup.window.destroy();
            drop(popup);
        }
        drop(session); // Releases RAM; persistent browser data is retained.
        Ok(())
    })
    .await
}
pub async fn set_lightsession(
    app: &AppHandle,
    profile: String,
    enabled: bool,
) -> Result<(), String> {
    validate_id(&profile)?;
    let _guard = OPERATIONS.lock().await;
    let root = store(app)?;
    let saved = profile.clone();
    tauri::async_runtime::spawn_blocking(move || root.set_light_session(&saved, enabled))
        .await
        .map_err(|_| native_error())??;
    let target = app.clone();
    on_main(app, move || {
        HOST.with(|host| {
            let mut host = host.borrow_mut();
            if let Some(session) = host.sessions.get_mut(&profile) {
                session.info.light_session_enabled = enabled;
                apply_adapter(&session.webview, enabled)?;
                emit(&target, &session.info);
            }
            Ok(())
        })
    })
    .await
}
pub async fn open_external(app: &AppHandle, request: String) -> Result<(), String> {
    validate_id(&request)?;
    let url = on_main(app, move || {
        HOST.with(|host| {
            let entry = host
                .borrow_mut()
                .external
                .remove(&request)
                .ok_or("AI_BROWSER_EXTERNAL_EXPIRED: Select the link again.")?;
            if entry.created.elapsed() > Duration::from_secs(120)
                || policy::external_origin(&entry.url).is_none()
            {
                return Err("AI_BROWSER_EXTERNAL_EXPIRED: Select the link again.".into());
            }
            Ok(entry.url)
        })
    })
    .await?;
    app.opener()
        .open_url(url, None::<String>)
        .map_err(|_| "AI_BROWSER_EXTERNAL_FAILED: Could not open the browser.".into())
}
pub async fn discard_external(app: &AppHandle, request: String) -> Result<(), String> {
    validate_id(&request)?;
    on_main(app, move || {
        HOST.with(|host| {
            host.borrow_mut().external.remove(&request);
        });
        Ok(())
    })
    .await
}
pub async fn download_list(app: &AppHandle) -> Result<crate::modules::ai_browser_downloads::EmbeddedDownloads, String> {
    downloads::list(app).await
}
pub async fn download_action(app: &AppHandle, id: Option<String>, action: String) -> Result<crate::modules::ai_browser_downloads::EmbeddedDownloads, String> {
    downloads::act(app, id, action).await?;
    downloads::list(app).await
}
pub fn has_open_sessions() -> bool {
    OPEN_COUNT.load(Ordering::SeqCst) > 0
}
pub fn on_main_destroyed(app: &AppHandle) {
    LATEST_REQUEST.fetch_add(1, Ordering::SeqCst);
    OPEN_COUNT.store(0, Ordering::SeqCst);
    let _ = app.run_on_main_thread(|| {
        native_dispatch::cancel_pending();
        downloads::shutdown();
        let old = HOST.with(|host| std::mem::take(&mut *host.borrow_mut()));
        drop(old.pending_popups);
        for (_, popup) in old.popups {
            let _ = popup.window.destroy();
        }
        drop(old.sessions);
    });
}
