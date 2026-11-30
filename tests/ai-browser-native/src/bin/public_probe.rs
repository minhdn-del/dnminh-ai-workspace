//! Passive public-site observation, NOT a ChatGPT authentication/chat test.
//! Fresh disposable profile; default UA and browser security. No DOM/script
//! evaluation, credentials, cookies, request bodies, login or chat interaction.
#[cfg(target_os = "windows")]
#[path = "../../../../src-tauri/src/modules/ai_browser_embedded_policy.rs"]
mod ai_browser_embedded_policy;
#[cfg(target_os = "windows")]
#[path = "../../../../src-tauri/src/modules/ai_browser_embedded_security_windows.rs"]
mod ai_browser_embedded_security_windows;

#[cfg(target_os = "windows")]
mod probe {
    use super::ai_browser_embedded_policy::{self as policy, NavigationDecision};
    use super::ai_browser_embedded_security_windows::configure_webview_security;
    use serde_json::{json, Value};
    use std::{
        fs,
        path::{Path, PathBuf},
        sync::{mpsc, Arc, Mutex},
        thread,
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };
    use tao::{
        event::Event,
        event_loop::{ControlFlow, EventLoop},
        platform::run_return::EventLoopExtRunReturn,
        window::WindowBuilder,
    };
    use webview2_com::{
        CapturePreviewCompletedHandler, Microsoft::Web::WebView2::Win32::*,
        NavigationCompletedEventHandler, NavigationStartingEventHandler, ProcessFailedEventHandler,
    };
    use windows::{
        core::Interface,
        Win32::{
            Foundation::HGLOBAL,
            System::Com::{
                StructuredStorage::CreateStreamOnHGlobal, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET,
            },
        },
    };
    use wry::{WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

    type Result<T> = std::result::Result<T, &'static str>;
    const BASE_COMMIT: &str = "52785ca2a1c5412f2a5b9466a19275c5f39b2542";
    const SHELL: &str = "<!doctype html><meta charset=utf-8><title>DNMINH public WebView2 probe</title><style>body{margin:0;background:#f7f4ee;color:#1f5a43;font:16px system-ui}header{padding:20px;font-weight:600}small{font-weight:400;color:#6b655b}</style><header>DNMINH AI Workspace <small> · public ChatGPT observation · fresh profile · no login</small></header>";

    #[derive(Default, Clone)]
    struct Navigation {
        started: u32,
        completed: u32,
        latest_id: u64,
        origin: Option<String>,
        success: Option<bool>,
        web_error_status: Option<i32>,
        http_status: Option<i32>,
        process_failure_kind: Option<i32>,
        completed_at: Option<Instant>,
        blocked_navigations: u32,
    }

    fn sanitized_origin(value: &str) -> Option<String> {
        let parsed = url::Url::parse(value).ok()?;
        (parsed.scheme() == "https" && parsed.host_str().is_some())
            .then(|| parsed.origin().ascii_serialization())
    }

    fn pump(event_loop: &mut EventLoop<()>) {
        event_loop.run_return(|event, _, flow| {
            *flow = ControlFlow::Poll;
            if matches!(event, Event::MainEventsCleared) {
                *flow = ControlFlow::Exit;
            }
        });
        thread::sleep(Duration::from_millis(10));
    }

    fn settings(view: &WebView) -> Result<Value> {
        unsafe {
            let settings = view
                .webview()
                .Settings()
                .map_err(|_| "settings_unavailable")?;
            let mut messages = Default::default();
            let mut objects = Default::default();
            let mut devtools = Default::default();
            settings
                .IsWebMessageEnabled(&mut messages)
                .map_err(|_| "settings_unavailable")?;
            settings
                .AreHostObjectsAllowed(&mut objects)
                .map_err(|_| "settings_unavailable")?;
            settings
                .AreDevToolsEnabled(&mut devtools)
                .map_err(|_| "settings_unavailable")?;
            if messages.as_bool() || objects.as_bool() || devtools.as_bool() {
                return Err("native_security_not_enforced");
            }
            Ok(
                json!({"webMessagesEnabled":false,"hostObjectsAllowed":false,"devToolsEnabled":false,
                "additionalBrowserArguments":"","userAgentOverride":false,
                "nativeMessagePositiveControl":false,"javascriptEvaluation":false}),
            )
        }
    }

    fn capture(event_loop: &mut EventLoop<()>, view: &WebView, output: &Path) -> Result<()> {
        // Native CapturePreview copies pixels into COM memory. It does not read
        // DOM/HTML/text, issue page requests, or enable a renderer-to-native bridge.
        let stream = unsafe { CreateStreamOnHGlobal(HGLOBAL::default(), true) }
            .map_err(|_| "capture_stream_unavailable")?;
        let (tx, rx) = mpsc::channel();
        unsafe {
            view.webview()
                .CapturePreview(
                    COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                    &stream,
                    &CapturePreviewCompletedHandler::create(Box::new(move |result| {
                        let _ = tx.send(result.is_ok());
                        Ok(())
                    })),
                )
                .map_err(|_| "capture_preview_start_failed")?;
        }
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            match rx.try_recv() {
                Ok(true) => break,
                Ok(false) => return Err("capture_preview_failed"),
                Err(mpsc::TryRecvError::Disconnected) => {
                    return Err("capture_callback_disconnected")
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
            if Instant::now() >= deadline {
                return Err("capture_preview_timeout");
            }
            pump(event_loop);
        }
        unsafe {
            let mut stat = STATSTG::default();
            stream
                .Stat(&mut stat, STATFLAG_NONAME)
                .map_err(|_| "capture_size_unavailable")?;
            if stat.cbSize == 0 || stat.cbSize > 32 * 1024 * 1024 {
                return Err("capture_size_invalid");
            }
            stream
                .Seek(0, STREAM_SEEK_SET, None)
                .map_err(|_| "capture_seek_failed")?;
            let mut bytes = vec![0u8; stat.cbSize as usize];
            let mut read = 0;
            stream
                .Read(
                    bytes.as_mut_ptr().cast(),
                    bytes.len() as u32,
                    Some(&mut read),
                )
                .ok()
                .map_err(|_| "capture_read_failed")?;
            if read as usize != bytes.len() || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                return Err("capture_png_invalid");
            }
            fs::write(output, bytes).map_err(|_| "capture_write_failed")?;
        }
        Ok(())
    }

    fn observe(profile_root: &Path, image: &Path, report: &mut Value) -> Result<()> {
        let temp_root = std::env::temp_dir()
            .canonicalize()
            .map_err(|_| "temp_directory_unavailable")?;
        let profile_root = profile_root
            .canonicalize()
            .map_err(|_| "profile_directory_unavailable")?;
        if profile_root.parent() != Some(temp_root.as_path())
            || !profile_root
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("dnminh-public-chatgpt-"))
            || fs::read_dir(&profile_root)
                .map_err(|_| "profile_directory_unavailable")?
                .next()
                .is_some()
        {
            return Err("probe_requires_fresh_empty_temporary_profile");
        }
        report["freshEmptyProfileVerified"] = json!(true);
        report["engineVersion"] = json!(wry::webview_version().ok());
        let mut event_loop = EventLoop::new();
        let window = WindowBuilder::new()
            .with_title("DNMINH — public ChatGPT WebView2 observation")
            .with_inner_size(tao::dpi::LogicalSize::new(1152.0, 800.0))
            .build(&event_loop)
            .map_err(|_| "native_window_creation_failed")?;
        let mut shell_context = WebContext::new(Some(profile_root.join("shell")));
        let shell = WebViewBuilder::new_with_web_context(&mut shell_context)
            .with_additional_browser_args("")
            .with_devtools(false)
            .with_clipboard(false)
            .build(&window)
            .map_err(|_| "native_shell_creation_failed")?;
        configure_webview_security(&shell).map_err(|_| "native_shell_security_failed")?;
        shell
            .load_html(SHELL)
            .map_err(|_| "native_shell_load_failed")?;

        let state = Arc::new(Mutex::new(Navigation::default()));
        let navigation_state = state.clone();
        let mut child_context = WebContext::new(Some(profile_root.join("public-chatgpt")));
        let child = WebViewBuilder::new_with_web_context(&mut child_context)
            .with_additional_browser_args("")
            .with_visible(false)
            .with_focused(false)
            .with_background_color((255, 255, 255, 255))
            .with_devtools(false)
            .with_clipboard(false)
            .with_autoplay(false)
            .with_hotkeys_zoom(true)
            .with_bounds(wry::Rect {
                position: wry::dpi::LogicalPosition::new(16.0, 64.0).into(),
                size: wry::dpi::LogicalSize::new(1120.0, 720.0).into(),
            })
            .with_navigation_handler(move |uri| {
                let allowed = policy::navigation_decision(&uri) == NavigationDecision::Embedded
                    || uri == "about:blank";
                if !allowed {
                    if let Ok(mut state) = navigation_state.lock() {
                        state.blocked_navigations += 1;
                    }
                }
                allowed
            })
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
            .with_download_started_handler(|_, _| false)
            .build_as_child(&window)
            .map_err(|_| "native_child_creation_failed")?;
        configure_webview_security(&child).map_err(|_| "native_child_security_failed")?;
        report["nativeSettingsBeforeNavigation"] = settings(&child)?;

        let core = child.webview();
        unsafe {
            let mut token = 0;
            let starting = state.clone();
            core.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut uri = Default::default();
                        let mut id = 0;
                        args.Uri(&mut uri)?;
                        args.NavigationId(&mut id)?;
                        let origin = sanitized_origin(&webview2_com::take_pwstr(uri));
                        if let Ok(mut state) = starting.lock() {
                            state.started += 1;
                            state.latest_id = id;
                            state.origin = origin;
                            state.completed_at = None;
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )
            .map_err(|_| "navigation_observer_failed")?;
            let completed = state.clone();
            core.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                    if let (Some(sender), Some(args)) = (sender, args) {
                        let mut success = Default::default();
                        let mut error_status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                        let mut id = 0;
                        let mut source = Default::default();
                        args.IsSuccess(&mut success)?;
                        args.WebErrorStatus(&mut error_status)?;
                        args.NavigationId(&mut id)?;
                        sender.Source(&mut source)?;
                        let origin = sanitized_origin(&webview2_com::take_pwstr(source));
                        let http_status = args
                            .cast::<ICoreWebView2NavigationCompletedEventArgs2>()
                            .ok()
                            .and_then(|args| {
                                let mut status = 0;
                                args.HttpStatusCode(&mut status).ok().map(|_| status)
                            });
                        if let Ok(mut state) = completed.lock() {
                            state.completed += 1;
                            if state.latest_id == id {
                                state.origin = origin;
                                state.success = Some(success.as_bool());
                                state.web_error_status = Some(error_status.0);
                                state.http_status = http_status;
                                state.completed_at = Some(Instant::now());
                            }
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )
            .map_err(|_| "navigation_observer_failed")?;
            let failed = state.clone();
            core.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                        args.ProcessFailedKind(&mut kind)?;
                        if let Ok(mut state) = failed.lock() {
                            state.process_failure_kind = Some(kind.0);
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )
            .map_err(|_| "process_observer_failed")?;
        }
        child
            .set_visible(true)
            .map_err(|_| "native_child_show_failed")?;
        report["nativeChildShown"] = json!(true);
        let started = Instant::now();
        child
            .load_url(policy::CHATGPT_HOME)
            .map_err(|_| "public_navigation_start_failed")?;
        let deadline = Instant::now() + Duration::from_secs(90);
        let mut timeout = false;
        loop {
            pump(&mut event_loop);
            let snapshot = state
                .lock()
                .map_err(|_| "navigation_state_unavailable")?
                .clone();
            if snapshot
                .completed_at
                .is_some_and(|at| at.elapsed() >= Duration::from_secs(12))
            {
                break;
            }
            if Instant::now() >= deadline {
                timeout = true;
                break;
            }
        }
        let snapshot = state
            .lock()
            .map_err(|_| "navigation_state_unavailable")?
            .clone();
        report["navigation"] = json!({"currentOrigin":snapshot.origin,
            "startedCount":snapshot.started,"completedCount":snapshot.completed,
            "lastCompletedSuccess":snapshot.success,"lastWebErrorStatus":snapshot.web_error_status,
            "lastHttpStatus":snapshot.http_status,"processFailureKind":snapshot.process_failure_kind,
            "blockedNavigationCount":snapshot.blocked_navigations,"observationTimedOut":timeout,
            "observationDurationMs":started.elapsed().as_millis(),"settleAfterCompletionSeconds":12});
        report["nativeSettingsAfterObservation"] = settings(&child)?;
        match capture(&mut event_loop, &child, image) {
            Ok(()) => {
                report["capture"] = json!({"captured":true,"format":"png","method":"native CapturePreview",
                "file":"chatgpt-native-public.png","requiresVisualReview":true})
            }
            Err(stage) => {
                report["capture"] = json!({"captured":false,"failureStage":stage});
                return Err(stage);
            }
        }
        drop(child);
        drop(shell);
        for _ in 0..30 {
            pump(&mut event_loop);
        }
        Ok(())
    }

    pub fn run() -> i32 {
        let args: Vec<String> = std::env::args().collect();
        let arg = |key: &str| -> Option<PathBuf> {
            args.iter()
                .position(|value| value == key)
                .and_then(|index| args.get(index + 1))
                .map(PathBuf::from)
        };
        let (Some(profile), Some(report_path), Some(image_path)) = (
            arg("--profile-root"),
            arg("--report-path"),
            arg("--image-path"),
        ) else {
            eprintln!("public_probe_arguments_missing");
            return 1;
        };
        let mut report = json!({"probe":"passive public ChatGPT in native WebView2",
            "sourceBaseCommit":BASE_COMMIT,"requestedOrigin":"https://chatgpt.com",
            "observedAtUnixMs":SystemTime::now().duration_since(UNIX_EPOCH).ok().map(|value| value.as_millis()),
            "freshEmptyProfileVerified":false,"nativeChildShown":false,
            "nativeParentAndChild":true,"probeExtraRestrictions":{"popupsDenied":true,"downloadsDenied":true},
            "capture":{"captured":false},"visualClassification":"pending_human_review",
            "acceptance":{"authenticatedChatVerified":false,"loginVerified":false,
                "sessionPersistenceVerified":false,"performanceBenchmark":false},
            "limits":["Public website only; no account or chat interaction",
                "A challenge, login page, network error or blank page is a valid observation, not a pass for ChatGPT chat",
                "No DOM, HTML, text, cookies, tokens or response bodies are read",
                "No messaging positive control, UA override, challenge bypass or disabled browser security",
                "This binary observes raw WRY parent+child with production security and policy, not the complete app"]});
        let outcome = observe(&profile, &image_path, &mut report);
        report["probeCompleted"] = json!(outcome.is_ok());
        if let Err(stage) = outcome {
            report["failureStage"] = json!(stage);
        }
        let written = serde_json::to_vec_pretty(&report)
            .ok()
            .and_then(|bytes| fs::write(&report_path, bytes).ok())
            .is_some();
        if !written {
            eprintln!("public_probe_report_write_failed");
            return 1;
        }
        println!(
            "{}",
            json!({"probeCompleted":outcome.is_ok(),"reportWritten":true,
            "captured":report["capture"]["captured"],"authenticatedChatVerified":false})
        );
        if outcome.is_ok() {
            0
        } else {
            1
        }
    }
}

#[cfg(target_os = "windows")]
fn main() {
    std::process::exit(probe::run());
}

#[cfg(not(target_os = "windows"))]
fn main() {
    eprintln!("This public native probe requires Windows and WebView2; it does not silently pass elsewhere.");
    std::process::exit(1);
}
