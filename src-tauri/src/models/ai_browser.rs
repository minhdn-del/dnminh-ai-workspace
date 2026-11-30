use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrowserKind {
    Chrome,
    Edge,
}

impl BrowserKind {
    pub fn directory_name(self) -> &'static str {
        match self {
            Self::Chrome => "chrome",
            Self::Edge => "edge",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Chrome => "Google Chrome",
            Self::Edge => "Microsoft Edge",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BrowserBookmark {
    pub id: String,
    pub title: String,
    pub url: String,
}

/// Only user-created metadata. Browser cookies and authentication are never read.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BrowserProfile {
    pub id: String,
    pub name: String,
    pub browser: BrowserKind,
    pub color: String,
    /// Unix seconds, matching last_opened_at.
    pub created_at: i64,
    pub last_opened_at: Option<i64>,
    pub archived: bool,
    /// Local rendering preference only. Older registries default to disabled.
    #[serde(default)]
    pub light_session_enabled: bool,
    pub bookmarks: Vec<BrowserBookmark>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DetectedBrowser {
    pub kind: BrowserKind,
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrowserLaunchMode {
    App,
    Browser,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BrowserOpenAction {
    Opened,
    Focused,
}

#[derive(Debug, Clone, Serialize)]
pub struct BrowserOpenResult {
    pub action: BrowserOpenAction,
    pub profile_id: String,
}
