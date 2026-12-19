use super::*;

// Only describe the action. Never forward a command, working directory,
// diff, arguments, search query, tool output or reasoning content.
fn file_label(path: &str) -> Option<String> {
    let name = path.rsplit(['/', '\\']).next()?;
    if name.starts_with('.') || !connections::valid_name(name) { return None; }
    Some(name.to_owned())
}

pub(super) fn item(v: &Value, done: bool) -> Option<Value> {
    let action = &v["commandActions"][0];
    let (label, detail) = match field(v, "type") {
        "commandExecution" => match field(action, "type") {
            "read" => ("Đọc tệp", file_label(field(action, "path"))),
            "search" => ("Tìm trong mã nguồn", None),
            "listFiles" => ("Xem danh sách tệp", None),
            _ => ("Chạy lệnh", None),
        },
        "fileChange" => ("Chỉnh tệp", file_label(field(&v["changes"][0], "path"))),
        "mcpToolCall" => {
            let tool = field(v, "tool");
            ("Gọi công cụ", connections::valid_name(tool).then(|| tool.to_owned()))
        }
        "webSearch" => ("Tìm trên web", None),
        "reasoning" if !done => return Some(json!({"type":"step","text":"Đang phân tích"})),
        _ => return None,
    };
    let text = detail.map_or_else(|| label.to_owned(), |d| format!("{label} · {d}"));
    let failed = matches!(field(v, "status"), "failed" | "declined" | "cancelled" | "interrupted")
        || v["exitCode"].as_i64().is_some_and(|code| code != 0)
        || !v["error"].is_null() || v["result"]["isError"] == true;
    let state = if !done { "started" } else if failed { "failed" } else { "ended" };
    Some(json!({"type":"activity","text":text,"state":state,"item":field(v,"id")}))
}

pub(super) fn plan(params: &Value) -> Option<Value> {
    let rows = params["plan"].as_array()?;
    if rows.is_empty() { return None; }
    let count = rows.iter().filter(|step| step["status"] == "completed").count();
    let current = rows.iter().find(|step| step["status"] == "inProgress")
        .map(|step| field(step, "step").chars().take(220).collect::<String>()).unwrap_or_default();
    let mut text = format!("Kế hoạch · {count}/{} bước", rows.len());
    if !current.is_empty() { text.push_str(" · "); text.push_str(&current); }
    Some(json!({"type":"step","text":text}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_contains_only_the_action_and_safe_name() {
        let v = json!({"type":"commandExecution","command":"private","exitCode":1,
            "commandActions":[{"type":"read","path":"C:\\private\\main.rs"}]});
        let event = item(&v, true).unwrap();
        assert_eq!(event["text"], "Đọc tệp · main.rs");
        assert_eq!(event["state"], "failed");
        assert!(!event.to_string().contains("private"));
        assert!(file_label(".env").is_none());
        assert!(item(&json!({"type":"reasoning","text":"private"}),true).is_none());
    }

    #[test]
    fn only_the_public_current_step_is_in_the_plan_update() {
        let v = json!({"plan":[{"status":"completed","step":"a"},{"status":"inProgress","step":"Sửa giao diện"}]});
        assert_eq!(plan(&v).unwrap()["text"], "Kế hoạch · 1/2 bước · Sửa giao diện");
    }
}
