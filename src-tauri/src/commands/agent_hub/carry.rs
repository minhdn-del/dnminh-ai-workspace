//! Takes a Codex conversation from one account of this computer to another.
//!
//! Every Codex profile keeps its own conversations, each a file of JSON lines.
//! The other profile gets a copy under a new id, so it opens the conversation as
//! its own, with every message, command and result. The original stays as it is.
//! What only the first account can read, its encrypted reasoning, is left out.
use super::*;
use std::io::{BufRead, Read, Write};

const LIMIT: u64 = 256 * 1024 * 1024;

fn encrypted(v: &Value) -> bool {
    match v {
        Value::Object(map) => map.iter().any(|(key, v)| key == "encrypted_content" && v.as_str().is_some_and(|text| !text.is_empty()) || encrypted(v)),
        Value::Array(rows) => rows.iter().any(encrypted),
        _ => false,
    }
}
/// One line for the copy, or nothing when it is left out. `whole` turns false when something the AI knew goes with it.
fn line(text: &str, whole: &mut bool) -> Result<Option<String>, String> {
    if !text.contains("encrypted_content") { return Ok(Some(text.to_owned())); }
    let mut v: Value = serde_json::from_str(text).map_err(err)?;
    if !encrypted(&v) { return Ok(Some(text.to_owned())); }
    match (field(&v, "type"), field(&v["payload"], "type")) {
        ("response_item", "reasoning") => Ok(None),
        // A note between helpers.
        ("response_item", "agent_message") => { *whole = false; Ok(None) }
        // The summary Codex made of the older part is readable to the first account only. What came after it is not.
        ("compacted", _) => {
            let rows = v["payload"]["replacement_history"].as_array_mut().ok_or("Bản nén không đọc được.")?;
            if rows.iter().any(|row| encrypted(row) && row["type"] != "reasoning") { *whole = false; }
            rows.retain(|row| !encrypted(row));
            Ok(Some(v.to_string()))
        }
        _ => Err("Hội thoại có phần chỉ tài khoản cũ đọc được.".into()),
    }
}
/// The file of a conversation in a profile: `rollout-<time>-<id>.jsonl`, compressed once it is old.
fn find(home: &Path, thread: &str) -> Option<PathBuf> {
    fn look(dir: &Path, thread: &str, depth: usize) -> Option<PathBuf> {
        let mut dirs = vec![];
        for entry in std::fs::read_dir(dir).ok()?.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() { dirs.push(path); continue; }
            let name = entry.file_name().to_string_lossy().into_owned();
            if kind.is_file() && name.starts_with("rollout-") && (name.ends_with(&format!("{thread}.jsonl")) || name.ends_with(&format!("{thread}.jsonl.zst"))) { return Some(path); }
        }
        // The newest day first.
        dirs.sort_unstable_by(|a, b| b.cmp(a));
        if depth == 0 { return None; }
        dirs.iter().find_map(|dir| look(dir, thread, depth - 1))
    }
    ["sessions", "archived_sessions"].iter().find_map(|name| look(&home.join(name), thread, 3))
}
/// Copies the conversation and says under which id, and whether all of it could go along.
pub(super) fn copy(from: &Path, to: &Path, thread: &str) -> Answer {
    if uuid::Uuid::parse_str(thread).is_err() { return Err("Mã hội thoại không hợp lệ.".into()); }
    let source = find(from, thread).ok_or("Không thấy hội thoại gốc.")?;
    if source.metadata().map_err(err)?.len() > LIMIT { return Err("Hội thoại quá lớn.".into()); }
    let file = std::fs::File::open(&source).map_err(err)?;
    let text: Box<dyn Read> = if source.extension().is_some_and(|e| e == "zst") { Box::new(zstd::stream::read::Decoder::new(file).map_err(err)?) } else { Box::new(file) };
    let id = uuid::Uuid::now_v7().to_string();
    let now = chrono::Local::now();
    let dir = to.join("sessions").join(now.format("%Y").to_string()).join(now.format("%m").to_string()).join(now.format("%d").to_string());
    std::fs::create_dir_all(&dir).map_err(err)?;
    let target = dir.join(format!("rollout-{}-{id}.jsonl", now.format("%Y-%m-%dT%H-%M-%S")));
    // Written aside first: Codex never sees half a conversation.
    let mut draft = tempfile::NamedTempFile::new_in(&dir).map_err(err)?;
    let (mut whole, mut first) = (true, true);
    {
        let mut out = std::io::BufWriter::new(draft.as_file_mut());
        for row in std::io::BufReader::new(text).lines() {
            let row = row.map_err(err)?;
            // The last line of a turn that was cut off may be half written.
            if row.trim().is_empty() || serde_json::from_str::<serde::de::IgnoredAny>(&row).is_err() { continue; }
            if first && !row.contains("session_meta") { return Err("Hội thoại gốc không đúng dạng.".into()); }
            first = false;
            if let Some(row) = line(&row, &mut whole)? { writeln!(out, "{}", row.replace(thread, &id)).map_err(err)?; }
        }
        out.flush().map_err(err)?;
    }
    if first { return Err("Hội thoại gốc trống.".into()); }
    draft.persist_noclobber(&target).map_err(err)?;
    Ok(json!({"thread":id,"whole":whole}))
}
fn home(slot: &str) -> Result<PathBuf, String> {
    if slot == "desktop" { return Ok(dirs::home_dir().ok_or("Không tìm thấy thư mục cá nhân.")?.join(".codex")); }
    slot_path(slot)
}
pub(super) async fn run(req: &Value) -> Answer {
    let (from, to, thread) = (home(field(req, "from"))?, home(field(req, "slot"))?, field(req, "thread").to_owned());
    if from == to { return Err("Hai tài khoản là một.".into()); }
    // The first account may still have it open between two messages.
    codex::close("thread", &thread);
    tokio::task::spawn_blocking(move || copy(&from, &to, &thread)).await.map_err(err)?
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "01a2bc93-c5ad-7c90-877d-f5cb26870a16";
    fn profile(root: &Path, rows: &[Value]) -> PathBuf {
        let home = root.join("tk1");
        let dir = home.join("sessions/2026/12/28");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("rollout-2026-12-28T19-15-30-{OLD}.jsonl")), rows.iter().map(|row| row.to_string() + "\n").collect::<String>() + "{\"type\":\"resp").unwrap();
        home
    }
    fn copied(home: &Path, id: &str) -> Vec<Value> {
        std::fs::read_to_string(find(home, id).unwrap()).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect()
    }
    fn said(text: &str) -> Value { json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":text}]}}) }

    #[test]
    fn the_other_account_gets_the_conversation_as_its_own_and_the_first_keeps_it() {
        let root = tempfile::tempdir().unwrap();
        let from = profile(root.path(), &[
            json!({"type":"session_meta","payload":{"id":OLD,"session_id":OLD,"cwd":"D:\\app"}}), said("Mã số là 9135"),
            json!({"type":"response_item","payload":{"type":"reasoning","summary":[],"encrypted_content":"gAAAA"}}),
            json!({"type":"response_item","payload":{"type":"function_call","name":"shell","call_id":"c1","arguments":"{}"}}),
            json!({"type":"event_msg","payload":{"type":"item_completed","thread_id":OLD}}),
        ]);
        let before = std::fs::read(find(&from, OLD).unwrap()).unwrap();
        let to = root.path().join("tk2");
        let got = copy(&from, &to, OLD).unwrap();
        let id = field(&got, "thread");
        assert_eq!(got["whole"], true, "nothing said or done is missing");
        assert_ne!(id, OLD);
        let rows = copied(&to, id);
        assert_eq!(rows.len(), 4, "only the private reasoning and the half line are left out");
        assert_eq!((field(&rows[0]["payload"], "id"), field(&rows[3]["payload"], "thread_id")), (id, id));
        assert_eq!(rows[1], said("Mã số là 9135"));
        assert_eq!(std::fs::read(find(&from, OLD).unwrap()).unwrap(), before);
    }
    #[test]
    fn a_summary_only_the_first_account_can_read_is_said_to_be_missing() {
        let root = tempfile::tempdir().unwrap();
        let from = profile(root.path(), &[
            json!({"type":"session_meta","payload":{"id":OLD}}),
            json!({"type":"compacted","payload":{"message":"","replacement_history":[said("Sửa lỗi")["payload"], {"type":"compaction","encrypted_content":"gAAAA"}]}}), said("Làm tiếp"),
        ]);
        let to = root.path().join("tk2");
        let got = copy(&from, &to, OLD).unwrap();
        assert_eq!(got["whole"], false);
        let rows = copied(&to, field(&got, "thread"));
        assert_eq!(rows[1]["payload"]["replacement_history"].as_array().unwrap().len(), 1);
        assert_eq!(rows[2], said("Làm tiếp"));
    }
    #[test]
    fn an_old_compressed_file_is_read_too() {
        let root = tempfile::tempdir().unwrap();
        let from = profile(root.path(), &[json!({"type":"session_meta","payload":{"id":OLD}}), said("Cũ")]);
        let plain = find(&from, OLD).unwrap();
        std::fs::write(plain.with_extension("jsonl.zst"), zstd::encode_all(std::fs::read(&plain).unwrap().as_slice(), 3).unwrap()).unwrap();
        std::fs::remove_file(plain).unwrap();
        let to = root.path().join("tk2");
        let got = copy(&from, &to, OLD).unwrap();
        assert_eq!(copied(&to, field(&got, "thread"))[1], said("Cũ"));
    }
    #[test]
    fn what_cannot_be_taken_along_is_refused_and_leaves_nothing_behind() {
        let root = tempfile::tempdir().unwrap();
        let from = profile(root.path(), &[json!({"type":"session_meta","payload":{"id":OLD}}),
            json!({"type":"response_item","payload":{"type":"function_call_output","call_id":"c1","output":[{"encrypted_content":"gAAAA"}]}})]);
        let to = root.path().join("tk2");
        assert!(copy(&from, &to, OLD).is_err());
        assert!(copy(&from, &to, "../x").is_err());
        assert!(copy(&from, &to, "01a2bc93-0000-7c90-877d-f5cb26870a16").is_err());
        fn files(dir: &Path) -> usize { std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| if e.path().is_dir() { files(&e.path()) } else { 1 }).sum() }
        assert_eq!(files(&to), 0);
    }
}
