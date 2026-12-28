use super::*;

// Shows what the AI really does, as the CLI itself would: the command, the
// file, the query, the tool. It goes to the progress list of the user's own
// window and nowhere else.
const LINE: usize = 400;
const DETAIL: usize = 20_000;

/// `kind` says what sort of work it is, so the window can show a command as a
/// command and an edit as a diff.
fn event(text: String, state: &str, id: &str, detail: String, kind: &str) -> Value {
    let mut v = json!({"type":"activity","text":text,"state":state,"item":id,"kind":kind});
    if !detail.trim().is_empty() {
        v["detail"] = json!(detail);
    }
    v
}
pub(super) fn line(text: &str) -> String { brief(text, LINE) }
pub(super) fn end(text: &str) -> String { tail(text, DETAIL) }
fn compact(v: &Value, max: usize) -> String {
    if v.is_null() {
        return String::new();
    }
    let text = v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string());
    if text == "{}" { String::new() } else { tail(&text, max) }
}
/// The text of an MCP or tool result, whatever shape it has.
fn content(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(rows) => rows.iter().map(|row| {
            if let Some(text) = row["text"].as_str() { text.to_owned() }
            else if row["type"] == "image" { "(ảnh)".to_owned() }
            else { compact(row, 2000) }
        }).collect::<Vec<_>>().join("\n"),
        Value::Null => String::new(),
        other => compact(other, DETAIL),
    }
}

/// One Codex thread item, at its start and at its end.
pub(super) fn item(v: &Value, done: bool, output: &str) -> Option<Value> {
    let id = field(v, "id");
    let kind = match field(v, "type") {
        "commandExecution" => match field(&v["commandActions"][0], "type") {
            "read" if v["commandActions"].as_array().is_some_and(|a| a.len() == 1) => "read",
            "listFiles" | "search" if v["commandActions"].as_array().is_some_and(|a| a.len() == 1) => "search",
            _ => "command",
        },
        "fileChange" => "edit",
        "mcpToolCall" => "mcp",
        "webSearch" => "web",
        "collabAgentToolCall" => "agent",
        "imageView" | "imageGeneration" => "image",
        _ => "tool",
    };
    let (text, detail) = match field(v, "type") {
        "commandExecution" => {
            let command = field(v, "command");
            let action = &v["commandActions"][0];
            let path = field(action, "path");
            let single = v["commandActions"].as_array().is_some_and(|a| a.len() == 1);
            let label = match field(action, "type") {
                "read" if single && !path.is_empty() => format!("Đọc {path}"),
                "listFiles" if single => format!("Liệt kê {}", if path.is_empty() { command } else { path }),
                "search" if single => {
                    let query = field(action, "query");
                    if query.is_empty() { format!("$ {command}") }
                    else if path.is_empty() { format!("Tìm “{query}”") }
                    else { format!("Tìm “{query}” trong {path}") }
                }
                _ => format!("$ {command}"),
            };
            let mut detail = String::new();
            if done {
                let shown = field(v, "aggregatedOutput");
                let shown = if shown.is_empty() { output } else { shown };
                if !label.starts_with("$ ") { detail.push_str(&format!("$ {command}\n")); }
                if let Some(code) = v["exitCode"].as_i64().filter(|code| *code != 0) {
                    detail.push_str(&format!("Mã thoát {code}\n"));
                }
                detail.push_str(&tail(shown.trim_end(), DETAIL));
            } else if !field(v, "cwd").is_empty() {
                detail = format!("Tại {}", field(v, "cwd"));
            }
            (label, detail)
        }
        "fileChange" => {
            let changes = v["changes"].as_array().map(Vec::as_slice).unwrap_or_default();
            let names = changes.iter().take(3).map(|c| field(c, "path")).collect::<Vec<_>>().join(", ");
            let more = if changes.len() > 3 { format!(" và {} tệp khác", changes.len() - 3) } else { String::new() };
            let detail = changes.iter().map(|c| {
                let kind = c["kind"]["type"].as_str().or(c["kind"].as_str()).unwrap_or_default();
                format!("{} {}\n{}", kind, field(c, "path"), field(c, "diff"))
            }).collect::<Vec<_>>().join("\n");
            (format!("Sửa {names}{more}"), tail(detail.trim_end(), DETAIL))
        }
        "mcpToolCall" => {
            let mut detail = compact(&v["arguments"], 2000);
            if done {
                let result = if v["error"].is_null() { content(&v["result"]["content"]) } else { compact(&v["error"], 2000) };
                if !result.is_empty() { detail = format!("{detail}\n→ {}", tail(&result, DETAIL)); }
            }
            (format!("MCP · {}.{}", field(v, "server"), field(v, "tool")), detail)
        }
        "webSearch" => {
            let query = field(v, "query");
            (if query.is_empty() { "Tìm trên web".to_owned() } else { format!("Tìm trên web · {query}") }, String::new())
        }
        "contextCompaction" => ("Nén ngữ cảnh hội thoại".to_owned(), String::new()),
        "imageView" => (format!("Xem ảnh {}", field(v, "path")), String::new()),
        "imageGeneration" => ("Tạo ảnh".to_owned(), field(v, "revisedPrompt").to_owned()),
        "collabAgentToolCall" => (match field(v, "tool") {
            "spawnAgent" => "Mở phiên con",
            "wait" => "Chờ phiên con",
            "closeAgent" | "interruptAgent" => "Dừng phiên con",
            "listAgents" => "Xem các phiên con",
            _ => "Nhắn phiên con",
        }.to_owned(), tail(field(v, "prompt"), 2000)),
        "dynamicToolCall" => (format!("Công cụ · {}", field(v, "tool")), compact(&v["arguments"], 2000)),
        "reasoning" if !done => return Some(json!({"type":"status","text":"Đang suy nghĩ"})),
        "reasoning" => {
            let text = v["summary"].as_array().into_iter().flatten()
                .filter_map(|part| part.as_str().or(part["text"].as_str()))
                .collect::<Vec<_>>().join("\n");
            return (!text.trim().is_empty()).then(|| json!({"type":"thinking","text":text.trim()}));
        }
        _ => return None,
    };
    let failed = matches!(field(v, "status"), "failed" | "declined" | "cancelled" | "interrupted")
        || v["exitCode"].as_i64().is_some_and(|code| code != 0)
        || !v["error"].is_null() || v["result"]["isError"] == true;
    let state = if !done { "started" } else if failed { "failed" } else { "ended" };
    let mut row = event(brief(&text, LINE), state, id, detail, kind);
    // Where a command ran, for the panel that says which folder the work is in.
    if !field(v, "cwd").is_empty() { row["dir"] = v["cwd"].clone(); }
    Some(row)
}

pub(super) fn plan(params: &Value) -> Option<Value> {
    let rows = params["plan"].as_array()?;
    if rows.is_empty() { return None; }
    let count = rows.iter().filter(|step| step["status"] == "completed").count();
    let current = rows.iter().find(|step| step["status"] == "inProgress")
        .map(|step| brief(field(step, "step"), 220)).unwrap_or_default();
    let mut text = format!("Kế hoạch · {count}/{} bước", rows.len());
    if !current.is_empty() { text.push_str(" · "); text.push_str(&current); }
    let steps = rows.iter().map(|step| json!({"text":brief(field(step, "step"), 400),
        "status":match field(step, "status") { "completed" => "done", "inProgress" => "doing", _ => "todo" }})).collect::<Vec<_>>();
    Some(json!({"type":"plan","text":text,"steps":steps}))
}
/// Claude Code keeps its plan with the TodoWrite tool. It is shown as the same checklist.
fn todos(input: &Value) -> Option<Value> {
    let rows = input["todos"].as_array().filter(|rows| !rows.is_empty())?;
    let count = rows.iter().filter(|t| t["status"] == "completed").count();
    let current = rows.iter().find(|t| t["status"] == "in_progress")
        .map(|t| brief([field(t, "activeForm"), field(t, "content")].into_iter().find(|v| !v.is_empty()).unwrap_or_default(), 220)).unwrap_or_default();
    let mut text = format!("Kế hoạch · {count}/{} bước", rows.len());
    if !current.is_empty() { text.push_str(" · "); text.push_str(&current); }
    let steps = rows.iter().map(|t| json!({"text":brief(field(t, "content"), 400),
        "status":match field(t, "status") { "completed" => "done", "in_progress" => "doing", _ => "todo" }})).collect::<Vec<_>>();
    Some(json!({"type":"plan","text":text,"steps":steps}))
}
/// Every line of a block marked as removed or added, so an edit reads as a diff.
fn marked(sign: char, text: &str, max: usize) -> String {
    tail(text, max).lines().map(|line| format!("{sign} {line}")).collect::<Vec<_>>().join("\n")
}
fn tool_kind(name: &str) -> &'static str {
    match name {
        "Bash" | "BashOutput" | "KillShell" => "command",
        "Read" => "read",
        "Write" | "Edit" | "MultiEdit" | "NotebookEdit" => "edit",
        "Glob" | "Grep" => "search",
        "WebFetch" | "WebSearch" => "web",
        "Task" | "Agent" | "SendMessage" => "agent",
        _ if name.starts_with("mcp__") => "mcp",
        _ => "tool",
    }
}

/// A readable line for a Claude Code tool call.
pub(super) fn tool_label(name: &str, input: &Value) -> (String, String) {
    let path = ["file_path", "notebook_path", "path"].iter().map(|k| field(input, k)).find(|v| !v.is_empty()).unwrap_or_default();
    let (text, detail) = match name {
        "Bash" => (format!("$ {}", field(input, "command")), field(input, "description").to_owned()),
        "Read" => (format!("Đọc {path}"), String::new()),
        "Write" => (format!("Ghi {path}"), marked('+', field(input, "content"), 6000)),
        "Edit" | "MultiEdit" | "NotebookEdit" => (format!("Sửa {path}"), {
            let (old, new) = (field(input, "old_string"), field(input, "new_string"));
            if old.is_empty() && new.is_empty() { String::new() } else { format!("{}\n{}", marked('-', old, 4000), marked('+', new, 4000)) }
        }),
        "Glob" => (format!("Tìm tệp {}", field(input, "pattern")), path.to_owned()),
        "Grep" => (if path.is_empty() { format!("Tìm “{}”", field(input, "pattern")) }
            else { format!("Tìm “{}” trong {path}", field(input, "pattern")) }, String::new()),
        "WebFetch" => (format!("Mở {}", field(input, "url")), field(input, "prompt").to_owned()),
        "WebSearch" => (format!("Tìm trên web · {}", field(input, "query")), String::new()),
        "SendMessage" => ("Nhắn phiên con".to_owned(), tail(field(input, "message"), 2000)),
        "Task" | "Agent" => (format!("Phiên con · {}", field(input, "description")), tail(field(input, "prompt"), 2000)),
        "TodoWrite" => ("Cập nhật kế hoạch".to_owned(), input["todos"].as_array().into_iter().flatten()
            .map(|t| format!("[{}] {}", match field(t, "status") { "completed" => "x", "in_progress" => "…", _ => " " }, field(t, "content")))
            .collect::<Vec<_>>().join("\n")),
        _ => {
            let label = match name.strip_prefix("mcp__").and_then(|rest| rest.split_once("__")) {
                Some((server, tool)) => format!("MCP · {server}.{tool}"),
                None => name.to_owned(),
            };
            (label, compact(input, 2000))
        }
    };
    (brief(&text, LINE), detail)
}
pub(super) fn tool_started(id: &str, name: &str, input: &Value, nested: bool) -> Value {
    if name == "TodoWrite" && !nested {
        if let Some(plan) = todos(input) { return plan; }
    }
    let (text, detail) = tool_label(name, input);
    event(if nested { format!("↳ {text}") } else { text }, "started", id, detail, tool_kind(name))
}
/// A Claude Code tool result. The row was opened by `tool_started`.
pub(super) fn tool_ended(result: &Value) -> Value {
    let failed = result["is_error"] == true;
    event(String::new(), if failed { "failed" } else { "ended" }, field(result, "tool_use_id"),
        tail(content(&result["content"]).trim_end(), DETAIL), "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_shows_the_real_command_and_its_output() {
        let mut v = json!({"id":"c1","type":"commandExecution","command":"npm test","cwd":"C:\\app",
            "commandActions":[{"type":"unknown","command":"npm test"}]});
        let started = item(&v, false, "").unwrap();
        assert_eq!(started["text"], "$ npm test");
        assert_eq!(started["state"], "started");
        assert_eq!(started["item"], "c1");
        assert_eq!(started["detail"], "Tại C:\\app");
        assert_eq!(started["dir"], "C:\\app");
        v["exitCode"] = json!(1);
        v["status"] = json!("failed");
        let ended = item(&v, true, "2 failed").unwrap();
        assert_eq!(ended["state"], "failed");
        assert_eq!(ended["detail"], "Mã thoát 1\n2 failed");
        v["aggregatedOutput"] = json!("from the item");
        assert!(item(&v, true, "streamed").unwrap()["detail"].as_str().unwrap().ends_with("from the item"));
    }

    #[test]
    fn reads_searches_edits_and_tools_are_named_as_they_are() {
        let read = json!({"id":"r","type":"commandExecution","command":"cat src/main.rs",
            "commandActions":[{"type":"read","path":"src/main.rs"}]});
        assert_eq!(item(&read, false, "").unwrap()["text"], "Đọc src/main.rs");
        let search = json!({"id":"s","type":"commandExecution","command":"rg TODO src",
            "commandActions":[{"type":"search","query":"TODO","path":"src"}]});
        assert_eq!(item(&search, false, "").unwrap()["text"], "Tìm “TODO” trong src");
        let edit = json!({"id":"f","type":"fileChange","status":"completed","changes":[
            {"path":"a.rs","kind":{"type":"update"},"diff":"-x\n+y"},{"path":"b.rs","kind":"add","diff":"+z"}]});
        let shown = item(&edit, true, "").unwrap();
        assert_eq!((shown["text"].as_str(), shown["kind"].as_str()), (Some("Sửa a.rs, b.rs"), Some("edit")));
        assert_eq!((item(&read, false, "").unwrap()["kind"].as_str(), item(&search, false, "").unwrap()["kind"].as_str()), (Some("read"), Some("search")));
        assert!(shown["detail"].as_str().unwrap().contains("update a.rs\n-x\n+y"));
        let tool = json!({"id":"m","type":"mcpToolCall","server":"github","tool":"search","status":"completed",
            "arguments":{"q":"repo"},"result":{"content":[{"type":"text","text":"3 kết quả"}]}});
        let shown = item(&tool, true, "").unwrap();
        assert_eq!(shown["text"], "MCP · github.search");
        assert!(shown["detail"].as_str().unwrap().ends_with("→ 3 kết quả"));
        let web = json!({"id":"w","type":"webSearch","query":"tauri 2 channel"});
        assert_eq!(item(&web, false, "").unwrap()["text"], "Tìm trên web · tauri 2 channel");
    }

    #[test]
    fn reasoning_summaries_become_thinking_rows() {
        assert_eq!(item(&json!({"type":"reasoning"}), false, "").unwrap()["type"], "status");
        let done = json!({"type":"reasoning","summary":["**Xem cấu trúc**","Đọc hub.ts"],"content":[]});
        let shown = item(&done, true, "").unwrap();
        assert_eq!(shown["type"], "thinking");
        assert_eq!(shown["text"], "**Xem cấu trúc**\nĐọc hub.ts");
        assert!(item(&json!({"type":"reasoning","summary":[]}), true, "").is_none());
    }

    #[test]
    fn the_plan_update_names_the_current_step() {
        let v = json!({"plan":[{"status":"completed","step":"a"},{"status":"inProgress","step":"Sửa giao diện"}]});
        let shown = plan(&v).unwrap();
        assert_eq!(shown["text"], "Kế hoạch · 1/2 bước · Sửa giao diện");
        // The whole checklist travels with it, as the CLI shows it.
        assert_eq!((shown["type"].as_str(), &shown["steps"]), (Some("plan"), &json!([{"text":"a","status":"done"},{"text":"Sửa giao diện","status":"doing"}])));
        let todo = tool_started("t", "TodoWrite", &json!({"todos":[{"content":"Viết test","status":"in_progress","activeForm":"Đang viết test"},
            {"content":"Chạy test","status":"pending"}]}), false);
        assert_eq!((todo["type"].as_str(), todo["text"].as_str()), (Some("plan"), Some("Kế hoạch · 0/2 bước · Đang viết test")));
        assert_eq!(todo["steps"][1], json!({"text":"Chạy test","status":"todo"}));
    }

    #[test]
    fn claude_tools_read_like_the_cli() {
        assert_eq!(tool_label("Bash", &json!({"command":"git status","description":"Xem trạng thái"})),
            ("$ git status".to_owned(), "Xem trạng thái".to_owned()));
        assert_eq!(tool_label("Edit", &json!({"file_path":"a.ts","old_string":"x","new_string":"y"})),
            ("Sửa a.ts".to_owned(), "- x\n+ y".to_owned()));
        // An edit reads as a diff, line by line.
        assert_eq!(tool_label("Edit", &json!({"file_path":"a.ts","old_string":"a\nb","new_string":"c"})).1, "- a\n- b\n+ c");
        assert_eq!(tool_label("Write", &json!({"file_path":"n.ts","content":"x\ny"})), ("Ghi n.ts".to_owned(), "+ x\n+ y".to_owned()));
        assert_eq!((tool_started("b", "Bash", &json!({"command":"ls"}), false)["kind"].as_str(), tool_started("e", "Edit", &json!({"file_path":"a"}), false)["kind"].as_str(),
            tool_started("m", "mcp__x__y", &json!({}), false)["kind"].as_str()), (Some("command"), Some("edit"), Some("mcp")));
        assert_eq!(tool_label("Grep", &json!({"pattern":"TODO","path":"src"})).0, "Tìm “TODO” trong src");
        assert_eq!(tool_label("mcp__github__search_code", &json!({"q":"x"})).0, "MCP · github.search_code");
        let started = tool_started("t1", "Read", &json!({"file_path":"a.ts"}), true);
        assert_eq!(started["text"], "↳ Đọc a.ts");
        let ended = tool_ended(&json!({"tool_use_id":"t1","type":"tool_result","content":[{"type":"text","text":"ok"}]}));
        assert_eq!((ended["item"].as_str(), ended["state"].as_str(), ended["detail"].as_str()), (Some("t1"), Some("ended"), Some("ok")));
        assert_eq!(tool_ended(&json!({"tool_use_id":"t2","content":"lỗi","is_error":true}))["state"], "failed");
    }
}
