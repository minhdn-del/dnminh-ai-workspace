use super::{parse_release_header, parse_release_history_markdown, ReleaseHistoryItem};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReleaseNotes {
    pub release_notes: String,
    pub release_notes_zh: String,
    #[serde(default)]
    pub release_notes_vi: String,
}

const VI: &str = include_str!("../../../CHANGELOG.vi.md");
const EN: &str = include_str!("../../../CHANGELOG.md");
const ZH: &str = include_str!("../../../CHANGELOG.zh-CN.md");

fn version_notes(markdown: &str, version: &str) -> String {
    let mut found = false;
    let mut lines = Vec::new();
    for line in markdown.lines() {
        if let Some((entry_version, _)) = parse_release_header(line.trim()) {
            if found {
                break;
            }
            found = entry_version == version;
        } else if found {
            lines.push(line);
        }
    }
    lines.join("\n").trim().to_string()
}

pub fn get_bundled_release_notes(version: &str) -> ReleaseNotes {
    let version = version.trim().trim_start_matches('v');
    ReleaseNotes {
        release_notes: version_notes(EN, version),
        release_notes_vi: version_notes(VI, version),
        release_notes_zh: version_notes(ZH, version),
    }
}

pub fn get_local_release_history(
    locale: Option<&str>,
    limit: Option<usize>,
) -> Vec<ReleaseHistoryItem> {
    let locale = locale.unwrap_or("en").to_lowercase();
    let markdown = if locale.starts_with("vi") {
        VI
    } else if locale.starts_with("zh") {
        ZH
    } else {
        EN
    };
    // Unreleased is a development entry, never a published version.
    parse_release_history_markdown(markdown, usize::MAX)
        .into_iter()
        .filter(|item| item.version != "Unreleased")
        .take(limit.unwrap_or(30).clamp(1, 100))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vietnamese_history_matches_the_installed_version_and_has_readable_sections() {
        let history = get_local_release_history(Some("vi-VN"), None);
        let version = super::super::CURRENT_VERSION;
        assert_eq!(history[0].version, version);
        assert_eq!(history.len(), get_local_release_history(Some("en"), None).len());
        for item in history {
            let notes = get_bundled_release_notes(&item.version);
            assert!(!notes.release_notes_vi.is_empty());
            assert_ne!(notes.release_notes_vi, notes.release_notes);
            let sections = [&item.highlights, &item.added, &item.changed, &item.fixed, &item.removed];
            let parsed: usize = sections.iter().map(|s| s.len()).sum();
            assert!(parsed > 0);
            assert_eq!(parsed, notes.release_notes_vi.lines().filter(|s| s.starts_with("- ")).count());
        }
    }

    #[test]
    fn local_notes_are_available_without_network_and_match_exact_version() {
        // The Chinese history stops at 2.0.0 (that language is being removed), so
        // the current version is checked in English and Vietnamese only.
        let en = version_notes(EN, super::super::CURRENT_VERSION);
        let vi = version_notes(VI, super::super::CURRENT_VERSION);
        assert!(!en.is_empty());
        assert!(!vi.is_empty());
        assert_ne!(en, vi);
        assert!(version_notes(EN, "999.0.0").is_empty());
        assert_eq!(
            version_notes(
                "## [1.0.0] - today\n### Added\n- One\n## [0.9.0]\n- Old",
                "1.0.0"
            ),
            "### Added\n- One"
        );
    }

    #[test]
    fn local_history_excludes_unreleased_and_honors_locale_and_limit() {
        fn sections(item: &ReleaseHistoryItem) -> [&[String]; 5] {
            [
                &item.highlights,
                &item.added,
                &item.changed,
                &item.fixed,
                &item.removed,
            ]
        }

        let en = get_local_release_history(Some("en"), Some(1));
        let vi = get_local_release_history(Some("vi"), Some(1));
        assert_eq!(en.len(), 1);
        assert_eq!(vi.len(), 1);
        assert_eq!(en[0].version, super::super::CURRENT_VERSION);
        assert_eq!(en[0].version, vi[0].version);
        let en_sections = sections(&en[0]);
        let vi_sections = sections(&vi[0]);
        assert!(en_sections.iter().any(|section| !section.is_empty()));
        assert!(vi_sections.iter().any(|section| !section.is_empty()));
        assert_ne!(en_sections, vi_sections);
        // Chinese still resolves to its own, older history rather than failing.
        let zh = get_local_release_history(Some("zh-CN"), Some(1));
        assert_eq!(zh.len(), 1);
    }
}
