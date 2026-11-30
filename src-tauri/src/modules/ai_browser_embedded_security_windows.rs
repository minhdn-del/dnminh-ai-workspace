//! Shared native hardening for production children, OAuth popups and Windows smoke tests.
//! The renderer is raw WRY, never a Tauri Webview. No IPC, host object, custom
//! protocol, cookie extraction, user-agent substitution or browser-security flags.
use super::ai_browser_embedded_policy::{download_allowed, is_chatgpt_origin};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, PermissionRequestedEventHandler};
use wry::WebViewExtWindows;

pub fn configure_webview_security(webview: &wry::WebView) -> Result<(), String> {
    let core = webview.webview();
    // WebView2 owns the event handlers until this renderer is destroyed.
    unsafe {
        let settings = core
            .Settings()
            .map_err(|_| "AI_BROWSER_EMBEDDED_SECURITY")?;
        settings
            .SetIsWebMessageEnabled(false)
            .map_err(|_| "AI_BROWSER_EMBEDDED_SECURITY")?;
        settings
            .SetAreHostObjectsAllowed(false)
            .map_err(|_| "AI_BROWSER_EMBEDDED_SECURITY")?;
        let mut token = 0;
        core.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(|_, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                let mut uri = Default::default();
                args.Uri(&mut uri)?;
                let uri = webview2_com::take_pwstr(uri);
                let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                args.PermissionKind(&mut kind)?;
                // DEFAULT preserves WebView2's own consent prompt. In particular,
                // clipboard(true) would silently grant read permission in WRY .54.
                let can_prompt = is_chatgpt_origin(&uri)
                    && matches!(
                        kind,
                        COREWEBVIEW2_PERMISSION_KIND_MICROPHONE
                            | COREWEBVIEW2_PERMISSION_KIND_CAMERA
                            | COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ
                    );
                args.SetState(if can_prompt {
                    COREWEBVIEW2_PERMISSION_STATE_DEFAULT
                } else {
                    COREWEBVIEW2_PERMISSION_STATE_DENY
                })?;
                Ok(())
            })),
            &mut token,
        )
        .map_err(|_| "AI_BROWSER_EMBEDDED_SECURITY")?;
    }
    Ok(())
}

/// WRY's download callback suppresses the engine's built-in UI when returning
/// true. Production attaches a native DownloadStarting handler instead so the
/// standard WebView2 download experience remains visible to the user.
pub fn is_allowed_download(url: &str) -> bool {
    download_allowed(url)
}
