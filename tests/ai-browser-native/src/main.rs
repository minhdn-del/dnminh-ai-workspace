//! Real WebView2 controller smoke test. Only a disposable loopback fixture is
//! used; this binary is never bundled with the product and has no Tauri bridge.
//! It exercises WRY + the production native security helper, not ChatGPT login
//! and not the entire Tauri command/session manager.
#[cfg(target_os = "windows")]
mod dispatcher;
#[cfg(target_os = "windows")]
#[path = "../../../src-tauri/src/modules/ai_browser_embedded_policy.rs"]
mod ai_browser_embedded_policy;
#[cfg(target_os = "windows")]
#[path = "../../../src-tauri/src/modules/ai_browser_embedded_security_windows.rs"]
mod ai_browser_embedded_security_windows;

#[cfg(target_os = "windows")]
mod smoke {
    use serde_json::{json, Value};
    use std::{path::PathBuf, sync::{mpsc, Arc, atomic::{AtomicUsize, Ordering}}, thread, time::{Duration, Instant}};
    use tao::{event::Event, event_loop::{ControlFlow, EventLoop},
        platform::run_return::EventLoopExtRunReturn, window::{Window, WindowBuilder}};
    use wry::{WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};
    use super::ai_browser_embedded_security_windows::{
        configure_webview_security, open_profile_downloads, profile_download_folder,
    };

    type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

    fn pump(event_loop: &mut EventLoop<()>) {
        event_loop.run_return(|event, _, flow| {
            *flow = ControlFlow::Poll;
            if matches!(event, Event::MainEventsCleared) { *flow = ControlFlow::Exit; }
        });
        thread::sleep(Duration::from_millis(8));
    }

    fn eval(event_loop: &mut EventLoop<()>, view: &WebView, script: &str) -> Result<Value> {
        let (tx, rx) = mpsc::channel();
        view.evaluate_script_with_callback(script, move |value| { let _ = tx.send(value); })?;
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            match rx.try_recv() {
                Ok(value) => return Ok(serde_json::from_str(&value)?),
                Err(mpsc::TryRecvError::Disconnected) => return Err("evaluation callback disconnected".into()),
                Err(mpsc::TryRecvError::Empty) => {},
            }
            if Instant::now() > deadline { return Err("native fixture evaluation timed out".into()); }
            pump(event_loop);
        }
    }

    fn ready(event_loop: &mut EventLoop<()>, view: &WebView) -> Result<()> {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if eval(event_loop, view, "document.readyState === 'complete' && !!document.querySelector('#draft')")? == true {
                return Ok(());
            }
            if Instant::now() > deadline { return Err("native fixture page did not load".into()); }
            pump(event_loop);
        }
    }

    fn rect(width: f64) -> wry::Rect {
        wry::Rect { position: wry::dpi::LogicalPosition::new(16.0, 16.0).into(),
            size: wry::dpi::LogicalSize::new(width, 420.0).into() }
    }

    fn create(window: &Window, context: &mut WebContext, url: &str, child: bool) -> Result<WebView> {
        let origin = url::Url::parse(url)?.origin();
        let builder = WebViewBuilder::new_with_web_context(context)
            // Override WRY .54's default arguments which disable SmartScreen.
            .with_additional_browser_args("")
            .with_visible(false)
            .with_devtools(false)
            .with_clipboard(false)
            .with_navigation_handler(move |next| url::Url::parse(&next)
                .is_ok_and(|value| value.origin() == origin))
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny);
        let view = if child { builder.with_bounds(rect(600.0)).build_as_child(window)? }
            else { builder.build(window)? };
        // Match production: harden before the first remote document navigates.
        configure_webview_security(&view)?;
        view.load_url(url)?;
        Ok(view)
    }

    fn verify_security(event_loop: &mut EventLoop<()>, view: &WebView) -> Result<()> {
        let core = view.webview();
        let settings = unsafe { core.Settings()? };
        unsafe {
            let mut messaging = Default::default();
            let mut objects = Default::default();
            settings.IsWebMessageEnabled(&mut messaging)?;
            settings.AreHostObjectsAllowed(&mut objects)?;
            assert!(!messaging.as_bool(), "web messages must be disabled");
            assert!(!objects.as_bool(), "host objects must be disabled");
        }
        assert_eq!(eval(event_loop, view, "typeof window.__TAURI_INTERNALS__ === 'undefined' && typeof window.__TAURI__ === 'undefined'")?, true);
        // WRY 0.54 always injects an inert window.ipc shim, even without an IPC
        // handler. Runtime versions differ in JS exception behavior when messaging
        // is disabled. Measure delivery at the actual native boundary instead.
        // This observer exists ONLY in the disposable test binary, never the app.
        let delivered = Arc::new(AtomicUsize::new(0));
        let receiver = Arc::clone(&delivered);
        let mut token = 0;
        unsafe {
            core.add_WebMessageReceived(
                &webview2_com::WebMessageReceivedEventHandler::create(Box::new(move |_, _| {
                    receiver.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                })), &mut token)?;
        }
        let reload_fixture = |event_loop: &mut EventLoop<()>| -> Result<()> {
            let previous = eval(event_loop, view, "window.fixtureBootId")?;
            view.load_url(&view.url()?)?;
            let deadline = Instant::now() + Duration::from_secs(30);
            loop {
                let id = eval(event_loop, view, "document.readyState === 'complete' && document.querySelector('#draft') ? window.fixtureBootId : null")?;
                if id.is_string() && id != previous { return Ok(()); }
                if Instant::now() > deadline { return Err("fixture reload did not complete".into()); }
            }
        };
        // Positive control proves the native listener/pump can observe a message.
        // Reload also covers runtimes applying a setting at document navigation.
        unsafe { settings.SetIsWebMessageEnabled(true)?; }
        reload_fixture(event_loop)?;
        eval(event_loop, view, "window.chrome.webview.postMessage('dnminh-fixture-positive-control'); true")?;
        let deadline = Instant::now() + Duration::from_secs(10);
        while delivered.load(Ordering::SeqCst) == 0 {
            if Instant::now() > deadline { return Err("native message positive control failed".into()); }
            pump(event_loop);
        }
        unsafe { settings.SetIsWebMessageEnabled(false)?; }
        reload_fixture(event_loop)?;
        let before = delivered.load(Ordering::SeqCst);
        eval(event_loop, view, "(() => { try { window.ipc.postMessage('dnminh-fixture-blocked-ipc'); } catch {} try { window.chrome.webview.postMessage('dnminh-fixture-blocked-core'); } catch {} return true; })()")?;
        let deadline = Instant::now() + Duration::from_millis(750);
        while Instant::now() < deadline { pump(event_loop); }
        assert_eq!(delivered.load(Ordering::SeqCst), before, "disabled web messages must never reach the native receiver");
        unsafe { core.remove_WebMessageReceived(token)?; }
        // Geolocation waits for document visibility before requesting permission:
        // https://www.w3.org/TR/geolocation/#request-a-position
        // Hidden controllers would leave the callback pending without exercising
        // the production native permission handler at all.
        view.set_visible(true)?;
        view.focus()?;
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if eval(event_loop, view, "document.visibilityState === 'visible'")? == true { break; }
            if Instant::now() > deadline { return Err("permission fixture did not become visible".into()); }
        }
        eval(event_loop, view, "window.fixtureGeo = null; navigator.geolocation.getCurrentPosition(() => { window.fixtureGeo = 'allowed'; }, e => { window.fixtureGeo = e.code; }); true")?;
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let value = eval(event_loop, view, "window.fixtureGeo")?;
            if !value.is_null() { assert_eq!(value, 1, "untrusted origin geolocation must be denied"); break; }
            if Instant::now() > deadline { return Err("permission policy did not deny fixture geolocation".into()); }
        }
        view.set_visible(false)?;
        Ok(())
    }

    fn assert_profile(event_loop: &mut EventLoop<()>, view: &WebView, expected: &str) -> Result<()> {
        assert_eq!(eval(event_loop, view, "localStorage.getItem('dnminh-fixture-profile')")?, expected);
        let script = format!("document.cookie.split('; ').includes('dnminh_fixture_profile={expected}')");
        assert_eq!(eval(event_loop, view, &script)?, true, "fixture cookie isolation/persistence");
        Ok(())
    }

    pub fn run() -> Result<()> {
        let args: Vec<String> = std::env::args().collect();
        let arg = |key: &str| -> Result<String> { args.iter().position(|v| v == key)
            .and_then(|index| args.get(index + 1)).cloned().ok_or_else(|| format!("missing {key}").into()) };
        let url = arg("--fixture-url")?;
        let parsed = url::Url::parse(&url)?;
        if parsed.scheme() != "http" || parsed.host_str() != Some("127.0.0.1") {
            return Err("smoke test accepts only its disposable loopback fixture".into());
        }
        let root = PathBuf::from(arg("--profile-root")?);
        let phase = arg("--phase")?;
        if !matches!(phase.as_str(), "seed" | "restore") { return Err("invalid smoke phase".into()); }
        let mut event_loop = EventLoop::new();
        let window = WindowBuilder::new().with_title("DNMINH native fixture — no accounts")
            .with_inner_size(tao::dpi::LogicalSize::new(720.0, 500.0)).build(&event_loop)?;
        // A parent WRY renderer matches the native hierarchy used by Tauri.
        // Its resize subclass must survive the destruction of a child renderer.
        let mut context_shell = WebContext::new(Some(root.join("fixture-shell")));
        let shell = create(&window, &mut context_shell, &url, false)?;
        shell.set_visible(true)?;
        ready(&mut event_loop, &shell)?;
        let mut context_a = WebContext::new(Some(root.join("fixture-a")));
        let mut context_b = WebContext::new(Some(root.join("fixture-b")));
        let mut view_a = Some(create(&window, &mut context_a, &url, true)?);
        let view_b = create(&window, &mut context_b, &url, true)?;
        ready(&mut event_loop, view_a.as_ref().unwrap())?;
        ready(&mut event_loop, &view_b)?;
        verify_security(&mut event_loop, view_a.as_ref().unwrap())?;
        verify_security(&mut event_loop, &view_b)?;
        let mut timings: Vec<f64> = Vec::new();
        if phase == "seed" {
            for (view, name) in [(view_a.as_ref().unwrap(), "a"), (&view_b, "b")] {
                assert_eq!(eval(&mut event_loop, view, "localStorage.getItem('dnminh-fixture-profile')")?, Value::Null);
                eval(&mut event_loop, view, &format!("localStorage.setItem('dnminh-fixture-profile', '{name}'); document.cookie = 'dnminh_fixture_profile={name}; Path=/; Max-Age=3600; SameSite=Lax'; document.querySelector('#draft').value = 'draft-{name}'; true"))?;
            }
            let a = view_a.as_ref().unwrap();
            let boot_a = eval(&mut event_loop, a, "window.fixtureBootId")?;
            let boot_b = eval(&mut event_loop, &view_b, "window.fixtureBootId")?;
            // These call the same native helpers as the toolbar. Runtime
            // execution requires Windows; a cross-check only verifies types.
            let download_folder = profile_download_folder(a)?;
            assert!(PathBuf::from(download_folder).is_absolute());
            a.set_visible(true)?;
            open_profile_downloads(a)?;
            assert_eq!(eval(&mut event_loop, a, "window.fixtureBootId")?, boot_a);
            assert_eq!(eval(&mut event_loop, a, "document.querySelector('#draft').value")?, "draft-a");
            for _ in 0..30 {
                let start = Instant::now();
                a.set_visible(false)?;
                view_b.set_visible(true)?;
                view_b.focus()?;
                timings.push(start.elapsed().as_secs_f64() * 1000.0);
                assert_eq!(eval(&mut event_loop, &view_b, "document.querySelector('#draft').value")?, "draft-b");
                let start = Instant::now();
                view_b.set_visible(false)?;
                a.set_visible(true)?;
                a.focus()?;
                timings.push(start.elapsed().as_secs_f64() * 1000.0);
                assert_eq!(eval(&mut event_loop, a, "document.querySelector('#draft').value")?, "draft-a");
            }
            assert_eq!(eval(&mut event_loop, a, "window.fixtureBootId")?, boot_a, "warm switching must not navigate A");
            assert_eq!(eval(&mut event_loop, &view_b, "window.fixtureBootId")?, boot_b, "warm switching must not navigate B");
            assert_profile(&mut event_loop, a, "a")?;
            assert_profile(&mut event_loop, &view_b, "b")?;
            a.set_bounds(rect(660.0))?;
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                if eval(&mut event_loop, a, "Math.abs(innerWidth - 660) <= 2")? == true { break; }
                if Instant::now() > deadline { return Err("native child bounds did not resize the renderer".into()); }
            }
            drop(view_a.take());
            for _ in 0..30 { pump(&mut event_loop); }
            window.set_inner_size(tao::dpi::LogicalSize::new(780.0, 540.0));
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                if eval(&mut event_loop, &shell, "Math.abs(innerWidth - 780) <= 2")? == true { break; }
                if Instant::now() > deadline { return Err("releasing a child broke the parent shell resize subclass".into()); }
            }
            view_a = Some(create(&window, &mut context_a, &url, true)?);
            ready(&mut event_loop, view_a.as_ref().unwrap())?;
            assert_profile(&mut event_loop, view_a.as_ref().unwrap(), "a")?;
            assert_profile(&mut event_loop, &view_b, "b")?;
            assert_ne!(eval(&mut event_loop, view_a.as_ref().unwrap(), "window.fixtureBootId")?, boot_a, "explicit release creates a fresh renderer");
        } else {
            assert_profile(&mut event_loop, view_a.as_ref().unwrap(), "a")?;
            assert_profile(&mut event_loop, &view_b, "b")?;
        }
        timings.sort_by(|a, b| a.total_cmp(b));
        let quantile = |p: f64| -> Option<f64> { (!timings.is_empty()).then(|| timings[((timings.len() as f64 * p).ceil() as usize).saturating_sub(1)]) };
        let report = json!({
            "phase": phase, "engine": "WRY 0.54.4 / installed WebView2", "fixtureOnly": true,
            "checks": { "separateUserDataFolders": true, "localStorageIsolation": true,
                "fixtureCookieIsolation": true, "webMessagesDisabled": true,
                "nativeMessageDeliveryBlockedWithPositiveControl": true,
                "hostObjectsDisabled": true, "noTauriBridge": true,
                "untrustedPermissionDenied": true, "appRestartPersistence": phase == "restore",
                "warmDraftAndDocumentPreserved": phase == "seed", "nativeResize": phase == "seed",
                "parentResizeAfterChildRelease": phase == "seed",
                "explicitReleaseRetainsStorage": phase == "seed" },
            "controllerDispatchOnly": { "samples": timings.len(), "p50Ms": quantile(0.5), "p95Ms": quantile(0.95),
                "notChatGptOrInteractiveLatency": true },
            "limits": ["No real ChatGPT login or content", "Not the complete Tauri session manager", "No browser baseline or multi-DPI hardware test"]
        });
        drop(view_a);
        drop(view_b);
        drop(shell);
        for _ in 0..60 { pump(&mut event_loop); }
        println!("{}", serde_json::to_string(&report)?);
        Ok(())
    }
}

#[cfg(target_os = "windows")]
fn main() {
    if std::env::args().any(|arg| arg == "--dispatcher-regression") {
        if let Err(error) = dispatcher::run() {
            eprintln!("Native dispatcher regression failed: {error}");
            std::process::exit(1);
        }
        return;
    }
    if let Err(error) = smoke::run() { eprintln!("Native smoke failed: {error}"); std::process::exit(1); }
}

#[cfg(not(target_os = "windows"))]
fn main() {
    eprintln!("This native smoke test requires Windows with WebView2; it is not a mock.");
    std::process::exit(1);
}

