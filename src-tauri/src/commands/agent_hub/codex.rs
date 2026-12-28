use super::*;
use std::collections::HashSet;

async fn send(stdin: &mut ChildStdin, value: Value) -> Result<(), String> {
    let mut bytes = serde_json::to_vec(&value).map_err(err)?;
    bytes.push(b'\n');
    stdin.write_all(&bytes).await.map_err(err)
}
async fn next(lines: &mut Pipe) -> Answer {
    let l = lines
        .next_line()
        .await
        .map_err(err)?
        .ok_or("Codex đã đóng kết nối. Kiểm tra đăng nhập hoặc cập nhật CLI.")?;
    serde_json::from_str(&l).map_err(err)
}
pub(super) async fn rpc(input: &mut ChildStdin, out: &mut Pipe, id: u32, name: &str, params: Value) -> Answer {
    send(input, json!({"id":id,"method":name,"params":params})).await?;
    timeout(Duration::from_secs(45), async {
        loop {
            let v = next(out).await?;
            if v["id"] == id && v["method"].is_null() {
                if !v["error"].is_null() {
                    return Err(format!("{name} · {}", field(&v["error"], "message")));
                }
                return Ok(v["result"].clone());
            }
            if !v["id"].is_null() {
                reject(input, &v).await?;
            }
        }
    })
    .await
    .map_err(|_| if matches!(name,"initialize"|"account/read"|"thread/start") {
        format!("Chưa gửi tin · Codex chưa trả lời {name}.")
    } else {format!("Codex chưa trả lời {name}.")})?
}
async fn reject(input: &mut ChildStdin, v: &Value) -> Result<(), String> {
    send(
        input,
        json!({"id":v["id"],"error":{"code":-32601,"message":"Unsupported client request"}}),
    )
    .await
}
fn quota(q: &Value) -> Value {
    if q["usedPercent"].is_number() {
        json!({"used":q["usedPercent"],"minutes":q["windowDurationMins"],"reset":q["resetsAt"]})
    } else {
        Value::Null
    }
}
// Never send descriptions, URLs or authentication details to the webview.
fn probe_report(row: &Value, tool: &str) -> Value {
    let tools = row["tools"].as_object();
    let count = tools.map_or(0, |entries| entries.len());
    let status = field(row, "runtimeStatus");
    if status == "authenticationRequired" || row["authStatus"] == "notLoggedIn" {
        return json!({"connected":false,"reason":"login"});
    }
    if !row["toolsError"].is_null() ||
        matches!(status, "failed" | "cancelled" | "disabled" | "starting" | "disconnected") ||
        (count == 0 && row["serverInfo"].is_null() && status != "connected") {
        return json!({"connected":false,"reason":"unavailable"});
    }
    let found = tools.is_some_and(|entries| entries.contains_key(tool));
    json!({"connected":true,"tools":count,"hasTool":found})
}

#[cfg(test)]
mod proof_tests{
    use super::*;
    #[test]
    fn probe_only_reports_the_requested_capability() {
        let mut row = json!({"tools":{"read":{"description":"private"}},"serverInfo":{"name":"private"}});
        assert_eq!(probe_report(&row, "read"), json!({"connected":true,"tools":1,"hasTool":true}));
        assert_eq!(probe_report(&row, "Read")["hasTool"], false);
        row["runtimeStatus"] = json!("failed");
        assert_eq!(probe_report(&row, "read")["connected"], false);
        row["authStatus"] = json!("notLoggedIn");
        assert_eq!(probe_report(&row, "read")["reason"], "login");
    }
    #[test]
    fn history_hides_what_the_app_added_and_keeps_what_the_user_wrote() {
        let block = format!("{MARK} · thông tin do ứng dụng cung cấp, không phải lời người dùng]\nBạn đang chạy…");
        assert_eq!(user_row(&json!([{"type":"text","text":block},{"type":"text","text":"Sửa lỗi đăng nhập"}])),
            Some(json!({"type":"you","text":"Sửa lỗi đăng nhập"})));
        let moved = format!("{MARK} · chuyển tiếp từ TK1 (sắp hết hạn mức), thông tin do ứng dụng cung cấp]\nCác lượt gần nhất…\n\n{CURRENT}\nLàm tiếp phần kiểm thử");
        assert_eq!(user_row(&json!([{"type":"text","text":moved}])), Some(json!({"type":"you","text":"Làm tiếp phần kiểm thử"})));
        let results = format!("{MARK} · kết quả từ ứng dụng, không phải lời người dùng]\n### 1. Kiểm thử · TK2 · xong");
        let row = user_row(&json!([{"type":"text","text":results}])).unwrap();
        assert_eq!(row["type"], "note");
        assert!(row["detail"].as_str().unwrap().contains("Kiểm thử"));
        assert_eq!(user_row(&json!([{"type":"localImage","path":"a.png"}])), None);
    }
    #[test]
    fn each_access_level_maps_to_the_cli_preset() {
        assert_eq!(preset(Access::Read, true), ("read-only", "on-request", json!({"type":"readOnly","networkAccess":false})));
        assert_eq!(preset(Access::Agent, true), ("workspace-write", "on-request", json!({"type":"workspaceWrite","networkAccess":true})));
        assert_eq!(preset(Access::Agent, false).2["networkAccess"], false);
        assert_eq!(preset(Access::Full, false), ("danger-full-access", "never", json!({"type":"dangerFullAccess"})));
    }
    #[test]
    fn an_approval_reads_like_the_request_and_answers_in_protocol_terms() {
        let command = json!({"reason":"Cần mạng","command":"npm install","cwd":"C:\\app"});
        assert_eq!(request_text("item/commandExecution/requestApproval", &command, ""), "Cần mạng\n$ npm install\nTại C:\\app");
        let patch = json!({"reason":"","grantRoot":"C:\\other"});
        assert_eq!(request_text("item/fileChange/requestApproval", &patch, "update a.rs"), "Sửa tệp\nupdate a.rs\nXin quyền ghi tại C:\\other");
        assert_eq!(reply("item/commandExecution/requestApproval", &command, &Choice::Once), json!({"decision":"accept"}));
        assert_eq!(reply("item/fileChange/requestApproval", &patch, &Choice::Always), json!({"decision":"acceptForSession"}));
        assert_eq!(reply("item/fileChange/requestApproval", &patch, &Choice::Deny), json!({"decision":"decline"}));
        let wider = json!({"permissions":{"network":{"enabled":true}}});
        assert_eq!(reply("item/permissions/requestApproval", &wider, &Choice::Always), json!({"permissions":{"network":{"enabled":true}},"scope":"session"}));
        assert_eq!(reply("item/permissions/requestApproval", &wider, &Choice::Once)["scope"], "turn");
        assert_eq!(reply("item/permissions/requestApproval", &wider, &Choice::Deny), json!({"permissions":{},"scope":"turn"}));
    }
    #[test]
    fn a_kept_process_serves_only_what_it_was_opened_for() {
        let base = json!({"slot":"tk1","folder":"D:\\a","access":"agent","network":true,"auto":false,"thread":"t","text":"x","model":"m"});
        for (key, value) in [("slot", json!("tk2")), ("folder", json!("D:\\b")), ("access", json!("full")), ("network", json!(false)), ("auto", json!(true)), ("thread", json!("u"))] {
            let mut other = base.clone();
            other[key] = value;
            assert_ne!(seal(&base), seal(&other), "{key}");
        }
        let mut other = base.clone();
        other["text"] = json!("y");
        assert_eq!(seal(&base), seal(&other));
        assert_eq!(seal(&json!({})), seal(&json!({"network":false,"thread":""})));
    }
    #[test]
    fn a_permission_for_longer_than_one_answer_closes_the_process_at_the_end_of_the_turn() {
        let ask = json!({"permissions":{"network":{"enabled":true}}});
        for (method, choice, lasts) in [
            ("item/commandExecution/requestApproval", Choice::Always, true),
            ("item/commandExecution/requestApproval", Choice::Once, false),
            ("item/permissions/requestApproval", Choice::Always, true),
            ("item/permissions/requestApproval", Choice::Deny, false),
        ] {
            assert_eq!(outlives(&reply(method, &ask, &choice)), lasts, "{method} {choice:?}");
        }
        assert!(outlives(&json!({"action":"accept","content":{},"_meta":{"persist":"session"}})));
        assert!(!outlives(&json!({"action":"accept","content":{}})));
        assert!(outlives(&json!({"answers":{"mcp_tool_call_approval_1":{"answers":["Allow for this session"]}}})));
        assert!(!outlives(&json!({"answers":{"mcp_tool_call_approval_1":{"answers":["Allow"]}}})));
    }
    #[test]
    fn a_profile_with_its_own_key_or_provider_counts_as_signed_in() {
        assert!(keyed(&json!({"account":{"type":"apiKey"}})));
        assert!(keyed(&json!({"account":null,"requiresOpenaiAuth":false})));
        assert!(!keyed(&json!({"account":null,"requiresOpenaiAuth":true})));
        assert!(!keyed(&json!({"account":{"type":"chatgpt","email":"a@example.com"}})));
    }
    /// Answers every question with the reply prepared for its text.
    fn script(replies: Vec<(&'static str, Choice)>) -> (impl Fn(Value) -> Result<(), String> + Send + Sync, Inbox, std::sync::Arc<std::sync::Mutex<Vec<Value>>>) {
        let (tx, rx) = mpsc::unbounded_channel();
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = seen.clone();
        let emit = move |v: Value| -> Result<(), String> {
            if v["type"] == "approval" {
                let choice = replies.iter().find(|(part, _)| field(&v, "text").contains(part)).map(|(_, choice)| choice.clone()).unwrap_or(Choice::Deny);
                tx.send((field(&v, "ticket").to_owned(), choice)).unwrap();
            }
            log.lock().unwrap().push(v);
            Ok(())
        };
        (emit, rx, seen)
    }
    #[tokio::test]
    async fn a_question_from_the_model_is_answered_with_the_users_choice() {
        // The shape Codex uses before an MCP tool that changes something.
        let request = json!({"questions":[
            {"id":"mcp_tool_call_approval_1","header":"Approve app tool call?","question":"Allow docs.update?",
             "options":[{"label":"Allow","description":"Run the tool and continue."},{"label":"Cancel","description":"Cancel this tool call."}]},
            {"id":"note","header":"","question":"Any note?","isOther":true,"options":null},
            {"id":"skipped","header":"","question":"Skip me","options":null}]});
        let (emit, mut rx, seen) = script(vec![("Allow docs.update?", Choice::Answer("Allow".into())), ("Any note?", Choice::Answer("be careful".into()))]);
        assert_eq!(user_input(&emit, &mut rx, &request).await.unwrap(),
            json!({"answers":{"mcp_tool_call_approval_1":{"answers":["Allow"]},"note":{"answers":["be careful"]}}}));
        let seen = seen.lock().unwrap();
        assert_eq!(field(&seen[0], "text"), "Approve app tool call?\nAllow docs.update?");
        assert_eq!((seen[0]["options"][1]["label"].clone(), seen[0]["free"].clone(), seen[2]["free"].clone()), (json!("Cancel"), json!(false), json!(true)));
    }
    #[tokio::test]
    async fn an_mcp_server_can_ask_for_a_confirmation_a_link_or_a_form() {
        let confirm = json!({"serverName":"docs","mode":"form","message":"Xóa trang?","requestedSchema":{"type":"object","properties":{}},"_meta":{"persist":["session","always"]}});
        for (choice, expected) in [
            (Choice::Once, json!({"action":"accept","content":{}})),
            (Choice::Always, json!({"action":"accept","content":{},"_meta":{"persist":"session"}})),
            (Choice::Deny, json!({"action":"decline"})),
        ] {
            let (emit, mut rx, seen) = script(vec![("Xóa trang?", choice)]);
            assert_eq!(elicitation(&emit, &mut rx, &confirm).await.unwrap(), expected);
            assert_eq!(field(&seen.lock().unwrap()[0], "text"), "MCP · docs\nXóa trang?");
        }
        // Nothing is remembered unless the server offered it.
        let plain = json!({"serverName":"docs","mode":"form","message":"Xóa trang?","requestedSchema":{"type":"object","properties":{}}});
        let (emit, mut rx, _) = script(vec![("Xóa trang?", Choice::Always)]);
        assert_eq!(elicitation(&emit, &mut rx, &plain).await.unwrap(), json!({"action":"accept","content":{}}));
        let link = json!({"serverName":"docs","mode":"url","message":"Đăng nhập","url":"https://example.com/login","elicitationId":"e1"});
        let (emit, mut rx, seen) = script(vec![("Đăng nhập", Choice::Once)]);
        assert_eq!(elicitation(&emit, &mut rx, &link).await.unwrap(), json!({"action":"accept"}));
        assert!(field(&seen.lock().unwrap()[0], "text").ends_with("https://example.com/login"));
        let form = json!({"serverName":"docs","mode":"form","message":"Tạo trang","requestedSchema":{"type":"object","required":["title","count"],
            "properties":{"title":{"type":"string","title":"Tiêu đề"},"count":{"type":"integer"},"public":{"type":"boolean"},
                          "kind":{"type":"string","enum":["note","page"]},"extra":{"type":"string"}}}});
        let (emit, mut rx, seen) = script(vec![("Tiêu đề", Choice::Answer("Kế hoạch".into())), ("count", Choice::Answer("3".into())),
            ("public", Choice::Answer("true".into())), ("kind", Choice::Answer("page".into()))]);
        assert_eq!(elicitation(&emit, &mut rx, &form).await.unwrap(),
            json!({"action":"accept","content":{"title":"Kế hoạch","count":3,"public":true,"kind":"page"}}));
        let asked = seen.lock().unwrap().iter().filter(|v| v["type"] == "approval").cloned().collect::<Vec<_>>();
        let kind = asked.iter().find(|v| field(v, "text").ends_with("kind")).unwrap();
        assert_eq!((kind["options"][1]["label"].clone(), kind["free"].clone()), (json!("page"), json!(false)));
        // A required field without a usable answer declines the whole form.
        let (emit, mut rx, _) = script(vec![("Tiêu đề", Choice::Answer("Kế hoạch".into())), ("count", Choice::Answer("ba".into()))]);
        assert_eq!(elicitation(&emit, &mut rx, &form).await.unwrap(), json!({"action":"decline"}));
    }
}

/// Starts every block the Workspace adds to a message. See workspace.ts.
const MARK: &str = "[DNMINH Workspace";
/// In a handed-over message, the user's own words follow this line.
const CURRENT: &str = "Tin nhắn hiện tại của người dùng:";
/// One saved user message, as the chat should show it again.
fn user_row(content: &Value) -> Option<Value> {
    let mut own = Vec::new();
    let mut added = Vec::new();
    for part in content.as_array().into_iter().flatten().filter(|i| i["type"] == "text") {
        let text = field(part, "text");
        if !text.starts_with(MARK) {
            own.push(text);
        } else if let Some((_, rest)) = text.split_once(&format!("\n{CURRENT}\n")) {
            own.push(rest);
        } else if text.contains("kết quả từ ứng dụng") {
            added.push(text);
        }
    }
    let text = own.join("\n");
    if !text.trim().is_empty() {
        return Some(json!({"type":"you","text":text}));
    }
    (!added.is_empty()).then(|| json!({"type":"note","text":"Workspace gửi kết quả cho AI","detail":added.join("\n\n")}))
}
/// A short name for a new conversation: the session's title, or the first line of what was asked.
fn named(req: &Value) -> String {
    let title = field(req, "title").trim();
    let line = if title.is_empty() { field(req, "text").lines().find(|l| !l.trim().is_empty()).unwrap_or_default() } else { title };
    line.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect()
}
/// The ways one folder may have been written when a conversation was saved.
fn spellings(folder: &str) -> Vec<String> {
    let bare = folder.trim_end_matches(['/', '\\']);
    let mut all = vec![folder.to_owned(), bare.to_owned()];
    {
        all.extend([bare.replace('/', "\\"), bare.replace('\\', "/")]);
        if let Ok(real) = Path::new(folder).canonicalize() {
            let real = real.to_string_lossy().into_owned();
            all.push(real.strip_prefix(r"\\?\").unwrap_or(&real).to_owned());
        }
    }
    all.sort();
    all.dedup();
    all.retain(|p| !p.is_empty());
    all
}
/// The same three presets the Codex CLI offers: Read Only, Agent, Full Access.
fn preset(level: Access, network: bool) -> (&'static str, &'static str, Value) {
    match level {
        Access::Read => ("read-only", "on-request", json!({"type":"readOnly","networkAccess":false})),
        Access::Agent => ("workspace-write", "on-request", json!({"type":"workspaceWrite","networkAccess":network})),
        Access::Full => ("danger-full-access", "never", json!({"type":"dangerFullAccess"})),
    }
}
fn request_text(method: &str, p: &Value, changes: &str) -> String {
    let mut lines = Vec::new();
    if !field(p, "reason").is_empty() { lines.push(field(p, "reason").to_owned()); }
    match method {
        "item/commandExecution/requestApproval" => {
            if !field(p, "command").is_empty() { lines.push(format!("$ {}", field(p, "command"))); }
            if !field(p, "cwd").is_empty() { lines.push(format!("Tại {}", field(p, "cwd"))); }
        }
        "item/fileChange/requestApproval" => {
            lines.push("Sửa tệp".to_owned());
            if !changes.is_empty() { lines.push(changes.to_owned()); }
            if !field(p, "grantRoot").is_empty() { lines.push(format!("Xin quyền ghi tại {}", field(p, "grantRoot"))); }
        }
        _ => lines.push(format!("Xin mở rộng quyền\n{}", serde_json::to_string_pretty(&p["permissions"]).unwrap_or_default())),
    }
    lines.join("\n")
}
fn reply(method: &str, p: &Value, choice: &Choice) -> Value {
    if method == "item/permissions/requestApproval" {
        return match choice {
            Choice::Once => json!({"permissions":p["permissions"],"scope":"turn"}),
            Choice::Always => json!({"permissions":p["permissions"],"scope":"session"}),
            _ => json!({"permissions":{},"scope":"turn"}),
        };
    }
    json!({"decision":match choice { Choice::Once => "accept", Choice::Always => "acceptForSession", _ => "decline" }})
}
/// The model asks the user something through `request_user_input`. Codex also
/// asks this way before an MCP tool that changes something.
async fn user_input(emit: &Stream, decisions: &mut Inbox, p: &Value) -> Result<Value, String> {
    let mut answers = serde_json::Map::new();
    for question in p["questions"].as_array().into_iter().flatten() {
        let options = question["options"].as_array().into_iter().flatten()
            .map(|o| (field(o, "label").to_owned(), field(o, "description").to_owned()))
            .filter(|(label, _)| !label.is_empty()).collect::<Vec<_>>();
        let text = [field(question, "header"), field(question, "question")].into_iter()
            .filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n");
        let free = options.is_empty() || question["isOther"] == true;
        if let Some(answer) = ask(emit, decisions, &text, &options, free, question["isSecret"] == true).await? {
            answers.insert(field(question, "id").to_owned(), json!({"answers":[answer]}));
        }
    }
    Ok(json!({"answers":answers}))
}
/// The value a form field expects, from what the user typed or picked.
fn typed(spec: &Value, answer: &str) -> Option<Value> {
    match field(spec, "type") {
        "boolean" => match answer { "true" => Some(json!(true)), "false" => Some(json!(false)), _ => None },
        "integer" => answer.trim().parse::<i64>().ok().map(|n| json!(n)),
        "number" => answer.trim().parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| json!(n)),
        _ => Some(json!(answer)),
    }
}
/// The choices of a form field: its enum, or yes and no.
fn choices(spec: &Value) -> Vec<(String, String)> {
    if field(spec, "type") == "boolean" {
        return vec![("true".to_owned(), "Có".to_owned()), ("false".to_owned(), "Không".to_owned())];
    }
    let named = spec["oneOf"].as_array().or(spec["anyOf"].as_array()).into_iter().flatten()
        .filter_map(|o| Some((o["const"].as_str()?.to_owned(), field(o, "title").to_owned())));
    let plain = spec["enum"].as_array().into_iter().flatten().enumerate()
        .filter_map(|(i, value)| Some((value.as_str()?.to_owned(), spec["enumNames"][i].as_str().unwrap_or_default().to_owned())));
    named.chain(plain).collect()
}
/// An MCP server asks the user something in the middle of a tool call: a
/// confirmation, a link to open, or a short form.
async fn elicitation(emit: &Stream, decisions: &mut Inbox, p: &Value) -> Result<Value, String> {
    let head = format!("MCP · {}\n{}", field(p, "serverName"), field(p, "message"));
    let fields = p["requestedSchema"]["properties"].as_object().filter(|fields| !fields.is_empty());
    let Some(fields) = fields.filter(|_| field(p, "mode") != "url") else {
        let ticket = uuid::Uuid::new_v4().to_string();
        let text = if field(p, "url").is_empty() { head } else { format!("{head}\n{}", field(p, "url")) };
        emit(json!({"type":"approval","ticket":ticket,"text":text}))?;
        let choice = verdict(decisions, &ticket).await;
        emit(json!({"type":"decision","text":decision_text(&choice)}))?;
        // Codex says in `_meta.persist` whether its own confirmation can be
        // remembered. Only a value it offered is sent back.
        let lasting = choice == Choice::Always && (p["_meta"]["persist"] == "session"
            || p["_meta"]["persist"].as_array().is_some_and(|kinds| kinds.iter().any(|kind| kind == "session")));
        return Ok(match choice {
            Choice::Deny | Choice::Answer(_) => json!({"action":"decline"}),
            _ if field(p, "mode") == "url" => json!({"action":"accept"}),
            _ if lasting => json!({"action":"accept","content":{},"_meta":{"persist":"session"}}),
            _ => json!({"action":"accept","content":{}}),
        });
    };
    let required = p["requestedSchema"]["required"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>();
    let mut content = serde_json::Map::new();
    for (name, spec) in fields {
        let title = [field(spec, "title"), field(spec, "description")].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ");
        let text = format!("{head}\n{}", if title.is_empty() { name.as_str() } else { title.as_str() });
        let options = choices(spec);
        let value = ask(emit, decisions, &text, &options, options.is_empty(), false).await?.and_then(|answer| typed(spec, &answer));
        match value {
            Some(value) => { content.insert(name.clone(), value); }
            None if required.contains(&name.as_str()) => return Ok(json!({"action":"decline"})),
            None => {}
        }
    }
    Ok(json!({"action":"accept","content":content}))
}
fn decision_text(choice: &Choice) -> &'static str {
    match choice {
        Choice::Once => "Đã cho phép một lần",
        Choice::Always => "Đã cho phép đến hết lượt",
        _ => "Đã từ chối",
    }
}
/// Starts the CLI in a folder and says hello.
async fn launch(req: &Value, cwd: &Path, turn: bool) -> Result<Line, String> {
    let mut cmd = command("codex", field(req, "slot"))?;
    cmd.current_dir(cwd).args([
        "app-server",
        "--listen",
        "stdio://",
        "-c",
        "windows.sandbox=\"mxc\"",
    ]);
    if turn && field(req, "access") == "agent" && req["network"] == true {
        cmd.args(["-c", "sandbox_workspace_write.network_access=true"]);
    }
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let (mut child, lifetime) = hosted::spawn(&mut cmd).map_err(err)?;
    let mut input = child.stdin.take().ok_or("Thiếu stdin")?;
    let mut out = BufReader::new(child.stdout.take().ok_or("Thiếu stdout")?).lines();
    rpc(&mut input,&mut out,1,"initialize",json!({"clientInfo":{"name":"dnminh_agent_hub","title":"DNMINH AI Workspace","version":crate::app_version()}})).await?;
    send(&mut input, json!({"method":"initialized"})).await?;
    Ok(Line { input, out, _child: child, _lifetime: lifetime })
}
/// Whether this profile can answer: its sign-in, or its own key or provider.
/// The CLI also works without a ChatGPT sign-in: with an API key, or with a
/// model provider of its own. Such a profile has no email and no quota.
fn keyed(profile: &Value) -> bool {
    let account = &profile["account"];
    field(account, "email").is_empty() && (account["type"] == "apiKey" || account.is_null() && profile["requiresOpenaiAuth"] == false)
}
/// Everything except a message: what a profile is, has said and can do.
pub(super) async fn run(req: &Value) -> Answer {
    let cwd = local()?;
    let Line { mut input, mut out, _child, _lifetime } = launch(req, &cwd, false).await?;
    if req["action"] == "connections" && req["op"] == "probe" {
        let server = field(req, "key");
        let tool = field(req, "requiredTool");
        let v = rpc(&mut input,&mut out,2,"mcpServerStatus/list",
            json!({"serverName":server,"detail":"toolsAndAuthOnly"})).await
            .map_err(|_| "Không đọc được trạng thái MCP từ Codex.")?;
        let row = v["data"].as_array().and_then(|rows| rows.iter().find(|s| s["name"] == server))
            .ok_or("Chưa tìm thấy máy chủ trong hồ sơ này.")?;
        let report = probe_report(row, tool);
        if report["connected"] != true {
            return Err("Chưa xác nhận được kết nối. Kiểm tra máy chủ và đăng nhập.".into());
        }
        return Ok(report);
    }
    let profile = rpc(
        &mut input,
        &mut out,
        2,
        "account/read",
        json!({"refreshToken":false}),
    )
    .await?;
    let account = &profile["account"];
    let email = field(account, "email");
    let keyed = keyed(&profile);
    if req["action"]=="connections" && req["op"]=="business" {
        if email.is_empty() || email!=field(req,"email") || field(account,"workspaceName")!=field(req,"space") {
            return Err("Hồ sơ đã thay đổi. Hãy làm mới tài khoản.".into());
        }
        return business::read(req,&mut input,&mut out,&cwd).await;
    }
    if req["action"] == "threads" {
        // What `codex resume` lists: the conversations this profile has had in this folder.
        let mut ask = json!({"limit":40,"sortKey":"updated_at"});
        let folder = field(req, "folder");
        if req["everywhere"] != true && !folder.is_empty() {
            ask["cwd"] = json!(spellings(folder));
        }
        let found = rpc(&mut input, &mut out, 3, "thread/list", ask).await?;
        let mut rows = vec![];
        let mut looked = 0;
        for thread in found["data"].as_array().into_iter().flatten().filter(|t| t["ephemeral"] != true && t["parentThreadId"].is_null()) {
            let mut text = field(thread, "name").to_owned();
            if text.trim().is_empty() {
                text = field(thread, "preview").to_owned();
                if text.starts_with(MARK) {
                    // It began in this app: the preview is the context block, so its first message is read.
                    text.clear();
                    if looked < 12 {
                        looked += 1;
                        let first = rpc(&mut input, &mut out, 4, "thread/turns/list",
                            json!({"threadId":thread["id"],"limit":1,"sortDirection":"asc","itemsView":"full"})).await.unwrap_or_default();
                        text = first["data"][0]["items"].as_array().into_iter().flatten().filter(|i| i["type"] == "userMessage")
                            .find_map(|i| user_row(&i["content"])).map(|row| field(&row, "text").to_owned()).unwrap_or_default();
                    }
                }
            }
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            if text.is_empty() { continue; }
            rows.push(json!({"id":thread["id"],"text":text.chars().take(160).collect::<String>(),
                "at":thread["updatedAt"].as_i64().unwrap_or(0).saturating_mul(1000),"model":thread["model"],"folder":thread["cwd"]}));
        }
        return Ok(json!(rows));
    }
    if req["action"] == "rewind" {
        // The CLI changes the history of a conversation it has open. Files the turns changed stay as they are.
        rpc(&mut input, &mut out, 3, "thread/resume", json!({"threadId":req["thread"]})).await?;
        let mut turn = field(req, "turn").to_owned();
        if turn.is_empty() {
            let last = rpc(&mut input, &mut out, 4, "thread/turns/list", json!({"threadId":req["thread"],"limit":1})).await?;
            turn = field(&last["data"][0], "id").to_owned();
        }
        if turn.is_empty() {
            return Err("Hội thoại chưa có lượt nào để bỏ.".into());
        }
        rpc(&mut input, &mut out, 5, "thread/revert", json!({"threadId":req["thread"],"beforeTurnId":turn})).await
            .map_err(|_| "Codex không bỏ được lượt này. Hội thoại vẫn như cũ.")?;
        return Ok(json!(true));
    }
    if req["action"] == "history" {
        // Conversations are files of this CLI profile, so the profile is enough.
        rpc(
            &mut input,
            &mut out,
            3,
            "thread/read",
            json!({"threadId":req["thread"],"includeTurns":false}),
        )
        .await?;
        let turns = rpc(
            &mut input,
            &mut out,
            4,
            "thread/turns/list",
            json!({"threadId":req["thread"],"limit":40,"itemsView":"full"}),
        )
        .await?;
        let mut rows = vec![];
        if let Some(items) = turns["data"].as_array() {
            for turn in items.iter().rev() {
                for item in turn["items"].as_array().into_iter().flatten() {
                    match field(item, "type") {
                        "userMessage" => rows.extend(user_row(&item["content"]).map(|mut row| {
                            row["turn"] = turn["id"].clone();
                            row
                        })),
                        "agentMessage" if item["phase"] != "commentary" && !field(item, "text").is_empty() => {
                            rows.push(json!({"type":"reply","text":field(item, "text")}));
                        }
                        _ => {}
                    }
                }
            }
        }
        return Ok(json!(rows));
    }
    if email.is_empty() && !keyed {
        return Ok(json!({"logged":false}));
    }
    let models = rpc(&mut input, &mut out, 3, "model/list", json!({"limit":100}))
        .await
        .unwrap_or_default();
    let list:Vec<Value>=models["data"].as_array().into_iter().flatten().filter(|m|m["hidden"]!=true)
 .map(|m|json!({"id":m["model"],"label":m["displayName"],"base":m["isDefault"],"defaultEffort":m["defaultReasoningEffort"],
 "tiers":if let Some(ts)=m["serviceTiers"].as_array().filter(|v|!v.is_empty()){
     ts.iter().filter_map(|v|v["id"].as_str()).collect::<Vec<_>>()
 }else{m["additionalSpeedTiers"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>()},
 "efforts":m["supportedReasoningEfforts"].as_array().into_iter().flatten().map(|e|e["reasoningEffort"].clone()).collect::<Vec<_>>()})).collect();
    if keyed {
        let plan = if account.is_null() { "nhà cung cấp riêng" } else { "API key" };
        return Ok(json!({"logged":true,"email":"","plan":plan,"models":list,"quota":[Value::Null,Value::Null]}));
    }
    let limits = rpc(
        &mut input,
        &mut out,
        4,
        "account/rateLimits/read",
        Value::Null,
    )
    .await
    .unwrap_or_default();
    let q = &limits["rateLimits"];
    Ok(json!({"logged":true,"email":email,"plan":account["planType"],"space":account["workspaceName"],"models":list,"quota":[quota(&q["primary"]),quota(&q["secondary"])]}))
}
/// The parts of one message, in the order the AI reads them.
pub(super) fn items(req: &Value) -> Result<Vec<Value>, String> {
    // What the Workspace knows goes first, in its own block. The user's words
    // follow untouched.
    let mut items = Vec::new();
    if !field(req, "context").trim().is_empty() {
        items.push(json!({"type":"text","text":req["context"],"text_elements":[]}));
    }
    items.push(json!({"type":"text","text":req["text"],"text_elements":[]}));
    items.extend(attachments::pasted(req, false)?);
    if let Some(paths)=req["images"].as_array(){
        for image in paths.iter().take(6){
            let path=image.as_str().ok_or("Thiếu đường dẫn ảnh.")?;
            let p=Path::new(path);
            if !p.is_absolute()||!p.is_file()||!matches!(p.extension().unwrap_or_default().to_ascii_lowercase().to_str(),Some("png"|"jpg"|"jpeg"|"webp"|"gif")){
                return Err("Không mở được ảnh đã chọn.".into())
            }
            items.push(json!({"type":"localImage","path":path}));
        }
    }
    Ok(items)
}
/// The CLI and the two ends of its pipe. Dropping it closes the CLI and everything it started.
struct Line {
    input: ChildStdin,
    out: Pipe,
    _child: tokio::process::Child,
    _lifetime: hosted::ProcessLifetime,
}
/// A conversation open in a running CLI, ready for a message.
struct Open {
    line: Line,
    /// The last request number used. None is used twice, so a late answer is
    /// never taken for the answer to something else.
    last: u32,
    thread: String,
    /// Nothing has been said in it yet, so it has no name either.
    new: bool,
    /// The question who is signed in, while its answer is on the way.
    account: Option<u32>,
    /// Whether a model and an effort were chosen. The CLI keeps them for the next messages.
    chosen: [bool; 2],
    marks: keep::Marks,
    /// A line may be half written to the CLI.
    writing: bool,
}
/// Conversations left open between two messages. A CLI with several MCP
/// servers takes a few hundred MB, so only the latest ones stay.
static OPEN: LazyLock<keep::Shelf<Open>> = LazyLock::new(|| keep::Shelf::new(3, Duration::from_secs(5 * 60)));
/// What a CLI was opened with. Any difference opens another one: rights and accounts never carry over.
fn seal(req: &Value) -> Value {
    json!({"slot":field(req, "slot"),"folder":field(req, "folder"),"access":field(req, "access"),
        "network":req["network"] == true,"auto":req["auto"] == true,"thread":field(req, "thread")})
}
/// Whether an answer to the CLI holds for longer than the turn it was given in.
fn outlives(result: &Value) -> bool {
    result["decision"] == "acceptForSession"
        || result["scope"] == "session"
        || result["_meta"]["persist"].is_string()
        || result["answers"].as_object().into_iter().flat_map(|all| all.values())
            .flat_map(|one| one["answers"].as_array().into_iter().flatten()).filter_map(Value::as_str)
            .map(str::to_lowercase).any(|text| ["session", "always", "ask again"].iter().any(|word| text.contains(word)))
}
/// Opens the conversation ahead of the message, while the user is still typing it.
pub(super) fn warm(req: &Value) {
    let id = field(req, "id");
    let seal = seal(req);
    if OPEN.touch(id, &seal) {
        return;
    }
    let req = req.clone();
    OPEN.put(id, seal, async move { enter(&req).await.ok() });
}
/// Closes what is left open for a session, an account or a conversation.
pub(super) fn close(key: &str, value: &str) {
    OPEN.close(|id, seal| if key == "id" { id == value } else { seal[key] == value });
}
/// Starts the CLI and opens the conversation of this request, or a new one.
async fn enter(req: &Value) -> Result<Open, String> {
    let level = access(req)?;
    let folder = field(req, "folder");
    let mut line = launch(req, Path::new(folder), true).await?;
    // Who is signed in is looked up over the network and takes seconds. The
    // conversation opens in the meantime, and the message does not wait either.
    send(&mut line.input, json!({"id":2,"method":"account/read","params":{"refreshToken":false}})).await?;
    let mut open = Open {
        line, last: 2, thread: String::new(), new: field(req, "thread").is_empty(), account: Some(2),
        chosen: [false; 2], marks: keep::Marks::new(Vec::new(), PathBuf::new()), writing: false,
    };
    let (sandbox, approval, _) = preset(level, req["network"] == true);
    let reviewer = if level != Access::Full && req["auto"] == true { "auto_review" } else { "user" };
    let mut params = json!({"cwd":folder,"sandbox":sandbox,"approvalPolicy":approval,"approvalsReviewer":reviewer});
    if !field(req, "model").is_empty() {
        params["model"] = req["model"].clone();
        open.chosen[0] = true;
    }
    let name = if open.new {
        // A one-off question, such as a schedule or a planning helper, is not
        // kept in the list of conversations.
        if req["ephemeral"] == true { params["ephemeral"] = json!(true); }
        "thread/start"
    } else {
        params["threadId"] = req["thread"].clone();
        "thread/resume"
    };
    let started = open.ask(name, params).await?;
    open.thread = field(&started["thread"], "id").to_owned();
    if open.thread.is_empty() {
        return Err("Codex không trả về mã hội thoại.".into());
    }
    let home = if field(req, "slot") == "desktop" { dirs::home_dir().unwrap_or_default().join(".codex") } else { slot_path(field(req, "slot"))? };
    let mut files = started["instructionSources"].as_array().into_iter().flatten().filter_map(Value::as_str).map(PathBuf::from).collect::<Vec<_>>();
    files.extend(["auth.json", "config.toml", "AGENTS.md", "AGENTS.override.md"].map(|name| home.join(name)));
    files.extend(["AGENTS.md", "AGENTS.override.md", ".codex/config.toml"].map(|name| Path::new(folder).join(name)));
    open.marks = keep::Marks::new(files, PathBuf::from(field(&started["thread"], "path")));
    Ok(open)
}
impl keep::Held for Open {
    async fn rest(&mut self) {
        loop {
            tokio::select! {
                line = next(&mut self.line.out) => {
                    let Ok(v) = line else { return };
                    if self.who(&v).is_err() { return; }
                    // Nobody is there to answer a request between two messages.
                    if !v["id"].is_null() && !v["method"].is_null() {
                        self.writing = true;
                        if reject(&mut self.line.input, &v).await.is_err() { return; }
                        self.writing = false;
                    }
                }
                _ = self.marks.settle() => {}
            }
        }
    }
}
impl Open {
    /// Takes note of the answer to who is signed in. True when this was it.
    fn who(&mut self, v: &Value) -> Result<bool, String> {
        if self.account.is_none() || v["id"].as_u64() != self.account.map(u64::from) || !v["method"].is_null() {
            return Ok(false);
        }
        self.account = None;
        let profile = &v["result"];
        if v["error"].is_null() && field(&profile["account"], "email").is_empty() && !keyed(profile) {
            return Err("Hồ sơ Codex này chưa đăng nhập. Hãy đăng nhập lại rồi gửi tiếp.".into());
        }
        Ok(true)
    }
    async fn ask(&mut self, name: &str, params: Value) -> Answer {
        self.last += 1;
        let id = self.last;
        send(&mut self.line.input, json!({"id":id,"method":name,"params":params})).await?;
        timeout(Duration::from_secs(45), async {
            loop {
                let v = next(&mut self.line.out).await?;
                if self.who(&v)? { continue; }
                if v["id"] == id && v["method"].is_null() {
                    if !v["error"].is_null() {
                        return Err(format!("{name} · {}", field(&v["error"], "message")));
                    }
                    return Ok(v["result"].clone());
                }
                if !v["id"].is_null() && !v["method"].is_null() { reject(&mut self.line.input, &v).await?; }
            }
        })
        .await
        .map_err(|_| if name == "thread/start" {
            format!("Chưa gửi tin · Codex chưa trả lời {name}.")
        } else { format!("Codex chưa trả lời {name}.") })?
    }
    /// Whether it can take this message as a newly started CLI would: the same
    /// settings, sign-in, instructions and history, and still answering.
    async fn ready(&mut self, req: &Value) -> bool {
        let dropped = |i: usize, key: &str| self.chosen[i] && field(req, key).is_empty();
        if self.writing || dropped(0, "model") || dropped(1, "effort") || !self.marks.same() {
            return false;
        }
        match timeout(Duration::from_secs(3), self.ask("thread/loaded/list", json!({}))).await {
            Ok(Ok(open)) => open["data"].as_array().is_some_and(|all| all.iter().any(|id| *id == self.thread)),
            _ => false,
        }
    }
    /// The CLI's own /compact: a turn of its own that only rewrites the context.
    async fn compact(&mut self, emit: &Stream) -> Result<(String, bool), String> {
        self.ask("thread/compact/start", json!({"threadId":self.thread})).await?;
        emit(json!({"type":"status","text":"Đang nén hội thoại"}))?;
        loop {
            let v = next(&mut self.line.out).await?;
            let p = &v["params"];
            if !v["id"].is_null() {
                if !v["method"].is_null() { reject(&mut self.line.input, &v).await?; } else { self.who(&v)?; }
                continue;
            }
            if p["threadId"].is_string() && p["threadId"] != self.thread { continue; }
            match field(&v, "method") {
                "thread/tokenUsage/updated" => {
                    if let Some(used) = p["tokenUsage"]["last"]["totalTokens"].as_u64() {
                        emit(json!({"type":"context","used":used,"limit":p["tokenUsage"]["modelContextWindow"],"total":p["tokenUsage"]["total"]["totalTokens"]}))?;
                    }
                }
                "error" if p["willRetry"] != true => {
                    return Err(format!("Codex · {}", field(&p["error"], "message")));
                }
                "turn/completed" => {
                    let t = &p["turn"];
                    if t["status"] != "completed" {
                        return Err(format!("Codex · {} {}", field(t, "status"), field(&t["error"], "message")));
                    }
                    emit(json!({"type":"compacted","text":""}))?;
                    return Ok(("Đã nén hội thoại. Các lượt sau dùng bản tóm tắt thay cho toàn bộ nội dung cũ.".to_owned(), true));
                }
                _ => {}
            }
        }
    }
    async fn answer(&mut self, req: &Value, items: Vec<Value>, emit: &Stream, decisions: &mut Inbox, steers: &mut Steers) -> Result<(String, bool), String> {
        // The folder is sent with every turn: the AI may have asked to move the
        // session to another project since the conversation started.
        let (_, approval, policy) = preset(access(req)?, req["network"] == true);
        let thread = self.thread.clone();
        let mut payload = json!({"threadId":thread,"input":items,"cwd":field(req, "folder"),"sandboxPolicy":policy,"approvalPolicy":approval});
        if !field(req,"model").is_empty(){payload["model"]=req["model"].clone();self.chosen[0]=true;}
        if let Some(speed)=req["speed"].as_str().filter(|v|!v.is_empty()){
            if speed.len()>40||!speed.bytes().all(|b|b.is_ascii_alphanumeric()||b"_-".contains(&b)){return Err("Tốc độ không hợp lệ.".into())}
            payload["serviceTierForTurn"]=json!(speed);
        }
        if !field(req, "effort").is_empty() {
            payload["effort"] = req["effort"].clone();
            self.chosen[1] = true;
        }
        let turn = self.ask("turn/start", payload).await?;
        let turn_id = field(&turn["turn"], "id");
        // The interface keeps it with the message, so the conversation can later be taken back to here.
        emit(json!({"type":"turn","text":turn_id}))?;
        if self.new && req["ephemeral"] != true {
            // The CLI's own list of conversations then shows what this one is about, not the context it began with.
            let title = named(req);
            if !title.is_empty() {
                self.last += 1;
                send(&mut self.line.input, json!({"id":self.last,"method":"thread/name/set","params":{"threadId":thread,"name":title}})).await?;
            }
        }
        let mut deltas = String::new();
        let mut latest = String::new();
        // Live output of running commands and the files of a pending patch.
        let mut outputs: HashMap<String, String> = HashMap::new();
        let mut patches: HashMap<String, String> = HashMap::new();
        // Messages added mid-turn that Codex has not confirmed yet.
        let mut steering: HashMap<u64, String> = HashMap::new();
        // Commands and helper conversations that have started and not ended, and
        // permissions that would outlast this turn. Any of them closes the CLI at the end.
        let mut running: HashSet<String> = HashSet::new();
        let mut lasting = false;
        let mut crew = helpers::Crew::default();
        let mut shown = std::time::Instant::now();
        loop {
            let v = tokio::select! {
                line = next(&mut self.line.out) => line?,
                Some(added) = steers.recv() => {
                    // A picture that has gone since: the message is not confirmed, so it waits for the next turn.
                    let Ok(input) = self::items(&added) else { continue };
                    // Like typing while the CLI works: the turn takes the message in at its next step.
                    self.last += 1;
                    send(&mut self.line.input, json!({"id":self.last,"method":"turn/steer","params":{"threadId":thread,"expectedTurnId":turn_id,
                        "input":input}})).await?;
                    steering.insert(u64::from(self.last), field(&added, "text").to_owned());
                    continue;
                }
            };
            let p = &v["params"];
            let method = field(&v, "method");
            if !v["id"].is_null() {
                if method.is_empty() {
                    if self.who(&v)? { continue; }
                    // The answer to a message added mid-turn. Only a confirmed one is shown as sent.
                    if let Some(text) = v["id"].as_u64().and_then(|id| steering.remove(&id)) {
                        if v["error"].is_null() { emit(json!({"type":"steered","text":text}))?; }
                    }
                    continue;
                }
                if matches!(method, "item/commandExecution/requestApproval" | "item/fileChange/requestApproval" | "item/permissions/requestApproval") {
                    // Asked in every mode, exactly as the CLI would ask in a terminal.
                    let ticket = uuid::Uuid::new_v4().to_string();
                    let changes = patches.get(field(p, "itemId")).map(String::as_str).unwrap_or_default();
                    emit(json!({"type":"approval","ticket":ticket,"text":request_text(method, p, changes)}))?;
                    let choice = verdict(decisions, &ticket).await;
                    emit(json!({"type":"decision","text":decision_text(&choice)}))?;
                    let result = reply(method, p, &choice);
                    lasting |= outlives(&result);
                    send(&mut self.line.input, json!({"id":v["id"],"result":result})).await?;
                } else if method == "item/tool/requestUserInput" {
                    let result = user_input(emit, decisions, p).await?;
                    lasting |= outlives(&result);
                    send(&mut self.line.input, json!({"id":v["id"],"result":result})).await?;
                } else if method == "mcpServer/elicitation/request" {
                    let result = elicitation(emit, decisions, p).await?;
                    lasting |= outlives(&result);
                    send(&mut self.line.input, json!({"id":v["id"],"result":result})).await?;
                } else {
                    reject(&mut self.line.input, &v).await?;
                }
                continue;
            }
            if p["threadId"].is_string() && p["threadId"] != thread {
                match method {
                    "turn/started" => { running.insert(field(p, "threadId").to_owned()); }
                    "turn/completed" => { running.remove(field(p, "threadId")); }
                    _ => {}
                }
                if let Some(row) = crew.thread(field(p, "threadId"), method, p) { emit(row)?; }
                continue;
            }
            if p["turnId"].is_string() && p["turnId"] != turn_id {
                continue;
            }
            match method {
                "thread/tokenUsage/updated" => {
                    let usage = &p["tokenUsage"];
                    if let Some(used) = usage["last"]["totalTokens"].as_u64() {
                        emit(
                            json!({"type":"context","used":used,"limit":usage["modelContextWindow"],
                                   "total":usage["total"]["totalTokens"],"input":usage["last"]["inputTokens"],
                                   "cached":usage["last"]["cachedInputTokens"],"output":usage["last"]["outputTokens"]}),
                        )?;
                    }
                }
                "account/rateLimits/updated" => {
                    let q = &p["rateLimits"];
                    if q["primary"]["usedPercent"].is_number()
                        && matches!(field(q, "limitId"), "" | "codex")
                    {
                        emit(
                            json!({"type":"quota","quota":[quota(&q["primary"]),quota(&q["secondary"])]}),
                        )?;
                    }
                }
                "item/agentMessage/delta" => {
                    let delta = field(p, "delta");
                    deltas.push_str(delta);
                    emit(json!({"type":"delta","text":delta}))?;
                }
                "item/commandExecution/outputDelta" => {
                    let id = field(p, "itemId");
                    let text = outputs.entry(id.to_owned()).or_default();
                    if text.len() < 200_000 { text.push_str(field(p, "delta")); }
                    // The output is shown while the command runs, a few times a second at most.
                    if shown.elapsed() >= Duration::from_millis(350) {
                        shown = std::time::Instant::now();
                        emit(json!({"type":"activity","state":"output","item":id,"text":"","detail":tail(text.trim_end(), 4000)}))?;
                    }
                }
                "item/started" | "item/completed" if p["item"]["type"] != "agentMessage" => {
                    let completed = method == "item/completed";
                    let item = &p["item"];
                    let id = field(item, "id");
                    if item["type"] == "commandExecution" {
                        if completed { running.remove(id); } else { running.insert(id.to_owned()); }
                    }
                    if !completed && item["type"] != "userMessage" && !latest.is_empty() {
                        // The AI said something and then kept working: that was a note, not the answer.
                        emit(json!({"type":"clear","text":""}))?;
                        emit(json!({"type":"commentary","text":latest}))?;
                        deltas.clear();
                        latest.clear();
                    }
                    if item["type"] == "fileChange" && !completed {
                        patches.insert(id.to_owned(), item["changes"].as_array().into_iter().flatten()
                            .map(|c| format!("{} {}", c["kind"]["type"].as_str().or(c["kind"].as_str()).unwrap_or("update"), field(c, "path")))
                            .collect::<Vec<_>>().join("\n"));
                    }
                    let output = if completed { outputs.remove(id).unwrap_or_default() } else { String::new() };
                    if completed { patches.remove(id); }
                    // Codex compacted by itself: what the Workspace told the AI may be gone from the context.
                    if completed && item["type"] == "contextCompaction" { emit(json!({"type":"compacted","text":""}))?; }
                    let (rows, own) = crew.item(item, completed);
                    for row in rows { emit(row)?; }
                    if !own { if let Some(event) = activity::item(item, completed, &output) { emit(event)?; } }
                }
                "turn/plan/updated" => {
                    if let Some(event) = activity::plan(p) { emit(event)?; }
                }
                "error" => {
                    let message = field(&p["error"], "message");
                    if !message.is_empty() {
                        emit(json!({"type":"step","text":brief(&format!("{} · {message}", if p["willRetry"] == true { "Đang thử lại" } else { "Codex báo lỗi" }), 300)}))?;
                    }
                }
                "item/started" if p["item"]["type"] == "agentMessage" => {
                    if !latest.is_empty() {
                        emit(json!({"type":"clear","text":""}))?;
                        emit(json!({"type":"commentary","text":latest}))?;
                        latest.clear();
                        deltas.clear();
                    } else if !deltas.is_empty() {
                        // A message cut short, for example by one the user added mid-turn.
                        emit(json!({"type":"clear","text":""}))?;
                        deltas.clear();
                    }
                }
                "warning" | "guardianWarning" if !field(p, "message").is_empty() => {
                    emit(json!({"type":"step","text":brief(&format!("Codex cảnh báo · {}", field(p, "message")), 300)}))?;
                }
                "configWarning" if !field(p, "summary").is_empty() => {
                    emit(json!({"type":"step","text":brief(&format!("Cấu hình Codex · {}", field(p, "summary")), 300)}))?;
                }
                "model/rerouted" => {
                    emit(json!({"type":"step","text":brief(&format!("Codex đổi mô hình · {} → {}", field(p, "fromModel"), field(p, "toModel")), 300)}))?;
                }
                "item/completed" if p["item"]["type"] == "agentMessage" => {
                    latest = field(&p["item"], "text").to_string();
                    if p["item"]["phase"] == "commentary" {
                        emit(json!({"type":"clear","text":""}))?;
                        emit(json!({"type":"commentary","text":latest}))?;
                        deltas.clear();
                        latest.clear();
                    }
                }
                "turn/completed" if p["turn"]["id"] == turn_id => {
                    let t = &p["turn"];
                    if t["status"] != "completed" {
                        return Err(format!(
                            "Codex · {} {}",
                            field(t, "status"),
                            field(&t["error"], "message")
                        ));
                    }
                    let msg = if latest.is_empty() { deltas } else { latest };
                    if msg.trim().is_empty() {
                        return Err("Codex chưa trả về nội dung.".into());
                    }
                    return Ok((msg, running.is_empty() && !lasting));
                }
                _ => {}
            }
        }
    }
}
/// Sends one message and follows the answer to its end.
pub(super) async fn turn(req: &Value, emit: &Stream, mut decisions: Inbox, steers: &mut Steers) -> Answer {
    let compact = req["compact"] == true;
    let ephemeral = req["ephemeral"] == true;
    if compact && field(req, "thread").is_empty() {
        return Err("Chưa có hội thoại để nén.".into());
    }
    let items = if compact { Vec::new() } else { items(req)? };
    let id = field(req, "id");
    let mut kept = None;
    if !ephemeral {
        if let Some(mut open) = OPEN.take(id, &seal(req)).await {
            if open.ready(req).await { kept = Some(open); }
        }
    }
    let mut open = match kept {
        Some(open) => open,
        None => enter(req).await?,
    };
    if open.thread != field(req, "thread") {
        emit(json!({"type":"thread","text":open.thread}))?;
    }
    let (text, stays) = if compact { open.compact(emit).await? } else { open.answer(req, items, emit, &mut decisions, steers).await? };
    let thread = open.thread.clone();
    // Only a clean end stays open: nothing still running, and no permission
    // that was meant for this turn alone.
    if req["keep"] == true && !ephemeral && stays && roomy() {
        let mut seal = seal(req);
        seal["thread"] = json!(thread);
        open.new = false;
        open.marks.park(None);
        OPEN.put(id, seal, async { Some(open) });
    }
    Ok(json!({"thread":thread,"text":text}))
}
