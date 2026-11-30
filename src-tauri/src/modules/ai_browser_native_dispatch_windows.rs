//! Defer synchronous WRY construction until the enclosing Tao callback returns.
//!
//! Tao 0.34 buffers user events while its event handler is on the stack. Building
//! WRY inside a Tauri `run_on_main_thread` task therefore starves other Tauri
//! tasks, even though WRY pumps Win32 messages while awaiting WebView2. This
//! message-only window runs construction outside that callback, on the SAME GUI
//! thread, so the nested pump can deliver shell events and cancellation normally.
//!
//! Only trusted in-process closures are queued. Message parameters are opaque
//! integer keys, never pointers or commands; unknown/replayed keys do nothing.
use std::cell::RefCell;
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use windows::core::w;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, PostMessageW, RegisterClassW, HWND_MESSAGE, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_APP, WM_NCDESTROY, WNDCLASSW,
};

const TASK_MESSAGE: u32 = WM_APP + 0x3D1;
type Task = Box<dyn FnOnce() + 'static>;

#[derive(Default)]
struct Dispatcher {
    window: Option<HWND>,
    next_key: usize,
    tasks: HashMap<usize, Task>,
}

thread_local! {
    static DISPATCHER: RefCell<Dispatcher> = RefCell::new(Dispatcher::default());
}

fn dispatch_error() -> String {
    "AI_BROWSER_EMBEDDED_NATIVE: Could not schedule the native browser.".into()
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    key: WPARAM,
    payload: LPARAM,
) -> LRESULT {
    // No Rust panic may unwind through a Win32 callback. An unwound task drops
    // its response sender; the awaiting command receives a normal native error.
    let handled = catch_unwind(AssertUnwindSafe(|| {
        if message == TASK_MESSAGE {
            let task = DISPATCHER.with(|state| {
                let mut state = state.borrow_mut();
                (state.window == Some(window) && payload.0 == 0)
                    .then(|| state.tasks.remove(&key.0))
                    .flatten()
            });
            // A task may pump messages recursively. End the RefCell borrow
            // before running OR dropping any captured native state.
            if let Some(task) = task {
                task();
            }
            true
        } else if message == WM_NCDESTROY {
            let discarded = DISPATCHER.with(|state| {
                let mut state = state.borrow_mut();
                if state.window == Some(window) {
                    state.window = None;
                    std::mem::take(&mut state.tasks)
                } else {
                    HashMap::new()
                }
            });
            drop(discarded);
            false
        } else {
            false
        }
    }));
    match handled {
        Ok(false) => DefWindowProcW(window, message, key, payload),
        Ok(true) | Err(_) => LRESULT(0),
    }
}

fn window() -> Result<HWND, String> {
    if let Some(window) = DISPATCHER.with(|state| state.borrow().window) {
        return Ok(window);
    }
    // This function is called only on the application's GUI thread, never from
    // a WebView2 callback that is still waiting for this newly queued task.
    unsafe {
        let instance = HINSTANCE(GetModuleHandleW(None).map_err(|_| dispatch_error())?.0);
        let class = w!("DNMINH.EmbeddedBrowser.NativeConstruction.1");
        let definition = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class,
            ..Default::default()
        };
        // The process retains one class and one tiny message window. If the
        // window was destroyed, the registered class remains reusable.
        RegisterClassW(&definition);
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            w!(""),
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            None,
            instance,
            None,
        )
        .map_err(|_| dispatch_error())?;
        DISPATCHER.with(|state| state.borrow_mut().window = Some(window));
        Ok(window)
    }
}

/// Call on the GUI thread. PostMessage always defers the closure; it never runs
/// inline while a Tao/WebView2 event handler is still active.
pub fn post(task: impl FnOnce() + 'static) -> Result<(), String> {
    let window = window()?;
    let key = DISPATCHER.with(|state| {
        let mut state = state.borrow_mut();
        state.next_key = state.next_key.checked_add(1).ok_or_else(dispatch_error)?;
        let key = state.next_key;
        state.tasks.insert(key, Box::new(task));
        Ok::<_, String>(key)
    })?;
    if unsafe { PostMessageW(window, TASK_MESSAGE, WPARAM(key), LPARAM(0)) }.is_err() {
        let discarded = DISPATCHER.with(|state| state.borrow_mut().tasks.remove(&key));
        drop(discarded);
        return Err(dispatch_error());
    }
    Ok(())
}

/// Discard queued construction when the owning main shell is destroyed. An
/// already running construction is invalidated by the host's request revision.
/// Keeping the dispatcher alive allows a later shell recreation without a stale
/// HWND or pointers to removed tasks; old posted keys are harmless.
pub fn cancel_pending() {
    let discarded = DISPATCHER.with(|state| std::mem::take(&mut state.borrow_mut().tasks));
    drop(discarded);
}
