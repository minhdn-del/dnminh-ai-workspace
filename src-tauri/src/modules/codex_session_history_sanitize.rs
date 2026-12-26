//! Cleans reasoning items of third parties (DeepSeek and others) into a form the official backend accepts.
//!
//! The official Codex backend requires an empty `content` in reasoning items. Items with visible thinking make it refuse
//! the whole request after a switch to an official account: `[ArrayParam] [input[i].content] [array_above_max_length]`.
//!
//! New items are already rewritten by the gateway (`responses_reasoning_sanitize.go` in the sidecar), so this is a one-time
//! background migration of `thread_items` in `thread_history_*.sqlite`.
//!
//! The history may be several GB, so the query filters by `item_type`, reads and commits in batches by rowid and backs up
//! only the changed rows while scanning. It can be repeated safely.

use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::modules;

const HISTORY_DB_STEM: &str = "thread_history";
const HISTORY_DB_EXTENSION: &str = "sqlite";
const SQLITE_DIR_NAME: &str = "sqlite";
const BACKUP_DIR_NAME: &str = "cockpit-history-sanitize-backup";
const BUSY_TIMEOUT_SECONDS: u64 = 5;
/// Limits per batch, so not all reasoning rows are in memory at once.
const HISTORY_SANITIZE_BATCH_ROWS: usize = 200;
const HISTORY_SANITIZE_BATCH_BYTES: usize = 4 * 1024 * 1024;
/// Mark of the one-time migration; a new value runs it again for every profile.
const ONE_TIME_MIGRATION_ID: &str = "third_party_reasoning_content_v2";
const ONE_TIME_MIGRATION_STATE_FILE: &str = "codex_history_reasoning_sanitize.json";

static HISTORY_SANITIZE_LOCK: Mutex<()> = Mutex::new(());

/// Result of the cleaning, for the log and for deciding about a notice.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodexSessionHistorySanitizeSummary {
    pub database_count: usize,
    pub updated_item_count: usize,
    pub changed_thread_count: usize,
}

impl CodexSessionHistorySanitizeSummary {
    pub fn changed_anything(&self) -> bool {
        self.updated_item_count > 0
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct OneTimeSanitizeState {
    #[serde(default)]
    migration: String,
    #[serde(default)]
    sanitized_dirs: std::collections::BTreeMap<String, CodexSessionHistorySanitizeSummary>,
    /// State of the rollout cleaning; the folder is done when `pending_files` is empty.
    #[serde(default)]
    rollout_dirs: std::collections::BTreeMap<String, CodexRolloutDirState>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct CodexRolloutDirState {
    #[serde(default)]
    pending_files: Vec<String>,
}

/// Summary of the migration for the startup log.
#[derive(Debug, Default, Clone)]
pub struct OneTimeSanitizeOutcome {
    pub history: CodexSessionHistorySanitizeSummary,
    pub rollout: super::codex_session_rollout_sanitize::CodexRolloutSanitizeSummary,
}

/// Runs once in the background after startup: cleans the history and session logs of every Codex profile.
///
/// Finished folders are recorded in the data folder and skipped later. Folders added since then are done once, and logs
/// skipped because the client was writing to them are handled at the next start.
pub fn run_one_time_reasoning_history_sanitize() -> Result<OneTimeSanitizeOutcome, String> {
    run_one_time_sanitize_with(&one_time_sanitize_state_path(), codex_profile_dirs())
}

fn run_one_time_sanitize_with(
    state_path: &Path,
    profile_dirs: Vec<PathBuf>,
) -> Result<OneTimeSanitizeOutcome, String> {
    let mut state = load_one_time_sanitize_state(state_path);
    if state.migration != ONE_TIME_MIGRATION_ID {
        state.migration = ONE_TIME_MIGRATION_ID.to_string();
        state.sanitized_dirs.clear();
        state.rollout_dirs.clear();
    }

    let mut outcome = OneTimeSanitizeOutcome::default();
    let mut state_changed = false;
    for dir in profile_dirs {
        let key = dir.to_string_lossy().to_string();
        if !dir.is_dir() {
            continue;
        }

        let history_done = state.sanitized_dirs.contains_key(&key);
        let rollout_pending = match state.rollout_dirs.get(&key) {
            Some(existing) if existing.pending_files.is_empty() => None,
            Some(existing) => Some(existing.pending_files.clone()),
            // First visit to this folder: scan every session log.
            None => Some(Vec::new()),
        };
        if history_done && rollout_pending.is_none() {
            continue;
        }

        if !history_done {
            match sanitize_official_incompatible_reasoning_history(&dir) {
                Ok(result) => {
                    outcome.history.database_count += result.database_count;
                    outcome.history.updated_item_count += result.updated_item_count;
                    outcome.history.changed_thread_count += result.changed_thread_count;
                    state.sanitized_dirs.insert(key.clone(), result);
                    state_changed = true;
                }
                // A failed folder is not recorded and is tried again at the next start.
                Err(error) => modules::logger::log_warn(&format!(
                    "[Codex History Sanitize] Không dọn được lịch sử suy luận của nhà cung cấp ngoài: data_dir={}, error={}",
                    dir.display(),
                    error
                )),
            }
        }

        if let Some(pending) = rollout_pending {
            let retry_files = pending.iter().map(PathBuf::from).collect::<Vec<_>>();
            match super::codex_session_rollout_sanitize::sanitize_official_incompatible_rollout_signatures(
                &dir,
                &retry_files,
            ) {
                Ok((result, backups)) => {
                    outcome.rollout.files_scanned += result.files_scanned;
                    outcome.rollout.files_changed += result.files_changed;
                    outcome.rollout.removed_signatures += result.removed_signatures;
                    outcome.rollout.pending_files.extend(result.pending_files.clone());
                    if !backups.is_empty() {
                        if let Err(error) = write_rollout_signature_backup(&dir, &backups) {
                            modules::logger::log_warn(&format!(
                                "[Codex Rollout Sanitize] Không ghi được bản sao lưu chữ ký: data_dir={}, error={}",
                                dir.display(),
                                error
                            ));
                        }
                    }
                    state.rollout_dirs.insert(
                        key.clone(),
                        CodexRolloutDirState {
                            pending_files: result.pending_files,
                        },
                    );
                    state_changed = true;
                }
                Err(error) => modules::logger::log_warn(&format!(
                    "[Codex Rollout Sanitize] Không dọn được chữ ký trong nhật ký phiên: data_dir={}, error={}",
                    dir.display(),
                    error
                )),
            }
        }
    }

    if state_changed {
        save_one_time_sanitize_state(state_path, &state)?;
    }
    Ok(outcome)
}

/// Profiles to migrate: the default CODEX_HOME and all instance folders.
fn codex_profile_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![modules::codex_account::get_codex_home()];
    if let Ok(store) = modules::codex_instance::load_instance_store() {
        for instance in store.instances {
            let path = PathBuf::from(instance.user_data_dir.trim());
            if path.as_os_str().is_empty() {
                continue;
            }
            dirs.push(path);
        }
    }
    dirs.sort();
    dirs.dedup();
    dirs
}

fn one_time_sanitize_state_path() -> PathBuf {
    modules::account::get_data_dir()
        .unwrap_or_else(|_| {
            crate::modules::data_paths::fallback_data_dir()
        })
        .join(ONE_TIME_MIGRATION_STATE_FILE)
}

fn load_one_time_sanitize_state(path: &Path) -> OneTimeSanitizeState {
    let Ok(content) = fs::read_to_string(path) else {
        return OneTimeSanitizeState::default();
    };
    serde_json::from_str(&content).unwrap_or_default()
}

/// Rollback data of the signature cleaning (list of removed fake signatures).
fn write_rollout_signature_backup(
    data_dir: &Path,
    backups: &[super::codex_session_rollout_sanitize::CodexRolloutSignatureBackup],
) -> Result<(), String> {
    let backup_root = data_dir.join(BACKUP_DIR_NAME);
    fs::create_dir_all(&backup_root).map_err(|error| {
        format!(
            "Không tạo được thư mục sao lưu nhật ký phiên ({}): {}",
            backup_root.display(),
            error
        )
    })?;
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or_default();
    let backup_file = backup_root.join(format!("rollout-signatures-{timestamp}-{}.json", uuid::Uuid::new_v4()));
    let serialized = serde_json::to_vec_pretty(backups)
        .map_err(|error| format!("Không chuyển được bản sao lưu chữ ký nhật ký phiên sang JSON: {}", error))?;
    let temp_path = backup_file.with_extension("json.tmp");
    fs::write(&temp_path, &serialized)
        .map_err(|error| format!("Không ghi được bản sao lưu chữ ký nhật ký phiên ({}): {}", temp_path.display(), error))?;
    fs::rename(&temp_path, &backup_file).map_err(|error| {
        format!(
            "Không cập nhật được bản sao lưu chữ ký nhật ký phiên ({}): {}",
            backup_file.display(),
            error
        )
    })?;
    modules::logger::log_info(&format!(
        "[Codex Rollout Sanitize] Đã ghi bản sao lưu chữ ký: file={}, entries={}",
        backup_file.display(),
        backups.len()
    ));
    Ok(())
}

fn save_one_time_sanitize_state(path: &Path, state: &OneTimeSanitizeState) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            format!(
                "Không tạo được thư mục trạng thái chuyển lịch sử phiên ({}): {}",
                parent.display(),
                error
            )
        })?;
    }
    let serialized = serde_json::to_vec_pretty(state)
        .map_err(|error| format!("Không chuyển được trạng thái chuyển lịch sử phiên sang JSON: {}", error))?;
    let temp_path = path.with_extension("json.tmp");
    fs::write(&temp_path, serialized).map_err(|error| {
        format!(
            "Không ghi được trạng thái chuyển lịch sử phiên ({}): {}",
            temp_path.display(),
            error
        )
    })?;
    fs::rename(&temp_path, path)
        .map_err(|error| format!("Không cập nhật được trạng thái chuyển lịch sử phiên ({}): {}", path.display(), error))
}

/// Cleans third-party reasoning items in all history databases of an instance; can be repeated.
pub fn sanitize_official_incompatible_reasoning_history(
    data_dir: &Path,
) -> Result<CodexSessionHistorySanitizeSummary, String> {
    let _guard = HISTORY_SANITIZE_LOCK
        .lock()
        .map_err(|_| "Khoá dọn lịch sử phiên bị hỏng".to_string())?;

    let databases = history_database_paths(data_dir);
    let mut summary = CodexSessionHistorySanitizeSummary {
        database_count: databases.len(),
        ..Default::default()
    };
    if databases.is_empty() {
        return Ok(summary);
    }

    // The backup is written while scanning, so only the current batch is in memory.
    let mut backup = HistoryBackupWriter::create(data_dir);
    for database in databases {
        let (updated_items, changed_threads) = sanitize_history_database(&database, &mut backup)?;
        summary.updated_item_count += updated_items;
        summary.changed_thread_count += changed_threads;
    }
    if let Some((backup_file, rows, bytes)) = backup.finish()? {
        modules::logger::log_info(&format!(
            "[Codex History Sanitize] Đã ghi bản sao lưu để hoàn lại: file={}, rows={}, bytes={}",
            backup_file.display(),
            rows,
            bytes
        ));
    }
    Ok(summary)
}

/// Candidates: `thread_history_*.sqlite` in the instance folder and in `sqlite/`.
fn history_database_paths(data_dir: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    collect_history_databases(data_dir, &mut paths);
    collect_history_databases(&data_dir.join(SQLITE_DIR_NAME), &mut paths);
    paths.sort();
    paths.dedup();
    paths
}

fn collect_history_databases(dir: &Path, paths: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let matches_stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(|stem| stem.starts_with(HISTORY_DB_STEM));
        let matches_extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            == Some(HISTORY_DB_EXTENSION);
        if matches_stem && matches_extension {
            paths.push(path);
        }
    }
}

fn sanitize_history_database(
    database: &Path,
    backup: &mut HistoryBackupWriter,
) -> Result<(usize, usize), String> {
    let connection = Connection::open(database)
        .map_err(|error| format!("Không mở được cơ sở dữ liệu lịch sử phiên ({}): {}", database.display(), error))?;
    connection
        .busy_timeout(Duration::from_secs(BUSY_TIMEOUT_SECONDS))
        .map_err(|error| {
            format!(
                "Không đặt được busy_timeout cho cơ sở dữ liệu lịch sử phiên ({}): {}",
                database.display(),
                error
            )
        })?;
    if !table_exists(&connection, "thread_items")? {
        // Other tables have a different layout without thread_id, so only the main table is handled.
        return Ok((0, 0));
    }

    // The client writes the kind to item_type; filtering by it skips large fields such as file changes.
    // Without a value fall back to searching the text so nothing is missed.
    let filter = if table_has_column(&connection, "thread_items", "item_type")? {
        "item_type = 'reasoning' OR (item_type = '' AND item_json LIKE '%\"reasoning\"%')"
    } else {
        "item_json LIKE '%\"reasoning\"%'"
    };
    // Page by rowid, so memory does not depend on the number of hits.
    let select_sql = format!(
        "SELECT rowid, thread_id, turn_id, item_id, item_json FROM thread_items \
         WHERE rowid > ?1 AND ({filter}) ORDER BY rowid LIMIT ?2"
    );

    let mut updated_items = 0usize;
    let mut changed_threads = std::collections::HashSet::new();
    let mut last_rowid = i64::MIN;

    loop {
        // Free the statement after each batch, because the UPDATE uses the same connection.
        let batch = {
            let mut statement = connection.prepare(&select_sql).map_err(|error| {
                format!("Không tra cứu được mục lịch sử phiên ({}): {}", database.display(), error)
            })?;
            let rows = statement
                .query_map(
                    rusqlite::params![last_rowid, HISTORY_SANITIZE_BATCH_ROWS as i64],
                    |row| {
                        Ok((
                            row.get::<_, i64>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, String>(2)?,
                            row.get::<_, String>(3)?,
                            row.get::<_, String>(4)?,
                        ))
                    },
                )
                .map_err(|error| {
                    format!("Không đọc được mục lịch sử phiên ({}): {}", database.display(), error)
                })?;
            let mut batch = Vec::new();
            let mut batch_bytes = 0usize;
            for row in rows {
                let row = row.map_err(|error| {
                    format!("Mục lịch sử phiên bị hỏng ({}): {}", database.display(), error)
                })?;
                batch_bytes += row.4.len();
                batch.push(row);
                // The next batch starts at the row or byte limit, so one huge row cannot blow it up.
                if batch.len() >= HISTORY_SANITIZE_BATCH_ROWS
                    || batch_bytes >= HISTORY_SANITIZE_BATCH_BYTES
                {
                    break;
                }
            }
            batch
        };
        let Some((batch_last_rowid, _, _, _, _)) = batch.last() else {
            break;
        };
        last_rowid = *batch_last_rowid;

        // The backup goes to disk row by row; only this batch's rewrites are in memory.
        let mut updates = Vec::new();
        for (rowid, thread_id, turn_id, item_id, original_item_json) in batch {
            let Some(sanitized) = sanitize_history_item_json(&original_item_json) else {
                continue;
            };
            backup.write_row(
                database,
                rowid,
                &thread_id,
                &turn_id,
                &item_id,
                &original_item_json,
            )?;
            updates.push((rowid, thread_id, turn_id, item_id, original_item_json, sanitized));
        }
        if updates.is_empty() {
            continue;
        }

        let transaction = connection.unchecked_transaction().map_err(|error| {
            format!("Không bắt đầu được giao dịch lịch sử phiên ({}): {}", database.display(), error)
        })?;
        let mut applied = 0usize;
        for (rowid, thread_id, turn_id, item_id, original, sanitized) in &updates {
            if update_history_item_if_unchanged(&transaction, *rowid, thread_id, turn_id, item_id, original, sanitized)
                .map_err(|error| format!("Không ghi được mục lịch sử phiên ({} rowid={}): {}", database.display(), rowid, error))?
            {
                applied += 1;
                changed_threads.insert(thread_id.clone());
            }
        }
        transaction.commit().map_err(|error| {
            format!("Không hoàn tất được giao dịch lịch sử phiên ({}): {}", database.display(), error)
        })?;
        updated_items += applied;
    }

    // Close the rows array of this database; the next one gets its own entry.
    backup.close_database()?;

    if updated_items > 0 {
        modules::logger::log_info(&format!(
            "[Codex History Sanitize] Đã dọn lịch sử suy luận của nhà cung cấp ngoài: database={}, updated_items={}, changed_threads={}",
            database.display(),
            updated_items,
            changed_threads.len()
        ));
    }
    Ok((updated_items, changed_threads.len()))
}

// Projection rebuilds may reuse rowids between the scan and write transaction.
// Match both logical identity and the original bytes, never just the physical row.
fn update_history_item_if_unchanged(
    connection: &Connection, rowid: i64, thread_id: &str, turn_id: &str,
    item_id: &str, original: &str, sanitized: &str,
) -> rusqlite::Result<bool> {
    connection.execute(
        "UPDATE thread_items SET item_json = ?1 WHERE rowid = ?2 AND thread_id = ?3 AND turn_id = ?4 AND item_id = ?5 AND item_json = ?6",
        rusqlite::params![sanitized, rowid, thread_id, turn_id, item_id, original],
    ).map(|count| count == 1)
}

/// Backup of the changed rows for a manual rollback, instead of a snapshot of a database of several GB.
///
/// Written while scanning, in the same layout as before:
/// `{ "migration": ..., "created_at_ms": ..., "databases": [ { "path": ..., "rows": [ ... ] } ] }`.
struct HistoryBackupWriter {
    backup_root: PathBuf,
    backup_file: PathBuf,
    temp_path: PathBuf,
    timestamp_ms: u128,
    writer: Option<BufWriter<fs::File>>,
    database_open: bool,
    databases_written: usize,
    rows_written: usize,
    bytes_written: u64,
    finished: bool,
}

#[derive(Debug, Serialize)]
struct HistoryBackupRow<'a> {
    rowid: i64,
    thread_id: &'a str,
    turn_id: &'a str,
    item_id: &'a str,
    item_json: &'a str,
}

impl HistoryBackupWriter {
    fn create(data_dir: &Path) -> Self {
        let backup_root = data_dir.join(BACKUP_DIR_NAME);
        let timestamp_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis())
            .unwrap_or_default();
        let backup_file = backup_root.join(format!("sanitize-{timestamp_ms}-{}.json", uuid::Uuid::new_v4()));
        let temp_path = backup_file.with_extension("json.tmp");
        Self {
            backup_root,
            backup_file,
            temp_path,
            timestamp_ms,
            writer: None,
            database_open: false,
            databases_written: 0,
            rows_written: 0,
            bytes_written: 0,
            finished: false,
        }
    }

    /// Create the file at the first write, so no empty backup is left.
    fn writer(&mut self) -> Result<&mut BufWriter<fs::File>, String> {
        if self.writer.is_none() {
            fs::create_dir_all(&self.backup_root).map_err(|error| {
                format!(
                    "Không tạo được thư mục sao lưu lịch sử phiên ({}): {}",
                    self.backup_root.display(),
                    error
                )
            })?;
            let file = fs::File::create(&self.temp_path).map_err(|error| {
                format!(
                    "Không tạo được tệp sao lưu lịch sử phiên ({}): {}",
                    self.temp_path.display(),
                    error
                )
            })?;
            let mut writer = BufWriter::new(file);
            let header = format!(
                "{{\"migration\":{},\"created_at_ms\":{},\"databases\":[",
                serde_json::to_string(ONE_TIME_MIGRATION_ID)
                    .map_err(|error| format!("Không chuyển được mã sao lưu lịch sử phiên sang JSON: {}", error))?,
                self.timestamp_ms
            );
            writer
                .write_all(header.as_bytes())
                .map_err(|error| format!("Không ghi được bản sao lưu lịch sử phiên: {}", error))?;
            self.writer = Some(writer);
        }
        self.writer
            .as_mut()
            .ok_or_else(|| "Bộ ghi sao lưu lịch sử phiên chưa sẵn sàng".to_string())
    }

    fn write_row(
        &mut self,
        database: &Path,
        rowid: i64,
        thread_id: &str,
        turn_id: &str,
        item_id: &str,
        original_item_json: &str,
    ) -> Result<(), String> {
        // Serialize only this row, without cloning the source text.
        let row_json = serde_json::to_string(&HistoryBackupRow {
            rowid,
            thread_id,
            turn_id,
            item_id,
            item_json: original_item_json,
        })
        .map_err(|error| format!("Không chuyển được bản sao lưu lịch sử phiên sang JSON: {}", error))?;
        let payload = if self.database_open {
            format!(",{}", row_json)
        } else {
            let separator = if self.databases_written > 0 { "," } else { "" };
            let path_json = serde_json::to_string(&database.to_string_lossy().to_string())
                .map_err(|error| format!("Không chuyển được đường dẫn sao lưu lịch sử phiên sang JSON: {}", error))?;
            format!(
                "{}{{\"path\":{},\"rows\":[{}",
                separator, path_json, row_json
            )
        };
        let payload_bytes = payload.len() as u64;
        {
            let writer = self.writer()?;
            writer
                .write_all(payload.as_bytes())
                .map_err(|error| format!("Không ghi được bản sao lưu lịch sử phiên: {}", error))?;
        }
        self.database_open = true;
        self.rows_written += 1;
        self.bytes_written += payload_bytes;
        Ok(())
    }

    fn close_database(&mut self) -> Result<(), String> {
        if !self.database_open {
            return Ok(());
        }
        {
            let writer = self.writer()?;
            writer
                .write_all(b"]}")
                .map_err(|error| format!("Không ghi được bản sao lưu lịch sử phiên: {}", error))?;
        }
        self.database_open = false;
        self.databases_written += 1;
        Ok(())
    }

    /// Finishes and saves atomically; without any changed row it returns `None` and leaves no file.
    fn finish(mut self) -> Result<Option<(PathBuf, usize, u64)>, String> {
        if self.writer.is_none() {
            self.finished = true;
            return Ok(None);
        }
        self.close_database()?;
        {
            let writer = self
                .writer
                .as_mut()
                .ok_or_else(|| "Bộ ghi sao lưu lịch sử phiên chưa sẵn sàng".to_string())?;
            writer
                .write_all(b"]}\n")
                .map_err(|error| format!("Không ghi được bản sao lưu lịch sử phiên: {}", error))?;
            writer
                .flush()
                .map_err(|error| format!("Không đẩy được bản sao lưu lịch sử phiên xuống ổ đĩa: {}", error))?;
        }
        self.writer = None;
        fs::rename(&self.temp_path, &self.backup_file).map_err(|error| {
            format!(
                "Không cập nhật được bản sao lưu lịch sử phiên ({}): {}",
                self.backup_file.display(),
                error
            )
        })?;
        self.finished = true;
        Ok(Some((
            self.backup_file.clone(),
            self.rows_written,
            self.bytes_written,
        )))
    }
}

impl Drop for HistoryBackupWriter {
    fn drop(&mut self) {
        if !self.finished {
            // Do not leave half a backup file after a failure.
            self.writer = None;
            let _ = fs::remove_file(&self.temp_path);
        }
    }
}

/// Empties `content` of a third-party reasoning item and removes an `encrypted_content` that is not a GPT Fernet token.
/// Returns `None` for an item in the official form.
fn sanitize_history_item_json(item_json: &str) -> Option<String> {
    let mut value: Value = serde_json::from_str(item_json).ok()?;
    let object = value.as_object_mut()?;
    if object.get("type").and_then(Value::as_str) != Some("reasoning") {
        return None;
    }

    let mut changed = false;
    let has_visible_content = object
        .get("content")
        .and_then(Value::as_array)
        .is_some_and(|content| !content.is_empty());
    if has_visible_content {
        // When content holds typed reasoning_text parts and summary is empty,
        // preserve them as summary_text so both GPT and DeepSeek replay stay usable.
        let summary_empty = object.get("summary").is_none_or(|summary| {
            summary.is_null() || summary.as_array().is_some_and(Vec::is_empty)
        });
        if summary_empty {
            if let Some(parts) = object.get("content").and_then(Value::as_array) {
                if !parts.is_empty()
                    && parts
                        .iter()
                        .all(|part| part["type"] == "reasoning_text" && part["text"].is_string())
                {
                    let promoted: Vec<Value> = parts
                        .iter()
                        .map(|part| serde_json::json!({"type": "summary_text", "text": part["text"]}))
                        .collect();
                    object.insert("summary".to_string(), Value::Array(promoted));
                }
            }
        }
        object.insert("content".to_string(), Value::Array(Vec::new()));
        changed = true;
    }

    let invalid_encrypted_content = match object.get("encrypted_content") {
        Some(Value::String(raw)) => {
            !crate::modules::codex_local_access::is_valid_gpt_reasoning_signature(raw)
        }
        Some(_) => true,
        None => false,
    };
    if invalid_encrypted_content {
        object.remove("encrypted_content");
        changed = true;
    }

    if !changed {
        return None;
    }
    serde_json::to_string(&value).ok()
}

fn table_exists(connection: &Connection, table: &str) -> Result<bool, String> {
    let count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [table],
            |row| row.get(0),
        )
        .map_err(|error| format!("Không đọc được cấu trúc bảng SQLite (table={}): {}", table, error))?;
    Ok(count > 0)
}

fn table_has_column(connection: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let mut statement = connection
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|error| format!("Không đọc được cấu trúc bảng SQLite (table={}): {}", table, error))?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|error| format!("Không đọc được cấu trúc bảng SQLite (table={}): {}", table, error))?;
    for name in rows {
        let name =
            name.map_err(|error| format!("Không đọc được cấu trúc bảng SQLite (table={}): {}", table, error))?;
        if name == column {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn sanitize_compare_and_swap_preserves_reused_rowid_and_new_content() {
        let dir = make_temp_dir("codex-history-sanitize-cas");
        let path = create_history_db(&dir);
        let connection = Connection::open(&path).unwrap();
        let concurrent = Connection::open(&path).unwrap();
        let original = r#"{"type":"reasoning","content":["old"]}"#;
        let sanitized = r#"{"type":"reasoning","content":[]}"#;
        insert_item(&connection, "thread-1", "item-1", original);
        let rowid: i64 = connection.query_row("SELECT rowid FROM thread_items", [], |row| row.get(0)).unwrap();
        concurrent.execute("DELETE FROM thread_items", []).unwrap();
        insert_item(&concurrent, "new-thread", "new-item", original);
        assert!(!update_history_item_if_unchanged(&connection, rowid, "thread-1", "turn-1", "item-1", original, sanitized).unwrap());
        concurrent.execute("UPDATE thread_items SET thread_id='thread-1',item_id='item-1',item_json='new client content'", []).unwrap();
        assert!(!update_history_item_if_unchanged(&connection, rowid, "thread-1", "turn-1", "item-1", original, sanitized).unwrap());
        let actual: String = connection.query_row("SELECT item_json FROM thread_items", [], |row| row.get(0)).unwrap();
        assert_eq!(actual, "new client content");
        assert!(update_history_item_if_unchanged(&connection, rowid, "thread-1", "turn-1", "item-1", &actual, sanitized).unwrap());
        drop(concurrent); drop(connection);
        fs::remove_dir_all(dir).unwrap();
    }

    fn make_temp_dir(prefix: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("{}-{}-{}", prefix, std::process::id(), unique));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("cleanup");
        }
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn create_history_db(dir: &Path) -> PathBuf {
        let path = dir.join("thread_history_1.sqlite");
        let connection = Connection::open(&path).expect("open db");
        connection
            .execute_batch(
                "CREATE TABLE thread_items (
                    thread_id TEXT NOT NULL,
                    turn_id TEXT NOT NULL,
                    item_id TEXT NOT NULL,
                    rollout_ordinal INTEGER NOT NULL,
                    created_at_ms INTEGER NOT NULL,
                    item_json TEXT NOT NULL,
                    item_type TEXT NOT NULL DEFAULT '',
                    updated_at_ordinal INTEGER NOT NULL DEFAULT 0,
                    PRIMARY KEY (thread_id, turn_id, item_id)
                );",
            )
            .expect("create table");
        path
    }

    fn insert_item(connection: &Connection, thread: &str, item_id: &str, item_json: &str) {
        insert_typed_item(connection, thread, item_id, item_json, "reasoning");
    }

    fn insert_typed_item(
        connection: &Connection,
        thread: &str,
        item_id: &str,
        item_json: &str,
        item_type: &str,
    ) {
        connection
            .execute(
                "INSERT INTO thread_items (thread_id, turn_id, item_id, rollout_ordinal, created_at_ms, item_json, item_type)
                 VALUES (?1, 'turn-1', ?2, 0, 0, ?3, ?4)",
                rusqlite::params![thread, item_id, item_json, item_type],
            )
            .expect("insert item");
    }

    fn backup_files(dir: &Path) -> Vec<PathBuf> {
        let mut files = fs::read_dir(dir.join(BACKUP_DIR_NAME))
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.path())
                    .filter(|path| path.is_file())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        files.sort();
        files
    }

    #[test]
    fn clears_third_party_reasoning_content_and_is_idempotent() {
        let dir = make_temp_dir("codex-history-sanitize-test");
        let backup_root = dir.join(BACKUP_DIR_NAME);
        fs::create_dir_all(&backup_root).unwrap();
        let previous = ["rollout-signatures-1.json", "sanitize-1.json", "sanitize-2.json"];
        for name in previous {
            fs::write(backup_root.join(name), name).unwrap();
        }
        let db = create_history_db(&dir);
        let connection = Connection::open(&db).expect("open db");
        insert_item(
            &connection,
            "thread-1",
            "item-1",
            r#"{"type":"reasoning","id":"r1","summary":[],"content":["thinking text"]}"#,
        );
        insert_item(
            &connection,
            "thread-1",
            "item-2",
            r#"{"type":"reasoning","id":"r2","summary":["done"],"content":[]}"#,
        );
        insert_item(
            &connection,
            "thread-2",
            "item-3",
            r#"{"type":"agentMessage","id":"m1","text":"hello"}"#,
        );
        drop(connection);

        let first = sanitize_official_incompatible_reasoning_history(&dir).expect("sanitize");
        assert_eq!(first.database_count, 1);
        assert_eq!(first.updated_item_count, 1);
        assert_eq!(first.changed_thread_count, 1);

        let connection = Connection::open(&db).expect("reopen db");
        let updated: String = connection
            .query_row(
                "SELECT item_json FROM thread_items WHERE item_id = 'item-1'",
                [],
                |row| row.get(0),
            )
            .expect("read updated item");
        assert_eq!(
            updated,
            r#"{"content":[],"id":"r1","summary":[],"type":"reasoning"}"#
        );
        let untouched: String = connection
            .query_row(
                "SELECT item_json FROM thread_items WHERE item_id = 'item-3'",
                [],
                |row| row.get(0),
            )
            .expect("read untouched item");
        assert!(untouched.contains("agentMessage"));
        drop(connection);

        let second = sanitize_official_incompatible_reasoning_history(&dir).expect("sanitize again");
        assert_eq!(second.updated_item_count, 0);
        assert!(!second.changed_anything());

        let backups = backup_files(&dir);
        assert_eq!(backups.len(), previous.len() + 1);
        for name in previous {
            assert_eq!(fs::read_to_string(backup_root.join(name)).unwrap(), name);
        }
        let fresh = backups.iter()
            .find(|path| !previous.contains(&path.file_name().unwrap().to_str().unwrap()))
            .unwrap();
        let payload: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(fresh).expect("read backup"))
                .expect("parse backup");
        write_rollout_signature_backup(&dir, &[]).unwrap();
        assert_eq!(backup_files(&dir).len(), previous.len() + 2);
        for name in previous {
            assert_eq!(fs::read_to_string(backup_root.join(name)).unwrap(), name);
        }
        assert!(fresh.is_file());
        assert_eq!(
            payload["databases"][0]["rows"][0]["item_json"].as_str(),
            Some(r#"{"type":"reasoning","id":"r1","summary":[],"content":["thinking text"]}"#),
            "the backup must keep the original content of changed rows for rollback"
        );
    }

    #[test]
    fn sanitizes_rows_spanning_multiple_batches() {
        let dir = make_temp_dir("codex-history-sanitize-batches");
        let db = create_history_db(&dir);
        let connection = Connection::open(&db).expect("open db");
        let total = HISTORY_SANITIZE_BATCH_ROWS + 25;
        for index in 0..total {
            let item_json = format!(
                r#"{{"type":"reasoning","id":"r{index}","summary":[],"content":["thinking {index}"]}}"#
            );
            insert_item(
                &connection,
                "thread-1",
                &format!("item-{index}"),
                &item_json,
            );
        }
        drop(connection);

        let summary = sanitize_official_incompatible_reasoning_history(&dir).expect("sanitize");
        assert_eq!(summary.updated_item_count, total, "paging across batches must not skip rows");
        assert_eq!(summary.changed_thread_count, 1);

        let connection = Connection::open(&db).expect("reopen db");
        let lingering: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM thread_items WHERE item_json LIKE '%thinking %'",
                [],
                |row| row.get(0),
            )
            .expect("count lingering reasoning content");
        assert_eq!(lingering, 0);
        let sanitized: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM thread_items WHERE item_json LIKE '%\"content\":[]%'",
                [],
                |row| row.get(0),
            )
            .expect("count sanitized rows");
        assert_eq!(sanitized, total as i64);
        drop(connection);

        let backups = backup_files(&dir);
        assert_eq!(backups.len(), 1);
        let payload: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&backups[0]).expect("read backup"))
                .expect("parse backup");
        let rows = payload["databases"][0]["rows"]
            .as_array()
            .expect("backup rows");
        assert_eq!(rows.len(), total, "the backup must record every changed row");
    }

    #[test]
    fn ignores_directories_without_history_databases() {
        let dir = make_temp_dir("codex-history-sanitize-empty");
        let summary = sanitize_official_incompatible_reasoning_history(&dir).expect("sanitize");
        assert_eq!(summary.database_count, 0);
        assert_eq!(summary.updated_item_count, 0);
        assert!(backup_files(&dir).is_empty(), "no backup is written when nothing changes");
    }

    #[test]
    fn sanitizes_reasoning_rows_with_empty_item_type() {
        let dir = make_temp_dir("codex-history-sanitize-empty-type");
        let db = create_history_db(&dir);
        let connection = Connection::open(&db).expect("open db");
        insert_typed_item(
            &connection,
            "thread-1",
            "item-1",
            r#"{"type":"reasoning","id":"r1","summary":[],"content":["thinking text"]}"#,
            "",
        );
        insert_item(
            &connection,
            "thread-1",
            "item-2",
            r#"{"type":"agentMessage","id":"m1","text":"keep me"}"#,
        );
        drop(connection);

        let summary = sanitize_official_incompatible_reasoning_history(&dir).expect("sanitize");
        assert_eq!(
            summary.updated_item_count, 1,
            "an empty item_type must still match by JSON"
        );
    }

    #[test]
    fn one_time_migration_runs_once_per_profile_dir() {
        let dir = make_temp_dir("codex-history-migration");
        let state_path = dir.join("state").join(ONE_TIME_MIGRATION_STATE_FILE);
        let default_dir = dir.join("default");
        fs::create_dir_all(&default_dir).expect("create default dir");
        let db = create_history_db(&default_dir);
        let connection = Connection::open(&db).expect("open db");
        insert_item(
            &connection,
            "thread-1",
            "item-1",
            r#"{"type":"reasoning","id":"r1","summary":[],"content":["thinking text"]}"#,
        );
        drop(connection);

        let first = run_one_time_sanitize_with(&state_path, vec![default_dir.clone()])
            .expect("first migration");
        assert_eq!(first.history.updated_item_count, 1);

        // A second run finds the folder recorded and does not scan it.
        let second = run_one_time_sanitize_with(&state_path, vec![default_dir.clone()])
            .expect("second migration");
        assert_eq!(second.history.database_count, 0);
        assert_eq!(second.history.updated_item_count, 0);

        // A folder added later is done once.
        let instance_dir = dir.join("instance");
        fs::create_dir_all(&instance_dir).expect("create instance dir");
        create_history_db(&instance_dir);
        let connection =
            Connection::open(instance_dir.join("thread_history_1.sqlite")).expect("open db");
        insert_item(
            &connection,
            "thread-2",
            "item-2",
            r#"{"type":"reasoning","id":"r2","summary":[],"content":["other thinking"]}"#,
        );
        drop(connection);
        let third = run_one_time_sanitize_with(&state_path, vec![default_dir, instance_dir])
            .expect("third migration");
        assert_eq!(third.history.updated_item_count, 1);
    }

    #[test]
    fn one_time_migration_state_resets_when_migration_id_changes() {
        let dir = make_temp_dir("codex-history-migration-reset");
        let state_path = dir.join(ONE_TIME_MIGRATION_STATE_FILE);
        let profile_dir = dir.join("default");
        fs::create_dir_all(&profile_dir).expect("create profile dir");
        create_history_db(&profile_dir);
        let connection =
            Connection::open(profile_dir.join("thread_history_1.sqlite")).expect("open db");
        insert_item(
            &connection,
            "thread-1",
            "item-1",
            r#"{"type":"reasoning","id":"r1","summary":[],"content":["thinking text"]}"#,
        );
        drop(connection);

        run_one_time_sanitize_with(&state_path, vec![profile_dir.clone()])
            .expect("first migration");
        let mut state = load_one_time_sanitize_state(&state_path);
        state.migration = "legacy".to_string();
        save_one_time_sanitize_state(&state_path, &state).expect("save legacy state");

        let rerun = run_one_time_sanitize_with(&state_path, vec![profile_dir])
            .expect("migration after id change");
        assert_eq!(rerun.history.database_count, 1);
        assert_eq!(
            rerun.history.updated_item_count, 0,
            "history is already sanitized, so a second run changes nothing"
        );
    }

    #[test]
    fn one_time_migration_preserves_idle_and_active_rollout_bytes() {
        let dir = make_temp_dir("codex-rollout-migration");
        let state_path = dir.join(ONE_TIME_MIGRATION_STATE_FILE);
        let profile_dir = dir.join("default");
        let session_dir = profile_dir
            .join("sessions")
            .join("2026")
            .join("09")
            .join("14");
        fs::create_dir_all(&session_dir).expect("create session dir");
        let idle_rollout = session_dir.join("rollout-idle.jsonl");
        fs::write(
            &idle_rollout,
            "{\"ordinal\":11,\"payload\":{\"type\":\"reasoning\",\"id\":\"r1\",\"encrypted_content\":\"bf0ff0e2-ffac-4bf0-a39a-80b340896e1c-0\"}}\n",
        )
        .expect("write rollout");
        let active_rollout = session_dir.join("rollout-active.jsonl");
        fs::write(
            &active_rollout,
            "{\"ordinal\":11,\"payload\":{\"type\":\"reasoning\",\"id\":\"r2\",\"encrypted_content\":\"73cbd22c-9f79-439f-b5a3-001d40bb4a80-0\"}}\n",
        )
        .expect("write rollout");
        let idle_modified_at = std::time::SystemTime::now() - Duration::from_secs(3600);
        crate::modules::codex_session_file_time::restore_modified_time(
            &idle_rollout,
            Some(idle_modified_at),
        )
        .expect("backdate idle rollout");

        let outcome =
            run_one_time_sanitize_with(&state_path, vec![profile_dir.clone()]).expect("migration");

        assert_eq!(outcome.rollout.files_changed, 0);
        assert_eq!(outcome.rollout.removed_signatures, 0);
        assert_eq!(outcome.rollout.pending_files.len(), 1);
        let cleaned = fs::read_to_string(&idle_rollout).expect("read cleaned rollout");
        assert!(cleaned.contains("encrypted_content"));
        let deferred = fs::read_to_string(&active_rollout).expect("read active rollout");
        assert!(
            deferred.contains("encrypted_content"),
            "active session logs wait for the next start"
        );

        // The state lists pending files, and a finished folder is not fully scanned again.
        let state = load_one_time_sanitize_state(&state_path);
        let rollout_state = state
            .rollout_dirs
            .get(&profile_dir.to_string_lossy().to_string())
            .expect("rollout state");
        assert_eq!(rollout_state.pending_files.len(), 1);
        let second = run_one_time_sanitize_with(&state_path, vec![profile_dir]).expect("second");
        assert_eq!(second.rollout.files_scanned, 1, "only pending files are retried");
    }

    #[test]
    fn sanitizes_items_inside_sqlite_subdirectory() {
        let dir = make_temp_dir("codex-history-sanitize-subdir");
        let sqlite_dir = dir.join(SQLITE_DIR_NAME);
        fs::create_dir_all(&sqlite_dir).expect("create sqlite dir");
        let db = sqlite_dir.join("thread_history_2.sqlite");
        let connection = Connection::open(&db).expect("open db");
        connection
            .execute_batch(
                "CREATE TABLE thread_items (
                    thread_id TEXT NOT NULL,
                    turn_id TEXT NOT NULL,
                    item_id TEXT NOT NULL,
                    rollout_ordinal INTEGER NOT NULL,
                    created_at_ms INTEGER NOT NULL,
                    item_json TEXT NOT NULL,
                    item_type TEXT NOT NULL DEFAULT '',
                    updated_at_ordinal INTEGER NOT NULL DEFAULT 0,
                    PRIMARY KEY (thread_id, turn_id, item_id)
                );",
            )
            .expect("create table");
        insert_item(
            &connection,
            "thread-9",
            "item-9",
            r#"{"type":"reasoning","id":"r9","summary":[],"content":[{"type":"reasoning_text","text":"x"}]}"#,
        );
        drop(connection);

        let summary = sanitize_official_incompatible_reasoning_history(&dir).expect("sanitize");
        assert_eq!(summary.updated_item_count, 1);
        let connection = Connection::open(&db).expect("reopen");
        let updated: String = connection
            .query_row(
                "SELECT item_json FROM thread_items WHERE item_id = 'item-9'",
                [],
                |row| row.get(0),
            )
            .expect("read item");
        assert!(updated.contains(r#""content":[]"#));
        assert!(updated.contains(r#""summary_text""#));
    }

    #[test]
    fn strips_invalid_third_party_encrypted_content_while_keeping_valid_gpt_fernet_and_compaction() {
        use base64::Engine;

        let mut fernet = vec![0x42u8; 73];
        fernet[0] = 0x80;
        fernet[1..9].fill(0);
        let valid_gpt = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(fernet);

        let dir = make_temp_dir("codex-history-sanitize-signatures");
        let db = create_history_db(&dir);
        let connection = Connection::open(&db).expect("open db");
        insert_item(
            &connection,
            "thread-1",
            "deepseek-placeholder",
            r#"{"type":"reasoning","id":"rs_1","summary":[],"content":[],"encrypted_content":"bf0ff0e2-ffac-4bf0-a39a-80b340896e1c-0"}"#,
        );
        insert_item(
            &connection,
            "thread-1",
            "claude-sig",
            r#"{"type":"reasoning","id":"rs_2","summary":[],"content":[],"encrypted_content":"claude-redacted-thinking:opaque"}"#,
        );
        insert_item(
            &connection,
            "thread-1",
            "valid-gpt",
            &format!(
                r#"{{"type":"reasoning","id":"rs_3","summary":[],"content":[],"encrypted_content":"{valid_gpt}"}}"#
            ),
        );
        insert_typed_item(
            &connection,
            "thread-1",
            "compaction-item",
            r#"{"type":"compaction","id":"cmp_1","encrypted_content":"opaque-compaction"}"#,
            "compaction",
        );
        drop(connection);

        let summary = sanitize_official_incompatible_reasoning_history(&dir).expect("sanitize");
        assert_eq!(summary.updated_item_count, 2);

        let connection = Connection::open(&db).expect("reopen");
        for id in ["deepseek-placeholder", "claude-sig"] {
            let item: Value = serde_json::from_str(
                &connection
                    .query_row(
                        "SELECT item_json FROM thread_items WHERE item_id = ?1",
                        [id],
                        |row| row.get::<_, String>(0),
                    )
                    .unwrap(),
            )
            .unwrap();
            assert!(item.get("encrypted_content").is_none(), "{id} should strip foreign signature");
        }
        let gpt_item: Value = serde_json::from_str(
            &connection
                .query_row(
                    "SELECT item_json FROM thread_items WHERE item_id = 'valid-gpt'",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .unwrap(),
        )
        .unwrap();
        assert_eq!(gpt_item["encrypted_content"], valid_gpt);
        let compaction_item: Value = serde_json::from_str(
            &connection
                .query_row(
                    "SELECT item_json FROM thread_items WHERE item_id = 'compaction-item'",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .unwrap(),
        )
        .unwrap();
        assert_eq!(compaction_item["encrypted_content"], "opaque-compaction");
    }
}
