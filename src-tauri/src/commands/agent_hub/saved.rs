//! Conversations Claude Code has saved for a folder, read from its own files.
//!
//! Claude Code keeps one JSON-lines file per conversation under
//! `<profile>/projects/<folder with every other character as "-">/`. Listing and
//! showing them needs no CLI process, and nothing is written.
use super::*;
use std::io::{Read, Seek, SeekFrom};

const HEAD: u64 = 512 * 1024;
const TAIL: u64 = 24 * 1024 * 1024;

pub(super) fn profile() -> Result<PathBuf, String> {
    let home = dirs::home_dir().ok_or("Không có thư mục người dùng.")?;
    Ok(std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| home.join(".claude")))
}
/// The name Claude Code gives a folder's directory of conversations.
fn directory(folder: &str) -> String {
    folder.trim_end_matches(['/', '\\']).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}
/// Where Claude Code writes one conversation of a folder.
pub(super) fn file(folder: &str, thread: &str) -> Result<PathBuf, String> {
    Ok(profile()?.join("projects").join(directory(folder)).join(format!("{thread}.jsonl")))
}
/// The part of a file that is read: its beginning for a title, its end for the latest turns.
fn part(path: &Path, from_end: bool, max: u64) -> String {
    let Ok(mut file) = std::fs::File::open(path) else { return String::new() };
    let size = file.metadata().map(|m| m.len()).unwrap_or(0);
    let skipped = from_end && size > max;
    if skipped && file.seek(SeekFrom::Start(size - max)).is_err() { return String::new(); }
    let mut bytes = Vec::new();
    if file.take(max).read_to_end(&mut bytes).is_err() { return String::new(); }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    // A cut in the middle of a line leaves a piece that is not a record.
    if skipped { text.split_once('\n').map(|(_, rest)| rest.to_owned()).unwrap_or_default() } else { text }
}
/// What the person typed in this record, if it is one of their messages.
fn typed(row: &Value) -> Option<String> {
    if row["type"] != "user" || row["isMeta"] == true || row["isSidechain"] == true || row["isCompactSummary"] == true {
        return None;
    }
    let content = &row["message"]["content"];
    let text = match content.as_str() {
        Some(text) => text.to_owned(),
        None => content.as_array()?.iter().filter(|part| part["type"] == "text").map(|part| field(part, "text")).collect::<Vec<_>>().join("\n"),
    };
    let text = text.trim();
    // What the CLI or this app put in on its own is not the person's message.
    const OWN: [&str; 7] = ["<command-", "<local-command-", "<system-reminder>", "<task-notification>", "[Request interrupted", "Caveat: The messages below", "[DNMINH Workspace"];
    (!text.is_empty() && !OWN.iter().any(|mark| text.starts_with(mark))).then(|| text.to_owned())
}
fn spoken(row: &Value) -> Option<String> {
    if row["type"] != "assistant" || row["isSidechain"] == true {
        return None;
    }
    let text = row["message"]["content"].as_array()?.iter().filter(|part| part["type"] == "text").map(|part| field(part, "text")).collect::<Vec<_>>().join("\n");
    (!text.trim().is_empty()).then(|| text.trim().to_owned())
}
fn records(text: &str) -> impl Iterator<Item = Value> + '_ {
    text.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok())
}
/// The conversation as the chat shows it: each message with the answer that closed its turn.
fn history(text: &str, turns: usize) -> Vec<Value> {
    let mut rows: Vec<Value> = vec![];
    let mut answer: Option<String> = None;
    for row in records(text) {
        if let Some(text) = typed(&row) {
            if let Some(reply) = answer.take() { rows.push(json!({"type":"reply","text":reply})); }
            rows.push(json!({"type":"you","text":text}));
        } else if let Some(text) = spoken(&row) {
            // What was said before the tools ran is a step on the way; the last text is the answer.
            answer = Some(text);
        }
    }
    if let Some(reply) = answer { rows.push(json!({"type":"reply","text":reply})); }
    let asked = rows.iter().enumerate().filter(|(_, row)| row["type"] == "you").map(|(at, _)| at).collect::<Vec<_>>();
    let from = asked.len().checked_sub(turns).map(|skip| asked[skip]).unwrap_or(0);
    rows.split_off(from)
}
fn listed(dir: &Path, max: usize) -> Vec<Value> {
    let mut files = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|entry| {
        let path = entry.path();
        let id = path.file_stem()?.to_str()?.to_owned();
        (path.extension()? == "jsonl" && uuid::Uuid::parse_str(&id).is_ok()).then_some(())?;
        let at = entry.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
        Some((at, id, path))
    }).collect::<Vec<_>>();
    files.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    files.into_iter().filter_map(|(at, id, path)| {
        let head = part(&path, false, HEAD);
        let mut title = String::new();
        let mut first = String::new();
        for row in records(&head) {
            if row["type"] == "custom-title" { title = field(&row, "customTitle").to_owned(); }
            if row["type"] == "summary" && title.is_empty() { title = field(&row, "summary").to_owned(); }
            if first.is_empty() { first = typed(&row).unwrap_or_default(); }
        }
        // A file with nothing the person typed is a helper's record, not a conversation to continue.
        if first.is_empty() { return None; }
        let text = if title.trim().is_empty() { first } else { title };
        Some(json!({"id":id,"at":at,"text":text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect::<String>()}))
    }).take(max).collect()
}
pub(super) async fn claude(req: &Value) -> Answer {
    let folder = field(req, "folder").to_owned();
    if folder.is_empty() || !Path::new(&folder).is_absolute() {
        return Ok(json!([]));
    }
    let dir = profile()?.join("projects").join(directory(&folder));
    let listing = req["action"] == "threads";
    let thread = field(req, "thread").to_owned();
    if !listing && uuid::Uuid::parse_str(&thread).is_err() {
        return Err("Không tìm thấy hội thoại đã lưu.".into());
    }
    tokio::task::spawn_blocking(move || {
        if listing { return Ok(json!(listed(&dir, 40))); }
        let path = dir.join(format!("{thread}.jsonl"));
        if !path.is_file() { return Err("Không tìm thấy hội thoại đã lưu.".to_string()); }
        Ok(json!(history(&part(&path, true, TAIL), 40)))
    }).await.map_err(|_| "Không đọc được hội thoại đã lưu.".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_named_the_way_claude_code_names_it() {
        assert_eq!(directory("/home/user/dnminh-ai-workspace"), "-home-user-dnminh-ai-workspace");
        assert_eq!(directory(r"C:\code\shop_v2\"), "C--code-shop-v2");
        assert_eq!(directory("/tmp/dự án"), "-tmp-d---n");
    }

    #[test]
    fn a_saved_conversation_shows_messages_with_the_answer_that_closed_each_turn() {
        let lines = [
            json!({"type":"user","isMeta":true,"message":{"content":"Caveat: The messages below were generated by the user while running local commands."}}),
            json!({"type":"user","message":{"content":"<command-name>/clear</command-name>"}}),
            json!({"type":"user","message":{"content":"Sửa lỗi đăng nhập"}}),
            json!({"type":"assistant","message":{"content":[{"type":"thinking","thinking":"…"},{"type":"text","text":"Tôi xem tệp trước."},{"type":"tool_use","name":"Read","input":{}}]}}),
            json!({"type":"user","message":{"content":[{"type":"tool_result","content":"nội dung tệp"}]}}),
            json!({"type":"assistant","isSidechain":true,"message":{"content":[{"type":"text","text":"việc của trợ lý phụ"}]}}),
            json!({"type":"assistant","message":{"content":[{"type":"text","text":"Đã sửa xong."}]}}),
            json!({"type":"user","message":{"content":[{"type":"text","text":"Cảm ơn"}]}}),
            json!({"type":"summary","summary":"x"}),
        ].map(|v| v.to_string()).join("\n") + "\n{bad json";
        let rows = history(&lines, 40);
        let shown = rows.iter().map(|r| format!("{}:{}", field(r, "type"), field(r, "text"))).collect::<Vec<_>>();
        assert_eq!(shown, ["you:Sửa lỗi đăng nhập", "reply:Đã sửa xong.", "you:Cảm ơn"]);
        // Only the latest turns are kept, starting at a message of the person.
        assert_eq!(history(&lines, 1).iter().map(|r| field(r, "text").to_owned()).collect::<Vec<_>>(), ["Cảm ơn"]);
    }

    #[test]
    fn the_list_has_conversations_newest_first_with_a_title_or_the_first_message() {
        let dir = std::env::temp_dir().join(format!("dnminh-saved-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let (old, new, helper) = (uuid::Uuid::new_v4().to_string(), uuid::Uuid::new_v4().to_string(), uuid::Uuid::new_v4().to_string());
        std::fs::write(dir.join(format!("{old}.jsonl")), json!({"type":"user","message":{"content":"Câu hỏi   đầu tiên\ncủa tôi"}}).to_string()).unwrap();
        std::thread::sleep(Duration::from_millis(30));
        std::fs::write(dir.join(format!("{new}.jsonl")), [json!({"type":"user","message":{"content":"mở đầu"}}), json!({"type":"custom-title","customTitle":"Tên tự đặt"})]
            .map(|v| v.to_string()).join("\n")).unwrap();
        std::fs::write(dir.join(format!("{helper}.jsonl")), json!({"type":"assistant","message":{"content":[{"type":"text","text":"x"}]}}).to_string()).unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        let rows = listed(&dir, 40);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(rows.iter().map(|r| (field(r, "id").to_owned(), field(r, "text").to_owned())).collect::<Vec<_>>(),
            [(new, "Tên tự đặt".to_owned()), (old, "Câu hỏi đầu tiên của tôi".to_owned())]);
        assert!(rows[0]["at"].as_u64() >= rows[1]["at"].as_u64());
    }
}
