//! Bounded download metadata. File bytes and credentials stay in WebView2.
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const MAX_DOWNLOAD_HISTORY: usize = 100;
pub const MAX_TRACKED_DOWNLOADS: usize = 16;

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DownloadState {
    Downloading,
    Completed,
    Interrupted,
    Cancelled,
    Blocked,
}

#[derive(Debug, Clone, Serialize)]
pub struct EmbeddedDownload {
    pub id: String,
    pub profile_id: String,
    pub file_name: String,
    /// Absolute path supplied by the native download operation, never the page.
    pub path: Option<String>,
    pub state: DownloadState,
    pub received_bytes: u64,
    pub total_bytes: Option<u64>,
    pub can_resume: bool,
    /// Stable, non-sensitive reason code; no HTTP error messages or signed URLs.
    pub reason: Option<String>,
    pub started_at: i64,
    pub revision: u64,
}

impl EmbeddedDownload {
    pub fn retained_operation(&self) -> bool {
        self.state == DownloadState::Downloading
            || (self.state == DownloadState::Interrupted && self.can_resume)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct EmbeddedDownloads {
    pub directory: Option<String>,
    pub items: Vec<EmbeddedDownload>,
    /// All metadata mutations up to this revision are included in this snapshot.
    /// Clearing history advances it, even when no retained item changes.
    pub revision: u64,
}

#[derive(Default)]
pub struct DownloadHistory(VecDeque<EmbeddedDownload>);

impl DownloadHistory {
    pub fn upsert(&mut self, download: EmbeddedDownload) {
        if let Some(index) = self.0.iter().position(|item| item.id == download.id) {
            if self.0[index].revision >= download.revision {
                return;
            }
            self.0[index] = download;
        } else {
            self.0.push_front(download);
        }
        while self.0.len() > MAX_DOWNLOAD_HISTORY {
            let Some(index) = self.0.iter().rposition(|item| !item.retained_operation()) else {
                break;
            };
            self.0.remove(index);
        }
    }

    pub fn get(&self, id: &str) -> Option<&EmbeddedDownload> {
        self.0.iter().find(|item| item.id == id)
    }

    pub fn items(&self) -> Vec<EmbeddedDownload> {
        self.0.iter().cloned().collect()
    }

    pub fn clear_finished(&mut self) {
        self.0.retain(EmbeddedDownload::retained_operation);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: usize, state: DownloadState, revision: u64) -> EmbeddedDownload {
        EmbeddedDownload {
            id: id.to_string(), profile_id: "profile".into(), file_name: "report.html".into(),
            path: Some("C:\\Downloads\\report.html".into()), state, received_bytes: 1024,
            total_bytes: None, can_resume: false, reason: None, started_at: id as i64, revision,
        }
    }

    #[test]
    fn history_is_bounded_without_discarding_an_ongoing_download() {
        let mut history = DownloadHistory::default();
        history.upsert(item(0, DownloadState::Downloading, 1));
        for id in 1..300 { history.upsert(item(id, DownloadState::Completed, 1)); }
        assert_eq!(history.items().len(), MAX_DOWNLOAD_HISTORY);
        assert!(history.get("0").is_some());
        assert!(history.get("1").is_none());
    }

    #[test]
    fn delayed_progress_cannot_replace_completion() {
        let mut history = DownloadHistory::default();
        history.upsert(item(0, DownloadState::Completed, 20));
        history.upsert(item(0, DownloadState::Downloading, 19));
        assert_eq!(history.get("0").unwrap().state, DownloadState::Completed);
        assert_eq!(history.items().len(), 1);
    }

    #[test]
    fn clearing_history_keeps_resumable_and_ongoing_operations() {
        let mut history = DownloadHistory::default();
        let mut resumable = item(1, DownloadState::Interrupted, 1);
        resumable.can_resume = true;
        history.upsert(item(0, DownloadState::Downloading, 1));
        history.upsert(resumable);
        history.upsert(item(2, DownloadState::Completed, 1));
        history.upsert(item(3, DownloadState::Cancelled, 1));
        history.clear_finished();
        assert_eq!(history.items().len(), 2);
        assert!(history.get("0").is_some());
        assert!(history.get("1").is_some());
    }
}
