//! Regression for the precise Tao -> WRY nested-pump starvation boundary used
//! by Tauri run_on_main_thread. It uses the production dispatcher, the locked
//! Tao event loop and WebView2's real wait_with_pump, never a mocked executor.
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use tao::event::Event;
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::run_return::EventLoopExtRunReturn;

#[path = "../../../src-tauri/src/modules/ai_browser_native_dispatch_windows.rs"]
mod dispatch;

#[derive(Debug)]
enum ProbeEvent {
    Legacy,
    Deferred,
    Pulse(Arc<AtomicBool>),
    Finished,
}

/// Post a Tao task, then a completion message, in that FIFO order on the same
/// GUI thread. The completion runs in the native window even when Tao buffers
/// its task. There are no sleeps or timing thresholds in either assertion.
fn pulse_during_native_wait(proxy: &EventLoopProxy<ProbeEvent>) -> Result<bool, String> {
    let observed = Arc::new(AtomicBool::new(false));
    proxy
        .send_event(ProbeEvent::Pulse(observed.clone()))
        .map_err(|_| "event loop closed")?;
    let (complete, waiting) = mpsc::channel();
    dispatch::post(move || {
        let _ = complete.send(());
    })?;
    webview2_com::wait_with_pump(waiting).map_err(|_| "native message pump failed")?;
    Ok(observed.load(Ordering::SeqCst))
}

pub fn run() -> Result<(), String> {
    let mut event_loop = EventLoopBuilder::<ProbeEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let result = Rc::new(RefCell::new(Ok(())));
    let checks = Rc::new(RefCell::new([false; 3]));
    let state = result.clone();
    let completed = checks.clone();
    proxy
        .send_event(ProbeEvent::Legacy)
        .map_err(|_| "event loop closed")?;
    event_loop.run_return(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(ProbeEvent::Legacy) => {
                // Negative control reproduces the old production placement:
                // synchronous WRY waits inside the Tao callback used by Tauri.
                match pulse_during_native_wait(&proxy) {
                    Ok(false) => completed.borrow_mut()[0] = true,
                    Ok(true) => {
                        *state.borrow_mut() =
                            Err("legacy negative control did not reproduce Tao buffering".into())
                    }
                    Err(error) => *state.borrow_mut() = Err(error),
                }
                let _ = proxy.send_event(ProbeEvent::Deferred);
            }
            Event::UserEvent(ProbeEvent::Deferred) => {
                let (proxy, state, completed) = (proxy.clone(), state.clone(), completed.clone());
                let posted = dispatch::post(move || {
                    // The enclosing Tao callback has returned before this job
                    // begins. The real nested pump must deliver the Tao pulse.
                    match pulse_during_native_wait(&proxy) {
                        Ok(true) => completed.borrow_mut()[1] = true,
                        Ok(false) => {
                            *state.borrow_mut() =
                                Err("native construction still starved the Tao callback".into())
                        }
                        Err(error) => *state.borrow_mut() = Err(error),
                    }
                    let cancelled_ran = Arc::new(AtomicBool::new(false));
                    let cancelled_task = cancelled_ran.clone();
                    let posted = dispatch::post(move || {
                        cancelled_task.store(true, Ordering::SeqCst);
                    });
                    dispatch::cancel_pending();
                    // Processing a stale message key cannot run the cancelled
                    // closure. A subsequent job still runs after shell teardown.
                    let final_proxy = proxy.clone();
                    let final_state = state.clone();
                    let final_checks = completed.clone();
                    let posted_final = dispatch::post(move || {
                        if !cancelled_ran.load(Ordering::SeqCst) {
                            final_checks.borrow_mut()[2] = true;
                        } else {
                            *final_state.borrow_mut() =
                                Err("cancelled native construction executed".into());
                        }
                        let _ = final_proxy.send_event(ProbeEvent::Finished);
                    });
                    if posted.is_err() || posted_final.is_err() {
                        *state.borrow_mut() =
                            Err("native cancellation probe could not post".into());
                        let _ = proxy.send_event(ProbeEvent::Finished);
                    }
                });
                if posted.is_err() {
                    *flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(ProbeEvent::Pulse(observed)) => {
                observed.store(true, Ordering::SeqCst);
            }
            Event::UserEvent(ProbeEvent::Finished) => {
                *flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
    result.borrow().clone()?;
    if checks.borrow().iter().any(|passed| !passed) {
        return Err("native dispatcher regression did not complete every check".into());
    }
    println!(
        "{}",
        serde_json::json!({
            "kind": "production native dispatcher with locked Tao and WebView2 message pump",
            "checks": {
                "legacyTaoTaskStarvationReproduced": true,
                "taoTaskDeliveredDuringDeferredNativeWait": true,
                "cancelledTaskDiscardedAndDispatcherReusable": true
            },
            "limits": ["Not a live ChatGPT latency measurement", "Not a complete authenticated application acceptance test"]
        })
    );
    Ok(())
}
