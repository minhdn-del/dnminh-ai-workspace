//! Native downloads stay in the originating WebView2 profile. The shell sees
//! bounded metadata, never a signed URL, response body, cookie or access token.
use super::{native_error, on_main};
use crate::modules::ai_browser_downloads::{
    DownloadHistory, DownloadState, EmbeddedDownload, EmbeddedDownloads, MAX_TRACKED_DOWNLOADS,
};
use crate::modules::ai_browser_embedded_policy as policy;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tauri_plugin_opener::OpenerExt;
use webview2_com::{
    BytesReceivedChangedEventHandler, DownloadStartingEventHandler,
    Microsoft::Web::WebView2::Win32::*, StateChangedEventHandler,
};
use windows_core::{HSTRING, Interface};
use wry::{WebView, WebViewExtWindows};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(500);

struct Operation {
    native: ICoreWebView2DownloadOperation,
    profile_id: String,
    progress_token: i64,
    state_token: i64,
    last_emit: Instant,
}
impl Drop for Operation {
    fn drop(&mut self) {
        // Handlers never capture the COM object, preventing an event-handler
        // reference cycle. Disconnect them when the operation really finishes.
        unsafe {
            let _ = self.native.remove_BytesReceivedChanged(self.progress_token);
            let _ = self.native.remove_StateChanged(self.state_token);
        }
    }
}

#[derive(Default)]
struct Downloads {
    history: DownloadHistory,
    active: HashMap<String, Operation>,
    directory: Option<String>,
    revision: u64,
}
thread_local! { static DOWNLOADS: RefCell<Downloads> = RefCell::new(Downloads::default()); }

fn default_directory() -> Option<PathBuf> {
    dirs::download_dir().map(|path| path.join("DNMINH AI Workspace"))
}

fn emit(app: &AppHandle, item: &EmbeddedDownload) {
    let _ = app.emit_to("main", "ai-browser:download", item);
}

fn snapshot(
    operation: &ICoreWebView2DownloadOperation,
    id: &str,
    previous: &EmbeddedDownload,
) -> Result<EmbeddedDownload, windows_core::Error> {
    unsafe {
        let mut state = COREWEBVIEW2_DOWNLOAD_STATE::default();
        operation.State(&mut state)?;
        let mut received = 0;
        operation.BytesReceived(&mut received)?;
        let mut total = 0;
        operation.TotalBytesToReceive(&mut total)?;
        let mut resume = Default::default();
        operation.CanResume(&mut resume)?;
        let mut result_path = Default::default();
        operation.ResultFilePath(&mut result_path)?;
        let result_path = PathBuf::from(webview2_com::take_pwstr(result_path));
        let path = result_path.is_absolute().then(|| result_path.to_string_lossy().into_owned());
        let file_name = result_path.file_name().map(|name| name.to_string_lossy().chars().take(240).collect())
            .unwrap_or_else(|| previous.file_name.clone());
        let (state, reason) = if state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
            (DownloadState::Completed, None)
        } else if state == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED {
            let mut reason = COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON::default();
            operation.InterruptReason(&mut reason)?;
            if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED && !resume.as_bool() {
                (DownloadState::Cancelled, None)
            } else {
                // A numeric engine code is useful without leaking response URLs.
                (DownloadState::Interrupted, Some(format!("native:{}", reason.0)))
            }
        } else {
            (DownloadState::Downloading, None)
        };
        Ok(EmbeddedDownload {
            id: id.into(), file_name, path, state, received_bytes: received.max(0) as u64,
            total_bytes: (total > 0).then_some(total as u64),
            can_resume: state == DownloadState::Interrupted && resume.as_bool(), reason,
            ..previous.clone()
        })
    }
}

fn update(app: &AppHandle, id: &str, native: &ICoreWebView2DownloadOperation, force: bool) {
    let previous = DOWNLOADS.with(|cell| {
        let mut downloads = cell.borrow_mut();
        let operation = downloads.active.get_mut(id)?;
        if !force && operation.last_emit.elapsed() < PROGRESS_INTERVAL { return None; }
        operation.last_emit = Instant::now();
        downloads.history.get(id).cloned()
    });
    let Some(previous) = previous else { return; };
    let Ok(mut item) = snapshot(native, id, &previous) else { return; };
    let retired = DOWNLOADS.with(|cell| {
        let mut downloads = cell.borrow_mut();
        downloads.revision += 1;
        item.revision = downloads.revision;
        downloads.history.upsert(item.clone());
        if !item.retained_operation() { downloads.active.remove(id) } else { None }
    });
    emit(app, &item);
    // COM teardown may reenter callbacks; no RefCell borrow is held here.
    drop(retired);
}

pub fn attach(view: &WebView, app: &AppHandle, profile_id: &str) -> Result<(), String> {
    unsafe {
        let core = view.webview();
        // WebView2 creates this directory when needed and preserves Save As,
        // safe-browsing checks and collision handling. Do not rewrite filenames.
        if let Ok(core13) = core.cast::<ICoreWebView2_13>() {
            if let Ok(profile) = core13.Profile() {
                if let Some(directory) = default_directory() {
                    let _ = profile.SetDefaultDownloadFolderPath(&HSTRING::from(directory.as_os_str()));
                }
                let mut actual = Default::default();
                if profile.DefaultDownloadFolderPath(&mut actual).is_ok() {
                    let actual = webview2_com::take_pwstr(actual);
                    let changed = DOWNLOADS.with(|cell| {
                        let mut downloads = cell.borrow_mut();
                        if downloads.directory.as_ref() == Some(&actual) { return false; }
                        downloads.directory = Some(actual);
                        downloads.revision += 1;
                        true
                    });
                    // The first profile may finish configuring after the shell's
                    // initial snapshot. Refresh metadata without exposing URLs.
                    if changed { let _ = app.emit_to("main", "ai-browser:download-directory", ()); }
                }
            }
        }
        let download_core: ICoreWebView2_4 = core.cast().map_err(|_| native_error())?;
        let app = app.clone();
        let profile_id = profile_id.to_string();
        let mut token = 0;
        download_core.add_DownloadStarting(
            &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()); };
                let native = args.DownloadOperation()?;
                let mut uri = Default::default();
                native.Uri(&mut uri)?;
                let allowed = policy::download_allowed(&webview2_com::take_pwstr(uri));
                let busy = DOWNLOADS.with(|cell| cell.borrow().active.len() >= MAX_TRACKED_DOWNLOADS);
                let id = uuid::Uuid::new_v4().to_string();
                let previous = EmbeddedDownload {
                    id: id.clone(), profile_id: profile_id.clone(), file_name: String::new(), path: None,
                    state: DownloadState::Downloading, received_bytes: 0, total_bytes: None,
                    can_resume: false, reason: None, started_at: chrono::Utc::now().timestamp(), revision: 0,
                };
                let mut item = snapshot(&native, &id, &previous)?;
                if !allowed || busy {
                    args.SetCancel(true)?;
                    item.state = DownloadState::Blocked;
                    item.path = None;
                    item.can_resume = false;
                    item.reason = Some(if busy { "limit" } else { "source" }.into());
                    DOWNLOADS.with(|cell| {
                        let mut downloads = cell.borrow_mut();
                        downloads.revision += 1;
                        item.revision = downloads.revision;
                        downloads.history.upsert(item.clone());
                    });
                    emit(&app, &item);
                    return Ok(());
                }
                // Keep native Save As/download controls; shell metadata is an
                // additional visible route, not a replacement for engine UI.
                args.SetHandled(false)?;
                let (progress_app, progress_id) = (app.clone(), id.clone());
                let mut progress_token = 0;
                native.add_BytesReceivedChanged(
                    &BytesReceivedChangedEventHandler::create(Box::new(move |sender, _| {
                        if let Some(native) = sender { update(&progress_app, &progress_id, &native, false); }
                        Ok(())
                    })), &mut progress_token,
                )?;
                let (state_app, state_id) = (app.clone(), id.clone());
                let mut state_token = 0;
                if let Err(error) = native.add_StateChanged(
                    &StateChangedEventHandler::create(Box::new(move |sender, _| {
                        if let Some(native) = sender { update(&state_app, &state_id, &native, true); }
                        Ok(())
                    })), &mut state_token,
                ) {
                    let _ = native.remove_BytesReceivedChanged(progress_token);
                    return Err(error.into());
                }
                DOWNLOADS.with(|cell| {
                    let mut downloads = cell.borrow_mut();
                    downloads.revision += 1;
                    item.revision = downloads.revision;
                    downloads.history.upsert(item.clone());
                    downloads.active.insert(id.clone(), Operation {
                        native: native.clone(), profile_id: profile_id.clone(), progress_token, state_token,
                        last_emit: Instant::now(),
                    });
                });
                emit(&app, &item);
                // Catch completion that happened during native callback setup.
                update(&app, &id, &native, true);
                Ok(())
            })), &mut token,
        ).map_err(|_| native_error())?;
    }
    Ok(())
}

pub async fn list(app: &AppHandle) -> Result<EmbeddedDownloads, String> {
    on_main(app, || DOWNLOADS.with(|cell| {
        let downloads = cell.borrow();
        Ok(EmbeddedDownloads {
            directory: downloads.directory.clone().or_else(|| default_directory().map(|path| path.to_string_lossy().into_owned())),
            items: downloads.history.items(),
            revision: downloads.revision,
        })
    })).await
}

pub async fn act(app: &AppHandle, id: Option<String>, action: String) -> Result<(), String> {
    if let Some(id) = &id { uuid::Uuid::parse_str(id).map_err(|_| "AI_BROWSER_DOWNLOAD_ID")?; }
    let target = app.clone();
    if action == "folder" || action == "reveal" {
        let folder = action == "folder";
        let path = on_main(app, move || {
            if folder {
                DOWNLOADS.with(|cell| cell.borrow().directory.clone()).map(PathBuf::from)
                    .or_else(default_directory).ok_or_else(|| "AI_BROWSER_DOWNLOAD_DIRECTORY".to_string())
            } else {
                let item = DOWNLOADS.with(|cell| cell.borrow().history.get(id.as_deref().unwrap_or("")).cloned())
                    .filter(|item| item.state == DownloadState::Completed)
                    .ok_or("AI_BROWSER_DOWNLOAD_NOT_COMPLETE")?;
                item.path.map(PathBuf::from).ok_or_else(|| "AI_BROWSER_DOWNLOAD_PATH".to_string())
            }
        }).await?;
        return tauri::async_runtime::spawn_blocking(move || {
            if folder {
                std::fs::create_dir_all(&path).map_err(|_| "AI_BROWSER_DOWNLOAD_DIRECTORY")?;
                target.opener().open_path(path.to_string_lossy().into_owned(), None::<String>)
                    .map_err(|_| "AI_BROWSER_DOWNLOAD_DIRECTORY".to_string())
            } else {
                if !path.is_file() { return Err("AI_BROWSER_DOWNLOAD_MISSING".into()); }
                target.opener().reveal_item_in_dir(path).map_err(|_| "AI_BROWSER_DOWNLOAD_PATH".to_string())
            }
        }).await.map_err(|_| "AI_BROWSER_DOWNLOAD_ACTION".to_string())?;
    }
    on_main(app, move || {
        match action.as_str() {
            "cancel" | "resume" => {
                let operation = DOWNLOADS.with(|cell| cell.borrow().active.get(id.as_deref().unwrap_or("")).map(|op| op.native.clone()))
                    .ok_or("AI_BROWSER_DOWNLOAD_FINISHED")?;
                unsafe {
                    if action == "cancel" { operation.Cancel() } else { operation.Resume() }
                        .map_err(|_| "AI_BROWSER_DOWNLOAD_ACTION")?;
                }
                update(&target, id.as_deref().unwrap_or(""), &operation, true);
            }
            "clear" => DOWNLOADS.with(|cell| {
                let mut downloads = cell.borrow_mut();
                downloads.history.clear_finished();
                downloads.revision += 1;
            }),
            _ => return Err("AI_BROWSER_DOWNLOAD_ACTION".into()),
        }
        Ok(())
    }).await
}

pub fn has_active_profile(profile: &str) -> bool {
    DOWNLOADS.with(|cell| cell.borrow().active.values().any(|operation| operation.profile_id == profile))
}

pub fn shutdown() {
    let old = DOWNLOADS.with(|cell| std::mem::take(&mut *cell.borrow_mut()));
    drop(old);
}
