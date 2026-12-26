//! Finds third-party reasoning signatures in session logs (rollout `*.jsonl`).
//!
//! Third-party Responses upstreams add a fake `encrypted_content` (such as `<response-id>-0`). Once it is in the log, the
//! remote compaction of a ChatGPT account fails with "Encrypted content could not be decrypted or parsed".
//!
//! The gateway handles new signatures. Existing logs may be referenced by SQLite byte cursors and page chains, so they are
//! only reported and never rewritten; such a session may have to go back to its old provider.

use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::modules;

const SESSION_DIRS: [&str; 2] = ["sessions", "archived_sessions"];
const ENCRYPTED_CONTENT_FIELD: &str = "encrypted_content";
const SCAN_CHUNK_BYTES: usize = 64 * 1024;
/// A log changed recently may still be written by the client: skip it.
const ACTIVE_FILE_GRACE_SECONDS: u64 = 300;

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct CodexRolloutSanitizeSummary {
    pub files_scanned: usize,
    pub files_changed: usize,
    pub removed_signatures: usize,
    pub pending_files: Vec<String>,
}

impl CodexRolloutSanitizeSummary {
    pub fn changed_anything(&self) -> bool {
        self.files_changed > 0
    }
}

/// Removed fake signatures, written to the rollback backup.
#[derive(Debug, Serialize)]
pub struct CodexRolloutSignatureBackup {
    pub file: String,
    pub item_id: String,
    pub encrypted_content: String,
}

/// Scans all session logs of a profile; can be repeated.
///
/// With `retry_files` only the active files skipped last time are handled.
pub fn sanitize_official_incompatible_rollout_signatures(
    data_dir: &Path,
    retry_files: &[PathBuf],
) -> Result<
    (
        CodexRolloutSanitizeSummary,
        Vec<CodexRolloutSignatureBackup>,
    ),
    String,
> {
    sanitize_rollout_signatures_with_grace(data_dir, retry_files, ACTIVE_FILE_GRACE_SECONDS)
}

fn sanitize_rollout_signatures_with_grace(
    data_dir: &Path,
    retry_files: &[PathBuf],
    active_file_grace_seconds: u64,
) -> Result<
    (
        CodexRolloutSanitizeSummary,
        Vec<CodexRolloutSignatureBackup>,
    ),
    String,
> {
    let candidates = if retry_files.is_empty() {
        collect_rollout_candidates(data_dir)
    } else {
        retry_files.to_vec()
    };

    let mut summary = CodexRolloutSanitizeSummary::default();
    let backups = Vec::new();
    for path in candidates {
        let Some((content, _metadata)) = read_rollout_if_relevant(&path)? else {
            continue;
        };
        summary.files_scanned += 1;
        if is_recently_modified(&path, active_file_grace_seconds) {
            summary
                .pending_files
                .push(path.to_string_lossy().to_string());
            continue;
        }
        // Even cold files may be referenced by SQLite byte cursors or a later
        // history_base. A size/mtime check cannot protect the replacement
        // window from external appenders. Keep the original bytes untouched.
        let (_, incompatible) = sanitize_rollout_content(&content);
        if incompatible > 0 {
            modules::logger::log_warn(&format!(
                "[Codex Rollout Sanitize] Giữ lịch sử đánh địa chỉ theo byte, bỏ qua việc sửa chữ ký nhật ký: {}",
                path.display()
            ));
        }
    }
    Ok((summary, backups))
}

fn collect_rollout_candidates(data_dir: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for dir_name in SESSION_DIRS {
        collect_rollout_files(&data_dir.join(dir_name), &mut paths);
    }
    paths.sort();
    paths
}

fn collect_rollout_files(dir: &Path, paths: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rollout_files(&path, paths);
            continue;
        }
        if path.extension().and_then(|extension| extension.to_str()) == Some("jsonl") {
            paths.push(path);
        }
    }
}

/// Search for the text first: a file without `encrypted_content` is skipped without parsing JSON.
fn read_rollout_if_relevant(path: &Path) -> Result<Option<(String, fs::Metadata)>, String> {
    let mut file = match fs::File::open(path) {
        Ok(file) => file,
        Err(_) => return Ok(None),
    };
    let metadata = file
        .metadata()
        .map_err(|error| format!("Không đọc được trạng thái nhật ký phiên ({}): {}", path.display(), error))?;
    let mut buffer = vec![0u8; SCAN_CHUNK_BYTES];
    let mut matched = false;
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("Không đọc được nhật ký phiên ({}): {}", path.display(), error))?;
        if read == 0 {
            break;
        }
        if buffer[..read]
            .windows(ENCRYPTED_CONTENT_FIELD.len())
            .any(|window| window == ENCRYPTED_CONTENT_FIELD.as_bytes())
        {
            matched = true;
            break;
        }
    }
    if !matched {
        return Ok(None);
    }

    match fs::read_to_string(path) {
        Ok(content) => Ok(Some((content, metadata))),
        // Leave files that are not UTF-8 (such as compressed sessions) alone.
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
            modules::logger::log_warn(&format!(
                "[Codex Rollout Sanitize] Bỏ qua nhật ký phiên không phải UTF-8 ({}): {}",
                path.display(),
                error
            ));
            Ok(None)
        }
        Err(error) => Err(format!("Không đọc được nhật ký phiên ({}): {}", path.display(), error)),
    }
}

fn is_recently_modified(path: &Path, active_file_grace_seconds: u64) -> bool {
    if active_file_grace_seconds == 0 {
        return false;
    }
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    let Ok(modified) = metadata.modified() else {
        return false;
    };
    modified
        .elapsed()
        .map(|elapsed| elapsed.as_secs() < active_file_grace_seconds)
        .unwrap_or(false)
}

fn sanitize_rollout_content(content: &str) -> (String, usize) {
    let mut removed = 0;
    let mut result = String::with_capacity(content.len());
    for line in content.split_inclusive('\n') {
        let (body, eol) = split_line_ending(line);
        if !body.contains(ENCRYPTED_CONTENT_FIELD) {
            result.push_str(line);
            continue;
        }
        match sanitize_rollout_line(body) {
            Some(sanitized) => {
                removed += 1;
                result.push_str(&sanitized);
                result.push_str(eol);
            }
            None => result.push_str(line),
        }
    }
    if removed == 0 {
        return (content.to_string(), 0);
    }
    (result, removed)
}

fn split_line_ending(line: &str) -> (&str, &str) {
    if let Some(body) = line.strip_suffix("\r\n") {
        return (body, "\r\n");
    }
    if let Some(body) = line.strip_suffix('\n') {
        return (body, "\n");
    }
    (line, "")
}

/// Returns the new line, or None when nothing changes.
fn sanitize_rollout_line(line: &str) -> Option<String> {
    let mut record: Value = serde_json::from_str(line).ok()?;
    let mut removed = 0;
    strip_invalid_reasoning_signatures(&mut record, &mut removed);
    if removed == 0 {
        return None;
    }
    serde_json::to_string(&record).ok()
}

/// Handles only objects with `type == "reasoning"`, wherever they appear (payload, replacement_history,
/// guardian_history and others); the same words in plain text stay.
fn strip_invalid_reasoning_signatures(node: &mut Value, removed: &mut usize) {
    match node {
        Value::Object(map) => {
            if map.get("type").and_then(Value::as_str) == Some("reasoning") {
                match map.get(ENCRYPTED_CONTENT_FIELD) {
                    Some(Value::String(value)) if is_official_gpt_signature(value) => {}
                    Some(_) => {
                        map.remove(ENCRYPTED_CONTENT_FIELD);
                        *removed += 1;
                    }
                    None => {}
                }
            }
            for value in map.values_mut() {
                strip_invalid_reasoning_signatures(value, removed);
            }
        }
        Value::Array(items) => {
            for item in items.iter_mut() {
                strip_invalid_reasoning_signatures(item, removed);
            }
        }
        _ => {}
    }
}

fn removed_signatures(content: &str, path: &Path) -> Vec<CodexRolloutSignatureBackup> {
    let mut backups = Vec::new();
    let reader = BufReader::new(content.as_bytes());
    for line in reader.lines().map_while(Result::ok) {
        let Ok(record) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        collect_invalid_signatures(&record, path, &mut backups);
    }
    backups
}

fn collect_invalid_signatures(
    node: &Value,
    path: &Path,
    backups: &mut Vec<CodexRolloutSignatureBackup>,
) {
    match node {
        Value::Object(map) => {
            if map.get("type").and_then(Value::as_str) == Some("reasoning") {
                if let Some(value) = map.get(ENCRYPTED_CONTENT_FIELD).and_then(Value::as_str) {
                    if !is_official_gpt_signature(value) {
                        backups.push(CodexRolloutSignatureBackup {
                            file: path.to_string_lossy().to_string(),
                            item_id: map
                                .get("id")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_string(),
                            encrypted_content: value.to_string(),
                        });
                    }
                }
            }
            for value in map.values() {
                collect_invalid_signatures(value, path, backups);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_invalid_signatures(item, path, backups);
            }
        }
        _ => {}
    }
}

/// Same signature check as for requests, so the rules cannot drift apart.
fn is_official_gpt_signature(raw_signature: &str) -> bool {
    crate::modules::codex_local_access::is_valid_gpt_reasoning_signature(raw_signature)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(prefix: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("{}-{}-{}", prefix, std::process::id(), unique));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("cleanup");
        }
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn test_official_signature() -> String {
        let mut payload = vec![0x80];
        payload.extend([0u8; 8]);
        payload.extend([1u8; 16]);
        payload.extend([2u8; 16]);
        payload.extend([3u8; 32]);
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(payload)
    }

    #[test]
    fn sanitize_rollout_content_removes_third_party_signature_only() {
        let official = test_official_signature();
        let content = format!(
            "{{\"ordinal\":11,\"payload\":{{\"type\":\"reasoning\",\"id\":\"r1\",\"encrypted_content\":\"bf0ff0e2-ffac-4bf0-a39a-80b340896e1c-0\"}}}}\n\
             {{\"ordinal\":12,\"payload\":{{\"type\":\"reasoning\",\"id\":\"r2\",\"encrypted_content\":\"{}\"}}}}\n\
             {{\"ordinal\":13,\"payload\":{{\"type\":\"agentMessage\",\"text\":\"encrypted_content is just text\"}}}}\n",
            official
        );

        let (updated, removed) = sanitize_rollout_content(&content);

        assert_eq!(removed, 1);
        assert!(!updated.contains("bf0ff0e2-ffac-4bf0-a39a-80b340896e1c-0"));
        assert!(updated.contains(&official), "official signatures must be kept");
        assert!(updated.contains("encrypted_content is just text"));
        assert!(updated.ends_with('\n'));
    }

    #[test]
    fn sanitize_rollout_content_keeps_untouched_files_byte_identical() {
        let content = "{\"ordinal\":1,\"payload\":{\"type\":\"reasoning\",\"id\":\"r1\"}}\n";
        let (updated, removed) = sanitize_rollout_content(content);
        assert_eq!(removed, 0);
        assert_eq!(updated, content);
    }

    #[test]
    fn sanitize_rollout_content_covers_nested_reasoning_history() {
        let official = test_official_signature();
        let content = format!(
            "{{\"ordinal\":18,\"type\":\"compacted\",\"payload\":{{\"replacement_history\":[{{\"type\":\"reasoning\",\"id\":\"r1\",\"encrypted_content\":\"1a82bcbc-013b-486b-8e51-0d6621158973-0\"}},{{\"type\":\"message\",\"role\":\"user\",\"content\":[{{\"type\":\"input_text\",\"text\":\"encrypted_content là chữ\"}}]}}],\"guardian_history\":[{{\"type\":\"reasoning\",\"id\":\"r2\",\"encrypted_content\":\"{}\"}}]}}}}\n",
            official
        );

        let (updated, removed) = sanitize_rollout_content(&content);

        assert_eq!(removed, 1);
        assert!(!updated.contains("1a82bcbc-013b-486b-8e51-0d6621158973-0"));
        assert!(updated.contains(&official), "official signatures must be kept");
        assert!(
            updated.contains("encrypted_content là chữ"),
            "body text must not change"
        );
    }

    #[test]
    fn sanitize_official_incompatible_rollout_signatures_preserves_history_bytes() {
        let dir = make_temp_dir("codex-rollout-sanitize");
        let session_dir = dir.join("sessions").join("2026").join("09").join("14");
        fs::create_dir_all(&session_dir).expect("create session dir");
        let rollout = session_dir.join("rollout-1.jsonl");
        fs::write(
            &rollout,
            "{\"ordinal\":1,\"payload\":{\"type\":\"reasoning\",\"id\":\"r1\",\"encrypted_content\":\"73cbd22c-9f79-439f-b5a3-001d40bb4a80-0\"}}\n",
        )
        .expect("write rollout");

        let (summary, backups) =
            sanitize_rollout_signatures_with_grace(&dir, &[], 0).expect("sanitize");

        assert_eq!(summary.files_changed, 0);
        assert_eq!(summary.removed_signatures, 0);
        assert!(summary.pending_files.is_empty());
        assert!(backups.is_empty());
        let updated = fs::read_to_string(&rollout).expect("read rollout");
        assert!(updated.contains("encrypted_content"));

        // A second run changes nothing.
        let (second, _) =
            sanitize_rollout_signatures_with_grace(&dir, &[], 0).expect("sanitize again");
        assert_eq!(second.files_changed, 0);
    }

    #[test]
    fn recently_written_rollout_files_are_deferred() {
        let dir = make_temp_dir("codex-rollout-sanitize-active");
        let session_dir = dir.join("sessions");
        fs::create_dir_all(&session_dir).expect("create session dir");
        let rollout = session_dir.join("rollout-1.jsonl");
        fs::write(
            &rollout,
            "{\"ordinal\":1,\"payload\":{\"type\":\"reasoning\",\"id\":\"r1\",\"encrypted_content\":\"73cbd22c-9f79-439f-b5a3-001d40bb4a80-0\"}}\n",
        )
        .expect("write rollout");

        let (summary, backups) =
            sanitize_official_incompatible_rollout_signatures(&dir, &[]).expect("sanitize");

        assert_eq!(summary.files_changed, 0);
        assert_eq!(summary.pending_files.len(), 1);
        assert!(backups.is_empty());
        assert!(fs::read_to_string(&rollout)
            .expect("read rollout")
            .contains("encrypted_content"));

        // The next start retries the pending list (a grace period of 0 s makes the file count as inactive).
        let retry_files = summary
            .pending_files
            .iter()
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        let (retried, _) =
            sanitize_rollout_signatures_with_grace(&dir, &retry_files, 0).expect("retry");
        assert_eq!(retried.files_changed, 0);
        assert!(retried.pending_files.is_empty());
    }
}
