//! On-demand, read-only Claude Code usage scan. Retains numeric metadata only.
//! Transcript copies and streaming snapshots are deduplicated by response ID.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Local, TimeZone};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::claude_pricing::{claude_cost, ClaudeTokens};

const MAX_FILES: usize = 8_000;
const MAX_REQUESTS: usize = 100_000;
const MAX_SCAN_BYTES: u64 = 256 * 1024 * 1024;
const MAX_LINE_BYTES: usize = 2 * 1024 * 1024;
const MAX_DEPTH: usize = 8;
const MAX_SAFE_COUNT: u64 = 9_007_199_254_740_991;
const MAX_TIME: Duration = Duration::from_secs(8);
/// Hours are only listed for ranges about a day long.
const HOURLY_RANGE_SECS: i64 = 26 * 3_600;

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageQuery {
    pub from_timestamp: Option<i64>,
    pub to_timestamp: Option<i64>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageTotals {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cached_input_tokens: u64,
    pub cache_write_tokens: u64,
    pub total_tokens: u64,
}

impl UsageTotals {
    fn add(&mut self, other: &Self) -> Result<(), String> {
        fn checked(a: u64, b: u64) -> Result<u64, String> {
            a.checked_add(b).filter(|n| *n <= MAX_SAFE_COUNT)
                .ok_or_else(|| "Số liệu token vượt giới hạn số nguyên an toàn.".to_string())
        }
        self.input_tokens = checked(self.input_tokens, other.input_tokens)?;
        self.output_tokens = checked(self.output_tokens, other.output_tokens)?;
        self.cached_input_tokens = checked(self.cached_input_tokens, other.cached_input_tokens)?;
        self.cache_write_tokens = checked(self.cache_write_tokens, other.cache_write_tokens)?;
        self.total_tokens = checked(self.total_tokens, other.total_tokens)?;
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionUsage {
    pub session_id: String,
    pub model: String,
    pub last_timestamp: i64,
    pub request_count: usize,
    pub totals: UsageTotals,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelUsage {
    pub model: String,
    pub request_count: usize,
    pub totals: UsageTotals,
    /// API list price. Absent when the price of the model is not known.
    pub estimated_cost_usd: Option<f64>,
    pub cache_savings_usd: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageBucket {
    /// A local day (`2026-12-27`), or the Unix time at which an hour starts.
    pub key: String,
    pub model: String,
    pub total_tokens: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageReport {
    pub totals: UsageTotals,
    pub request_count: usize,
    pub session_count: usize,
    pub records_found: usize,
    pub sessions: Vec<SessionUsage>,
    pub by_model: Vec<ModelUsage>,
    pub by_day: Vec<UsageBucket>,
    pub by_hour: Vec<UsageBucket>,
    pub files_scanned: usize,
    pub roots_found: usize,
    pub partial: bool,
    pub warning_count: usize,
    pub scanned_at: u64,
}

#[derive(Clone)]
struct RequestUsage {
    session_id: String,
    model: String,
    timestamp: i64,
    fresh_input: u64,
    output: u64,
    cache_read: u64,
    cache_write: u64,
    /// The part of `cache_write` that is kept for an hour.
    cache_write_long: u64,
}

impl RequestUsage {
    fn cost(&self) -> Option<(f64, f64)> {
        let long = self.cache_write_long.min(self.cache_write);
        claude_cost(&self.model, ClaudeTokens {
            fresh_input: self.fresh_input,
            output: self.output,
            cache_read: self.cache_read,
            cache_write: self.cache_write - long,
            cache_write_long: long,
        })
    }
    fn totals(&self) -> Result<UsageTotals, String> {
        let input = self.fresh_input.checked_add(self.cache_read)
            .and_then(|value| value.checked_add(self.cache_write))
            .filter(|value| *value <= MAX_SAFE_COUNT).ok_or("Số token đầu vào quá lớn.")?;
        let total = input.checked_add(self.output).filter(|value| *value <= MAX_SAFE_COUNT)
            .ok_or("Tổng token quá lớn.")?;
        Ok(UsageTotals { input_tokens: input, output_tokens: self.output,
            cached_input_tokens: self.cache_read, cache_write_tokens: self.cache_write, total_tokens: total })
    }
    fn merge_snapshot(&mut self, incoming: Self) {
        // Streaming snapshots are cumulative for one response, never additive.
        self.fresh_input = self.fresh_input.max(incoming.fresh_input);
        self.output = self.output.max(incoming.output);
        self.cache_read = self.cache_read.max(incoming.cache_read);
        self.cache_write = self.cache_write.max(incoming.cache_write);
        self.cache_write_long = self.cache_write_long.max(incoming.cache_write_long);
        self.timestamp = self.timestamp.min(incoming.timestamp);
    }
}

fn string(value: &Value) -> Option<&str> {
    value.as_str().filter(|s| !s.is_empty() && s.len() <= 512 && !s.chars().any(char::is_control))
}

fn counter(usage: &Value, key: &str, required: bool) -> Result<u64, ()> {
    match usage.get(key) {
        None | Some(Value::Null) if !required => Ok(0),
        Some(value) => value.as_u64().filter(|n| *n <= MAX_SAFE_COUNT).ok_or(()),
        None => Err(()),
    }
}

fn parse_record(line: &[u8], fallback_session: &str) -> Result<Option<(String, RequestUsage)>, ()> {
    let value: Value = serde_json::from_slice(line).map_err(|_| ())?;
    if value["type"].as_str() != Some("assistant") { return Ok(None); }
    let message = &value["message"];
    let Some(usage) = message.get("usage").filter(|v| v.is_object()) else { return Ok(None); };
    let id = string(&message["id"]).map(|id| format!("message:{id}"))
        .or_else(|| string(&value["requestId"]).map(|id| format!("request:{id}")))
        .or_else(|| string(&value["uuid"]).map(|id| format!("uuid:{id}"))).ok_or(())?;
    let timestamp = string(&value["timestamp"])
        .and_then(|raw| DateTime::parse_from_rfc3339(raw).ok()).map(|date| date.timestamp()).ok_or(())?;
    let request = RequestUsage {
        session_id: string(&value["sessionId"]).unwrap_or(fallback_session).to_owned(),
        model: string(&message["model"]).unwrap_or("không rõ mô hình").to_owned(),
        timestamp, fresh_input: counter(usage, "input_tokens", true)?,
        output: counter(usage, "output_tokens", true)?,
        cache_read: counter(usage, "cache_read_input_tokens", false)?,
        cache_write: counter(usage, "cache_creation_input_tokens", false)?,
        cache_write_long: counter(&usage["cache_creation"], "ephemeral_1h_input_tokens", false)?,
    };
    request.totals().map_err(|_| ())?;
    Ok(Some((id, request)))
}

fn local_day(timestamp: i64) -> Option<String> {
    Local.timestamp_opt(timestamp, 0).single().map(|time| time.format("%Y-%m-%d").to_string())
}

/// Rows without a known price leave the total unknown only when no row has one.
fn add_cost(sum: &mut Option<f64>, value: Option<f64>) {
    if let Some(value) = value { *sum = Some(sum.unwrap_or_default() + value); }
}

fn buckets(map: BTreeMap<(String, String), u64>) -> Vec<UsageBucket> {
    map.into_iter().map(|((key, model), total_tokens)| UsageBucket { key, model, total_tokens }).collect()
}

fn warn(report: &mut UsageReport) { report.partial = true; report.warning_count += 1; }

fn discover(root: &Path, path: &Path, depth: usize, files: &mut Vec<(PathBuf, SystemTime)>, report: &mut UsageReport, started: Instant) {
    if depth > MAX_DEPTH || files.len() >= MAX_FILES || started.elapsed() > MAX_TIME { warn(report); return; }
    let Ok(entries) = fs::read_dir(path) else { warn(report); return; };
    for entry in entries {
        if files.len() >= MAX_FILES || started.elapsed() > MAX_TIME { warn(report); break; }
        let Ok(entry) = entry else { warn(report); continue; };
        let Ok(kind) = entry.file_type() else { warn(report); continue; };
        if kind.is_symlink() { continue; }
        let entry_path = entry.path();
        // Also reject Windows junctions/reparse targets outside the chosen projects root.
        let Ok(canonical) = entry_path.canonicalize() else { warn(report); continue; };
        if !canonical.starts_with(root) { continue; }
        if kind.is_dir() {
            discover(root, &canonical, depth + 1, files, report, started);
        } else if kind.is_file() && canonical.extension().is_some_and(|ext| ext == "jsonl") {
            let modified = entry.metadata().and_then(|meta| meta.modified()).unwrap_or(UNIX_EPOCH);
            files.push((canonical, modified));
        }
    }
}

/// Bounded line reader: a malformed giant transcript line never allocates its full size.
fn read_line(reader: &mut impl BufRead, buffer: &mut Vec<u8>) -> std::io::Result<(usize, bool)> {
    buffer.clear();
    let mut bytes = 0;
    let mut oversized = false;
    loop {
        let (consumed, end) = {
            let available = reader.fill_buf()?;
            if available.is_empty() { return Ok((bytes, oversized)); }
            let consumed = available.iter().position(|c| *c == b'\n').map_or(available.len(), |i| i + 1);
            if buffer.len().saturating_add(consumed) <= MAX_LINE_BYTES && !oversized {
                buffer.extend_from_slice(&available[..consumed]);
            } else { oversized = true; buffer.clear(); }
            (consumed, available[consumed - 1] == b'\n')
        };
        reader.consume(consumed);
        bytes += consumed;
        if end || oversized { return Ok((bytes, oversized)); }
    }
}

pub fn query_roots(roots: &[PathBuf], query: UsageQuery) -> Result<UsageReport, String> {
    if query.from_timestamp.zip(query.to_timestamp).is_some_and(|(from, to)| from > to) {
        return Err("Ngày bắt đầu phải trước ngày kết thúc.".into());
    }
    let started = Instant::now();
    let mut report = UsageReport { scanned_at: SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs(), ..Default::default() };
    let mut root_set = BTreeSet::new();
    let mut files = Vec::new();
    for root in roots {
        let metadata = match fs::symlink_metadata(root) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => { warn(&mut report); continue; }
        };
        if !metadata.is_dir() || metadata.file_type().is_symlink() { continue; }
        let Ok(root) = root.canonicalize() else { warn(&mut report); continue; };
        if !root_set.insert(root.clone()) { continue; }
        report.roots_found += 1;
        discover(&root, &root, 0, &mut files, &mut report, started);
    }
    files.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut seen_files = HashSet::new();
    let mut requests: HashMap<String, RequestUsage> = HashMap::new();
    let mut bytes_scanned = 0_u64;
    let mut line = Vec::with_capacity(16_384);
    'files: for (path, _) in files {
        if !seen_files.insert(path.clone()) { continue; }
        if bytes_scanned >= MAX_SCAN_BYTES || requests.len() >= MAX_REQUESTS || started.elapsed() > MAX_TIME {
            warn(&mut report); break;
        }
        let Ok(file) = File::open(&path) else { warn(&mut report); continue; };
        let mut reader = BufReader::with_capacity(65_536, file);
        let fallback = path.file_stem().and_then(|name| name.to_str()).unwrap_or("unknown");
        report.files_scanned += 1;
        loop {
            let (bytes, oversized) = match read_line(&mut reader, &mut line) { Ok(result) => result, Err(_) => { warn(&mut report); break; } };
            if bytes == 0 { break; }
            bytes_scanned = bytes_scanned.saturating_add(bytes as u64);
            if bytes_scanned > MAX_SCAN_BYTES || started.elapsed() > MAX_TIME { warn(&mut report); break 'files; }
            // A giant malformed line makes the rest of this file untrusted. Do not
            // allocate it, scan indefinitely to its newline, or parse line fragments.
            if oversized { warn(&mut report); break; }
            if line.iter().all(|c| c.is_ascii_whitespace()) { continue; }
            match parse_record(&line, fallback) {
                Ok(Some((id, request))) => {
                    if let Some(old) = requests.get_mut(&id) { old.merge_snapshot(request); }
                    else if requests.len() < MAX_REQUESTS { requests.insert(id, request); }
                    else { warn(&mut report); break 'files; }
                }
                Ok(None) => {}
                Err(()) => warn(&mut report),
            }
        }
    }
    let mut sessions: BTreeMap<(String, String), SessionUsage> = BTreeMap::new();
    let mut models: BTreeMap<String, ModelUsage> = BTreeMap::new();
    let mut days: BTreeMap<(String, String), u64> = BTreeMap::new();
    let mut hours: BTreeMap<(String, String), u64> = BTreeMap::new();
    let hourly = query.from_timestamp.is_some_and(|from| {
        query.to_timestamp.unwrap_or(report.scanned_at as i64).saturating_sub(from) <= HOURLY_RANGE_SECS
    });
    let mut ids = HashSet::new();
    report.records_found = requests.len();
    for request in requests.into_values() {
        if query.from_timestamp.is_some_and(|from| request.timestamp < from)
            || query.to_timestamp.is_some_and(|to| request.timestamp > to) { continue; }
        let totals = request.totals()?;
        report.totals.add(&totals)?;
        report.request_count += 1;
        ids.insert(request.session_id.clone());
        let (cost, saved) = request.cost().unzip();
        let model = models.entry(request.model.clone())
            .or_insert_with(|| ModelUsage { model: request.model.clone(), ..Default::default() });
        model.totals.add(&totals)?;
        model.request_count += 1;
        add_cost(&mut model.estimated_cost_usd, cost);
        add_cost(&mut model.cache_savings_usd, saved);
        if let Some(day) = local_day(request.timestamp) {
            *days.entry((day, request.model.clone())).or_default() += totals.total_tokens;
        }
        if hourly {
            let hour = request.timestamp - request.timestamp.rem_euclid(3_600);
            *hours.entry((hour.to_string(), request.model.clone())).or_default() += totals.total_tokens;
        }
        let row = sessions.entry((request.session_id.clone(), request.model.clone())).or_insert_with(|| SessionUsage {
            session_id: request.session_id, model: request.model, last_timestamp: request.timestamp,
            request_count: 0, totals: UsageTotals::default(),
        });
        row.totals.add(&totals)?;
        row.request_count += 1;
        row.last_timestamp = row.last_timestamp.max(request.timestamp);
    }
    report.session_count = ids.len();
    // Failed requests are logged under a placeholder model without any tokens.
    report.by_model = models.into_values().filter(|row| row.totals.total_tokens > 0).collect();
    report.by_model.sort_by(|a, b| b.totals.total_tokens.cmp(&a.totals.total_tokens));
    report.by_day = buckets(days);
    report.by_hour = buckets(hours);
    report.sessions = sessions.into_values().collect();
    report.sessions.sort_by(|a, b| b.last_timestamp.cmp(&a.last_timestamp));
    // Totals remain complete for the scan; only the preview list is bounded.
    report.sessions.truncate(200);
    Ok(report)
}
