//! Pure policy shared by the native host and its independent test harness.
//! Never log URLs here: OAuth queries and conversation paths can contain private data.
use serde::{Deserialize, Serialize};

pub const CHATGPT_HOME: &str = "https://chatgpt.com/";
pub const MAX_OPEN_SESSIONS: usize = 12;
pub const MAX_POPUPS_PER_PROFILE: usize = 3;

pub fn trusted_shell_origin(url: &url::Url, development: bool) -> bool {
    if !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    ((url.scheme() == "tauri" && url.host_str() == Some("localhost"))
        || (matches!(url.scheme(), "http" | "https") && url.host_str() == Some("tauri.localhost")))
        && url.port().is_none()
        || (development
            && url.scheme() == "http"
            && url.host_str() == Some("localhost")
            && url.port() == Some(1420))
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct EmbeddedBounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl EmbeddedBounds {
    /// Positions are Windows logical pixels, after shell zoom is applied by the UI.
    pub fn validate(self) -> Result<Self, String> {
        let values = [self.x, self.y, self.width, self.height];
        if values
            .iter()
            .any(|n| !n.is_finite() || *n < 0.0 || *n > 100_000.0)
            || self.width < 16.0
            || self.height < 16.0
            || self.x + self.width > 100_000.0
            || self.y + self.height > 100_000.0
        {
            return Err("AI_BROWSER_EMBEDDED_BOUNDS: Invalid chat viewport.".into());
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationDecision {
    Embedded,
    ConfirmExternal,
    Block,
}

fn https_url(value: &str) -> Option<url::Url> {
    if value.len() > 8192
        || value
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return None;
    }
    let parsed = url::Url::parse(value).ok()?;
    let authority = value.split_once("://")?.1.split(['/', '?', '#']).next()?;
    if parsed.scheme() != "https"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.port().is_some()
        || authority.contains([':', '@'])
    {
        return None;
    }
    Some(parsed)
}

pub fn is_chatgpt_origin(value: &str) -> bool {
    https_url(value)
        .is_some_and(|url| matches!(url.host_str(), Some("chatgpt.com" | "chat.openai.com")))
}

pub fn navigation_decision(value: &str) -> NavigationDecision {
    let Some(parsed) = https_url(value) else {
        return NavigationDecision::Block;
    };
    let Some(host) = parsed.host_str() else {
        return NavigationDecision::Block;
    };
    // Exact origins only. No wildcard Microsoft/Google/SSO domain authorization.
    if matches!(
        host,
        "chatgpt.com"
            | "chat.openai.com"
            | "auth.openai.com"
            | "auth0.openai.com"
            | "accounts.google.com"
            | "login.microsoftonline.com"
            | "login.live.com"
            | "appleid.apple.com"
    ) {
        return NavigationDecision::Embedded;
    }
    // External links require an explicit shell confirmation. Never dispatch a custom
    // protocol, credentials, IP literal, single-label host or local network name.
    if matches!(parsed.host(), Some(url::Host::Domain(_)))
        && host.contains('.')
        && !host.ends_with('.')
        && !host.ends_with(".localhost")
        && !host.ends_with(".local")
        && !host.ends_with(".internal")
    {
        NavigationDecision::ConfirmExternal
    } else {
        NavigationDecision::Block
    }
}

pub fn popup_navigation_decision(value: &str, from_chatgpt: bool) -> NavigationDecision {
    if from_chatgpt
        && https_url(value).is_some_and(|url| {
            if url.host_str() != Some("github.com") {
                return false;
            }
            let path = url.path();
            matches!(
                path,
                "/login/oauth/authorize"
                    | "/login"
                    | "/session"
                    | "/sessions/two-factor"
                    | "/sessions/verified-device"
            ) || path.starts_with("/sessions/two-factor/")
                || path.starts_with("/sessions/verified-device/")
                || path.starts_with("/apps/chatgpt-connector/installations/")
                || path.starts_with("/apps/chatgpt-codex-connector/installations/")
        })
    {
        NavigationDecision::Embedded
    } else {
        navigation_decision(value)
    }
}

pub fn external_origin(value: &str) -> Option<String> {
    if navigation_decision(value) != NavigationDecision::ConfirmExternal {
        return None;
    }
    Some(https_url(value)?.origin().ascii_serialization())
}

pub fn download_allowed(value: &str) -> bool {
    if let Some(inner) = value.strip_prefix("blob:") {
        return is_chatgpt_origin(inner);
    }
    let Some(parsed) = https_url(value) else {
        return false;
    };
    let Some(host) = parsed.host_str() else {
        return false;
    };
    matches!(
        host,
        "chatgpt.com" | "chat.openai.com" | "files.oaiusercontent.com"
    ) || host.ends_with(".oaiusercontent.com")
        || host.ends_with(".blob.core.windows.net")
        || openai_s3_download_host(host)
}

fn openai_s3_download_host(host: &str) -> bool {
    let Some((bucket, service)) = host.split_once('.') else { return false; };
    // ChatGPT file storage may use signed regional S3 URLs. Do not authorize
    // arbitrary Amazon AWS services or account/profile navigation.
    (bucket.starts_with("oaisdmntpr") || bucket.starts_with("oaisdsorpr") || bucket.starts_with("sdmntpr"))
        && (service == "s3.amazonaws.com"
            || (service.starts_with("s3.") && service.ends_with(".amazonaws.com")
                && service.split('.').count() == 4))
}

/// Separate from login navigation: a download redirect must be allowed to reach
/// the engine, even though it is not an authentication/conversation origin.
pub fn attachment_navigation_allowed(value: &str) -> bool {
    download_allowed(value) && !is_chatgpt_origin(value)
}

/// Browser chrome must identify the actual inline document, including a file
/// preview in a popup. Return only the origin, never its path or signed query.
pub fn popup_display_origin(value: &str, from_chatgpt: bool) -> Option<String> {
    if popup_navigation_decision(value, from_chatgpt) != NavigationDecision::Embedded
        && !attachment_navigation_allowed(value)
    {
        return None;
    }
    Some(url::Url::parse(value).ok()?.origin().ascii_serialization())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_commands_accept_only_local_shell_origin() {
        for value in [
            "tauri://localhost/",
            "http://tauri.localhost/index.html",
            "https://tauri.localhost/",
        ] {
            assert!(trusted_shell_origin(
                &url::Url::parse(value).unwrap(),
                false
            ));
        }
        for value in [
            CHATGPT_HOME,
            "https://auth.openai.com/",
            "http://tauri.localhost:8123/",
            "http://localhost:1420/",
            "file:///index.html",
            "https://user@tauri.localhost/",
            "https://tauri.localhost.evil.test/",
        ] {
            assert!(
                !trusted_shell_origin(&url::Url::parse(value).unwrap(), false),
                "{value}"
            );
        }
        assert!(trusted_shell_origin(
            &url::Url::parse("http://localhost:1420/").unwrap(),
            true
        ));
        assert!(!trusted_shell_origin(
            &url::Url::parse("http://localhost:1421/").unwrap(),
            true
        ));
    }

    #[test]
    fn canonical_chat_and_auth_origins_are_allowed() {
        for url in [
            CHATGPT_HOME,
            "https://chat.openai.com/c/a",
            "https://auth.openai.com/log-in",
            "https://accounts.google.com/o/oauth2/auth?state=secret",
            "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
        ] {
            assert_eq!(navigation_decision(url), NavigationDecision::Embedded);
        }
    }

    #[test]
    fn native_and_ambiguous_urls_are_rejected() {
        for url in [
            "http://chatgpt.com/",
            "javascript:alert(1)",
            "file:///C:/secret",
            "tauri://localhost/",
            "dnminh-ai-workspace://auth",
            "https://chatgpt.com:443/",
            "https://chatgpt.com:3000/",
            "https://user@chatgpt.com/",
            "https://chatgpt.com\\@evil.test/",
            "https://localhost/",
            "https://127.0.0.1/",
            "https://[::1]/",
            "https://machine.local/",
            "https://intranet/",
            "https://chatgpt.com/\n",
        ] {
            assert_eq!(navigation_decision(url), NavigationDecision::Block, "{url}");
        }
    }

    #[test]
    fn unrelated_hosts_need_confirmation_and_never_match_auth_suffixes() {
        for url in [
            "https://chatgpt.com.evil.test/",
            "https://evilchatgpt.com/",
            "https://google.com/",
            "https://example.com/a?token=secret",
        ] {
            assert_eq!(
                navigation_decision(url),
                NavigationDecision::ConfirmExternal
            );
        }
        assert_eq!(
            external_origin("https://example.com/private?token=secret").as_deref(),
            Some("https://example.com")
        );
    }

    #[test]
    fn github_authorization_stays_in_a_user_opened_chatgpt_popup() {
        for url in [
            "https://github.com/login/oauth/authorize?client_id=fixture",
            "https://github.com/apps/chatgpt-connector/installations/new",
            "https://github.com/apps/chatgpt-codex-connector/installations/select_target",
            "https://github.com/login",
            "https://github.com/session",
            "https://github.com/sessions/two-factor/app",
            "https://github.com/sessions/verified-device",
            "https://github.com/sessions/verified-device/mobile",
        ] {
            assert_eq!(
                navigation_decision(url),
                NavigationDecision::ConfirmExternal
            );
            assert_eq!(
                popup_navigation_decision(url, false),
                NavigationDecision::ConfirmExternal
            );
            assert_eq!(
                popup_navigation_decision(url, true),
                NavigationDecision::Embedded
            );
        }
        for url in [
            "https://github.com/openai/codex",
            "https://github.com/apps/chatgpt-connector-copy/installations/new",
            "https://github.com.example.com/login/oauth/authorize",
            "https://github.com/sessions/verified-device-extra",
        ] {
            assert_eq!(
                popup_navigation_decision(url, true),
                NavigationDecision::ConfirmExternal
            );
        }
        assert_eq!(
            popup_navigation_decision("https://github.com:443/login", true),
            NavigationDecision::Block
        );
    }

    #[test]
    fn only_chatgpt_pages_receive_rendering_adapter() {
        assert!(is_chatgpt_origin("https://chatgpt.com/c/123"));
        assert!(!is_chatgpt_origin("https://auth.openai.com/"));
        assert!(!is_chatgpt_origin("https://chatgpt.com.evil.test/"));
    }

    #[test]
    fn downloads_require_known_https_sources_or_chatgpt_blob_origin() {
        for url in [
            "https://chatgpt.com/backend-api/files/a",
            "https://files.oaiusercontent.com/a",
            "https://sdmntpr001.blob.core.windows.net/a",
            "blob:https://chatgpt.com/id",
            "https://oaisdmntpr123aws.s3.us-east-1.amazonaws.com/file?signature=fixture",
        ] {
            assert!(download_allowed(url), "{url}");
        }
        for url in [
            "file:///secret",
            "data:text/html,hi",
            "blob:https://evil.test/id",
            "https://evil.test/a",
            "https://oaiusercontent.com.evil.test/a",
            "https://unrelated.s3.us-east-1.amazonaws.com/a",
            "https://oaisdmntpr123aws.s3.us-east-1.amazonaws.com.evil.test/a",
        ] {
            assert!(!download_allowed(url), "{url}");
        }
    }

    #[test]
    fn attachments_reach_native_downloads_without_becoming_auth_origins() {
        for value in ["blob:https://chatgpt.com/id", "https://files.oaiusercontent.com/file", "https://sdmntpr001.blob.core.windows.net/file"] {
            assert!(attachment_navigation_allowed(value));
            assert!(!is_chatgpt_origin(value));
        }
        for value in [CHATGPT_HOME, "https://auth.openai.com/", "file:///C:/file", "blob:https://evil.test/id", "https://example.com/file"] {
            assert!(!attachment_navigation_allowed(value));
        }
    }

    #[test]
    fn attachment_popups_show_real_origin_without_private_paths_or_queries() {
        for (value, origin) in [
            ("https://files.oaiusercontent.com/private-report.html?signature=secret", "https://files.oaiusercontent.com"),
            ("https://sdmntpr001.blob.core.windows.net/private/report.html?sig=secret", "https://sdmntpr001.blob.core.windows.net"),
            ("https://oaisdmntpr123aws.s3.us-east-1.amazonaws.com/private.html?signature=secret", "https://oaisdmntpr123aws.s3.us-east-1.amazonaws.com"),
            ("blob:https://chatgpt.com/private-file-id", "https://chatgpt.com"),
            ("https://auth.openai.com/log-in?state=secret", "https://auth.openai.com"),
        ] {
            assert_eq!(popup_display_origin(value, true).as_deref(), Some(origin));
        }
        for value in ["about:blank", "file:///C:/private.html", "https://example.com/private?token=secret", "blob:https://evil.test/id"] {
            assert_eq!(popup_display_origin(value, true), None);
        }
    }

    #[test]
    fn invalid_viewports_are_rejected_without_overflow_or_nan() {
        let valid = EmbeddedBounds {
            x: 100.5,
            y: 90.0,
            width: 900.0,
            height: 600.0,
        };
        assert_eq!(valid.validate().unwrap(), valid);
        for bad in [
            EmbeddedBounds { x: -1.0, ..valid },
            EmbeddedBounds {
                width: 0.0,
                ..valid
            },
            EmbeddedBounds {
                y: f64::NAN,
                ..valid
            },
            EmbeddedBounds {
                height: f64::INFINITY,
                ..valid
            },
            EmbeddedBounds {
                x: 99_999.0,
                ..valid
            },
        ] {
            assert!(bad.validate().is_err());
        }
    }
}
