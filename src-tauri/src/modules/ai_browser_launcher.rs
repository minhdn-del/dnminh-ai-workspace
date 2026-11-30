//! Launch the installed browser directly. No proxy, cookie inspection, injected scripts or CDP.
use super::ai_browser_profiles::{validate_url, ProfileStore};
use crate::models::ai_browser::{
    BrowserKind, BrowserLaunchMode, BrowserOpenResult, DetectedBrowser,
};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub fn launch_arguments(directory: &Path, url: &str, mode: BrowserLaunchMode) -> Vec<OsString> {
    let mut profile = OsString::from("--user-data-dir=");
    profile.push(directory.as_os_str());
    let mut arguments = vec![profile];
    match mode {
        BrowserLaunchMode::App => arguments.push(format!("--app={url}").into()),
        BrowserLaunchMode::Browser => {
            arguments.push("--new-window".into());
            arguments.push(url.into());
        }
    }
    arguments
}

/// A browser root process has exactly one profile switch and no renderer/utility type.
/// Accept both OS argument spellings, without interpreting shell syntax.
pub(super) fn command_profile(arguments: &[OsString]) -> Option<PathBuf> {
    let mut profile = None;
    let mut index = 0;
    while index < arguments.len() {
        let argument = arguments[index].to_str()?;
        if argument == "--type" || argument.starts_with("--type=") {
            return None;
        }
        let directory = if argument == "--user-data-dir" {
            index += 1;
            Some(arguments.get(index)?.as_os_str())
        } else if let Some(directory) = argument.strip_prefix("--user-data-dir=") {
            Some(std::ffi::OsStr::new(directory))
        } else {
            None
        };
        if let Some(directory) = directory {
            if directory.is_empty() || profile.is_some() {
                return None;
            }
            profile = Some(PathBuf::from(directory));
        }
        index += 1;
    }
    profile
}

pub fn detect_browsers() -> Vec<DetectedBrowser> {
    #[cfg(target_os = "windows")]
    {
        [BrowserKind::Chrome, BrowserKind::Edge]
            .into_iter()
            .filter_map(|kind| {
                windows::browser_executable(kind).map(|path| DetectedBrowser {
                    kind,
                    name: kind.display_name().into(),
                    path: path.to_string_lossy().into_owned(),
                })
            })
            .collect()
    }
    #[cfg(not(target_os = "windows"))]
    {
        Vec::new()
    }
}

pub fn open_profile(
    store: &ProfileStore,
    profile_id: &str,
    url: Option<&str>,
    mode: BrowserLaunchMode,
) -> Result<BrowserOpenResult, String> {
    let profile = store.get(profile_id)?;
    if profile.archived {
        return Err("AI_BROWSER_PROFILE_ARCHIVED: Restore this profile before opening it.".into());
    }
    let target = url.map(validate_url).transpose()?;
    #[cfg(target_os = "windows")]
    {
        let directory = store.profile_directory(&profile)?;
        let action = windows::open(profile.browser, &directory, target.as_deref(), mode)?;
        // A successful launch must not be reported as failed merely because a timestamp write fails.
        if store.mark_opened(profile_id).is_err() {
            super::logger::log_warn(
                "[AiBrowser] The browser opened, but its last-opened timestamp could not be saved.",
            );
        }
        Ok(BrowserOpenResult {
            action,
            profile_id: profile.id,
        })
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (profile, target, mode);
        Err(
            "AI_BROWSER_UNSUPPORTED: Browser windows are supported on Windows in this version."
                .into(),
        )
    }
}

#[cfg(target_os = "windows")]
#[path = "ai_browser_windows.rs"]
mod windows;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_keep_unicode_spaces_and_metacharacters_as_literal_arguments() {
        let directory = Path::new("C:/Users/Thắng Đào/AI Browser/accounts/one");
        let url = "https://chatgpt.com/c/abc?title=a%20b&x=$(unused)#part";
        let args = launch_arguments(directory, url, BrowserLaunchMode::App);
        assert_eq!(args.len(), 2);
        assert_eq!(
            args[0],
            OsString::from("--user-data-dir=C:/Users/Thắng Đào/AI Browser/accounts/one")
        );
        assert_eq!(args[1], OsString::from(format!("--app={url}")));
        assert_eq!(command_profile(&args).as_deref(), Some(directory));
        let browser_args = launch_arguments(directory, url, BrowserLaunchMode::Browser);
        assert_eq!(browser_args[1], "--new-window");
        assert_eq!(browser_args[2], url);
        assert!(!args
            .iter()
            .any(|arg| arg.to_string_lossy().contains("remote-debugging")));
    }

    #[test]
    fn process_match_rejects_subprocesses_missing_and_ambiguous_profiles() {
        let args = |values: &[&str]| values.iter().map(OsString::from).collect::<Vec<_>>();
        assert!(command_profile(&args(&["chrome.exe"])).is_none());
        assert!(command_profile(&args(&["chrome.exe", "--user-data-dir="])).is_none());
        assert!(command_profile(&args(&["chrome.exe", "--user-data-dir"])).is_none());
        assert!(command_profile(&args(&[
            "chrome.exe",
            "--user-data-dir=A",
            "--user-data-dir=B"
        ]))
        .is_none());
        assert!(command_profile(&args(&[
            "chrome.exe",
            "--type=renderer",
            "--user-data-dir=A"
        ]))
        .is_none());
        assert!(command_profile(&args(&[
            "chrome.exe",
            "--type",
            "utility",
            "--user-data-dir=A"
        ]))
        .is_none());
        assert_eq!(
            command_profile(&args(&["chrome.exe", "--user-data-dir", "C:/My Profile"])),
            Some(PathBuf::from("C:/My Profile"))
        );
    }
}
