use super::*;
use crate::modules::claude_account::{self, AgentHubLoginError};
use std::collections::HashSet;

/// The account of the app's own store a Claude run signs in with, or `None`
/// for the login already on this computer. The id names a file in the store,
/// so only a plain identifier is let through.
fn stored_account<'a>(kind: &str, slot: &'a str) -> Result<Option<&'a str>, String> {
    if kind != "claude" || slot.is_empty() {
        return Ok(None);
    }
    if slot.len() > 80 || !slot.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        return Err("Tài khoản Claude không hợp lệ.".into());
    }
    Ok(Some(slot))
}
/// Whether the CLI's own words say the login was refused or has run out.
fn login_refused(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    ["api error: 401", "authentication_error", "oauth token has expired", "oauth token revoked", "invalid api key",
        "invalid bearer token", "not logged in", "run /login"].iter().any(|sign| text.contains(*sign))
}
/// One sentence for the user: what went wrong and where to fix it.
fn login_expired(stored: bool) -> &'static str {
    if stored {
        "Claude từ chối đăng nhập của tài khoản này vì đã hết hạn hoặc bị thu hồi; hãy mở trang tài khoản Claude để đăng nhập lại."
    } else {
        "Đăng nhập Claude sẵn trên máy đã hết hạn hoặc bị thu hồi; hãy mở trang tài khoản Claude để đăng nhập lại hoặc chọn tài khoản khác cho phiên."
    }
}
/// The app's log gets one line when a Claude Code turn starts and one when it
/// ends, however it ends: which program ran, which login it used and how the
/// program exited. Never a token.
struct TurnLog {
    program: String,
    login: String,
    exit: Option<String>,
}
impl TurnLog {
    fn start(program: &std::ffi::OsStr, stored: Option<&str>) -> Self {
        let log = Self { program: program.to_string_lossy().into_owned(), login: stored.unwrap_or("máy").to_owned(), exit: None };
        crate::modules::logger::log_info(&format!("[Agent Hub] Bắt đầu lượt Claude Code: tệp chạy={}, đăng nhập={}", log.program, log.login));
        log
    }
    fn exited(&mut self, status: std::process::ExitStatus) {
        self.exit = Some(status.code().map_or_else(|| "không có".to_owned(), |code| code.to_string()));
    }
}
impl Drop for TurnLog {
    fn drop(&mut self) {
        crate::modules::logger::log_info(&format!(
            "[Agent Hub] Kết thúc lượt Claude Code: tệp chạy={}, đăng nhập={}, mã thoát={}",
            self.program,
            self.login,
            self.exit.as_deref().unwrap_or("chưa có (lượt bị dừng trước khi CLI thoát)")
        ));
    }
}

/// The models Claude Code offers, as the model menu needs them. Only the model
/// list of the answer is read: the rest names the account and is dropped here,
/// never logged and never handed on.
fn claude_model_list(answer: &Value) -> Vec<Value> {
    answer["response"]["response"]["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|model| {
            let id = model["value"].as_str().filter(|id| !id.is_empty())?;
            let efforts: Vec<&str> = model["supportedEffortLevels"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            let tiers: Vec<&str> = if model["supportsFastMode"] == true { vec!["fast"] } else { vec![] };
            Some(json!({
                "id": id,
                "label": model["displayName"].as_str().unwrap_or(id),
                "resolved": model["resolvedModel"].as_str().unwrap_or(""),
                "base": id == "default",
                "efforts": efforts,
                "tiers": tiers,
            }))
        })
        .collect()
}
/// The list is remembered per account for half an hour, and asked again as soon
/// as the program on disk changes, which is what an update does.
type KnownModels = std::sync::Mutex<std::collections::HashMap<String, (String, std::time::Instant, Vec<Value>)>>;
static MODELS: std::sync::OnceLock<KnownModels> = std::sync::OnceLock::new();
fn known_models(account: &str, stamp: &str) -> Option<Vec<Value>> {
    let (seen, at, list) = MODELS.get_or_init(Default::default).lock().ok()?.get(account).cloned()?;
    (seen == stamp && at.elapsed() < Duration::from_secs(1800)).then_some(list)
}
fn keep_models(account: &str, stamp: String, list: &[Value]) {
    if list.is_empty() { return; }
    if let Ok(mut lists) = MODELS.get_or_init(Default::default).lock() {
        lists.insert(account.to_owned(), (stamp, std::time::Instant::now(), list.to_vec()));
    }
}
fn program_stamp(program: &std::ffi::OsStr) -> String {
    std::fs::metadata(program).map(|file| format!("{}:{:?}", file.len(), file.modified().ok())).unwrap_or_default()
}
/// Asks Claude Code what it offers this login. Its start-up answer carries the
/// list, so no turn is spent. Any failure gives an empty list, and the menu then
/// shows its own short list.
async fn claude_models(slot: &str, token: Option<&str>) -> Vec<Value> {
    let Ok(mut cmd) = command("claude", "") else { return vec![] };
    let stamp = program_stamp(cmd.as_std().get_program());
    if let Some(list) = known_models(slot, &stamp) { return list; }
    let Ok(folder) = local() else { return vec![] };
    if let Some(token) = token {
        cmd.env(CLAUDE_TOKEN, token);
    }
    cmd.args(["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--no-session-persistence"])
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let Ok((mut child, _job)) = hosted::spawn(&mut cmd) else { return vec![] };
    let Some(stdout) = child.stdout.take() else { return vec![] };
    let mut input = child.stdin.take();
    let mut out = BufReader::new(stdout).lines();
    let ask = json!({"type":"control_request","request_id":"models","request":{"subtype":"initialize"}});
    let answer = timeout(Duration::from_secs(10), async {
        write(&mut input, &ask).await.ok()?;
        while let Ok(Some(line)) = out.next_line().await {
            let Ok(value) = serde_json::from_str::<Value>(&line) else { continue };
            if value["type"] == "control_response" {
                return Some(claude_model_list(&value));
            }
        }
        None
    })
    .await;
    let _ = child.kill().await;
    let list = answer.ok().flatten().unwrap_or_default();
    keep_models(slot, stamp, &list);
    list
}
/// Asks Antigravity what it offers. No message is sent.
async fn agy_models() -> Vec<Value> {
    let Ok(mut cmd) = command("agy", "") else { return vec![] };
    let stamp = program_stamp(cmd.as_std().get_program());
    if let Some(list) = known_models("agy", &stamp) { return list; }
    let Ok(folder) = local() else { return vec![] };
    cmd.arg("models").current_dir(folder).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
    let Ok((child, _job)) = hosted::spawn(&mut cmd) else { return vec![] };
    let Ok(Ok(out)) = timeout(Duration::from_secs(15), child.wait_with_output()).await else { return vec![] };
    let list = agy::models(&String::from_utf8_lossy(&out.stdout));
    keep_models("agy", stamp, &list);
    list
}

pub(super) async fn status(kind: &str, slot: &str) -> Answer {
    let mut cmd = command(kind, "")?;
    let mut login: Option<String> = None;
    // An account of the app's store is checked with its own token. The login
    // already on this computer is checked as the CLI finds it, with none.
    let stored = match stored_account(kind, slot)? {
        Some(id) => {
            let row = claude_account::agent_hub_accounts().into_iter().find(|row| row.id == id)
                .ok_or_else(|| AgentHubLoginError::Gone.message().to_owned())?;
            match claude_account::agent_hub_access_token(id).await {
                Ok(token) => {
                    cmd.env(CLAUDE_TOKEN, &token);
                    login = Some(token);
                }
                // Not an error of the Hub: the account simply needs a new login.
                Err(AgentHubLoginError::NeedsLogin) => return Ok(json!({"logged":false,"email":row.email,"plan":row.plan})),
                Err(error) => return Err(error.message().into()),
            }
            Some(row)
        }
        None => None,
    };
    if kind == "claude" {
        cmd.args(["auth", "status", "--json"]);
    } else {
        cmd.args(["usage", "--json"]);
    }
    cmd.current_dir(local()?)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let (child, _job) = hosted::spawn(&mut cmd).map_err(err)?;
    let models = async { if kind == "agy" { agy_models().await } else { vec![] } };
    let (result, models) = tokio::join!(timeout(Duration::from_secs(18), child.wait_with_output()), models);
    let result = result.map_err(|_| "CLI không phản hồi.")?.map_err(err)?;
    let data: Value = serde_json::from_slice(&result.stdout)
        .map_err(|_| "Không đọc được trạng thái. Kiểm tra đăng nhập CLI.")?;
    if kind == "claude" {
        let logged = data["loggedIn"] == true;
        let mut answer = match stored {
            // The store had a valid token, so a "not signed in" here means the
            // CLI did not take it. That is said as it is, not as a missing login.
            Some(_) if !logged => return Err("Claude Code trên máy không nhận đăng nhập của tài khoản này. Hãy cập nhật Claude Code, hoặc mở trang tài khoản Claude để đăng nhập lại, rồi chọn Làm mới.".into()),
            // The CLI reads email and plan from its own files, which belong to
            // the computer's login. A stored account is named by the store.
            Some(row) => json!({"logged":true,"email":row.email,"plan":row.plan}),
            None => json!({"logged":logged,"email":data["email"],"plan":data["subscriptionType"]}),
        };
        // A list that could not be read is left out, so one read earlier stays in use.
        let models = if logged { claude_models(slot, login.as_deref()).await } else { vec![] };
        if !models.is_empty() {
            answer["models"] = Value::Array(models);
        }
        return Ok(answer);
    }
    let mut answer = json!({"logged":result.status.success() && data["status"]=="SUCCESS","usage":field(&data,"response").lines().take(10).collect::<Vec<_>>().join("\n"),
        "limits":agy::limits(&data)});
    if !models.is_empty() { answer["models"] = Value::Array(models); }
    Ok(answer)
}
/// A tool name the user allowed for the whole session. It becomes a CLI argument.
fn tool_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 120 && !name.starts_with('-')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
}
/// The usage windows Claude Code reports while it works.
fn claude_quota(info: &Value) -> Option<Value> {
    let window = |name: &str, minutes: u32| {
        let row = &info["unifiedWindows"][name];
        row["utilization"].as_f64().map(|used| json!({"used":(used * 1000.0).round() / 10.0,"minutes":minutes,"reset":row["resetsAt"]}))
    };
    let rows = [window("five_hour", 300), window("seven_day", 10080)];
    rows.iter().any(Option::is_some).then(|| json!({"type":"quota","quota":rows}))
}
/// What the user is asked when Claude Code wants to use a tool.
fn permission_text(request: &Value) -> String {
    let (label, detail) = activity::tool_label(field(request, "tool_name"), &request["input"]);
    [label, detail].into_iter().filter(|part| !part.trim().is_empty()).collect::<Vec<_>>().join("\n")
}
fn permission_reply(id: &Value, request: &Value, allow: bool) -> Value {
    let response = if allow {
        json!({"behavior":"allow","updatedInput":request["input"]})
    } else {
        json!({"behavior":"deny","message":"Người dùng từ chối thao tác này. Hãy chọn cách khác hoặc hỏi lại họ."})
    };
    json!({"type":"control_response","response":{"subtype":"success","request_id":id,"response":response}})
}
/// Asks each question of Claude's `AskUserQuestion` and returns the tool input
/// with the answers filled in. `None` when the user skips one.
async fn questions(emit: &Stream, decisions: &mut Inbox, input: &Value) -> Result<Option<Value>, String> {
    let mut answers = serde_json::Map::new();
    for question in input["questions"].as_array().into_iter().flatten() {
        let options = question["options"].as_array().into_iter().flatten()
            .map(|o| (field(o, "label").to_owned(), field(o, "description").to_owned()))
            .filter(|(label, _)| !label.is_empty()).collect::<Vec<_>>();
        let text = [field(question, "header"), field(question, "question")].into_iter()
            .filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n");
        // Claude Code always lets the user write their own answer.
        match ask(emit, decisions, &text, &options, true, false).await? {
            Some(answer) => { answers.insert(field(question, "question").to_owned(), json!(answer)); }
            None => return Ok(None),
        }
    }
    if answers.is_empty() { return Ok(None); }
    let mut filled = input.clone();
    filled["answers"] = Value::Object(answers);
    Ok(Some(filled))
}
async fn write(input: &mut Option<ChildStdin>, value: &Value) -> Result<(), String> {
    let Some(pipe) = input.as_mut() else { return Ok(()) };
    pipe.write_all(format!("{value}\n").as_bytes()).await.map_err(err)?;
    pipe.flush().await.map_err(err)
}
/// Tools the user already allowed for this session.
fn allowed_tools(req: &Value) -> HashSet<String> {
    req["allowed"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|name| tool_name(name)).take(64).map(str::to_owned).collect()
}
/// A CLI process with one conversation, ready for a message. Dropping it closes the CLI and everything it started.
struct Talk {
    input: Option<ChildStdin>,
    out: Pipe,
    errors: Lines<BufReader<tokio::process::ChildStderr>>,
    child: tokio::process::Child,
    _job: hosted::ProcessLifetime,
    program: std::ffi::OsString,
    /// The sign-in this process was given. It is only ever compared.
    token: Option<String>,
    /// The tools it was started with as allowed, and a fingerprint of the MCP servers it started.
    allowed: HashSet<String>,
    servers: u64,
    marks: keep::Marks,
}
/// Claude Code conversations left open between two messages.
static OPEN: LazyLock<keep::Shelf<Talk>> = LazyLock::new(|| keep::Shelf::new(3, Duration::from_secs(5 * 60)));
/// What Claude Code was started with. Any difference starts another one: rights and accounts never carry over.
fn seal(req: &Value) -> Value {
    json!({"slot":field(req, "slot"),"folder":field(req, "folder"),"access":field(req, "access"),"auto":req["auto"] == true,
        "model":field(req, "model"),"effort":field(req, "effort"),"speed":field(req, "speed"),
        "context":field(req, "context").trim(),"thread":field(req, "thread")})
}
/// Whether a tool may go on after the answer. Claude Code would then speak up
/// with nobody listening, so it closes at the end of such a turn.
fn lingers(item: &Value) -> bool {
    item["input"]["run_in_background"] == true
        || matches!(field(item, "name"), "Agent" | "Task" | "Workflow" | "Monitor" | "CronCreate" | "ScheduleWakeup")
}
impl keep::Held for Talk {
    async fn rest(&mut self) {
        let mut listening = true;
        loop {
            tokio::select! {
                line = self.out.next_line() => {
                    let Ok(Some(line)) = line else { return };
                    let row = serde_json::from_str::<Value>(&line).unwrap_or_default();
                    // Work it began by itself is not left running unseen.
                    if matches!(field(&row, "type"), "assistant" | "user" | "stream_event" | "result" | "control_request") { return; }
                }
                line = self.errors.next_line(), if listening => if !matches!(line, Ok(Some(_))) { listening = false },
                _ = self.marks.settle() => {}
            }
        }
    }
}
impl Talk {
    /// Whether it can take a message as a newly started CLI would.
    fn ready(&mut self, token: &Option<String>, allowed: &HashSet<String>, folder: &str) -> bool {
        self.input.is_some() && self.token == *token && self.allowed.is_subset(allowed) && self.marks.same()
            && self.servers == connections::claude_servers(folder) && matches!(self.child.try_wait(), Ok(None))
    }
}
/// Closes what is left open for a session or an account, or everything when no key is named.
pub(super) fn close(key: &str, value: &str) {
    OPEN.close(|id, seal| match key { "" => true, "id" => id == value, _ => seal[key] == value });
}
/// Starts Claude Code and opens the conversation ahead of the message, while the user is still typing it.
pub(super) fn warm(req: &Value) {
    let id = field(req, "id");
    let seal = seal(req);
    if OPEN.touch(id, &seal) {
        return;
    }
    let req = req.clone();
    OPEN.put(id, seal, async move { greet(&req).await.ok() });
}
/// The same first words the menu of models uses: Claude Code gets everything ready and waits.
async fn greet(req: &Value) -> Result<Talk, String> {
    let mut talk = start(req, sign_in(req).await?)?;
    write(&mut talk.input, &json!({"type":"control_request","request_id":"open","request":{"subtype":"initialize"}})).await?;
    timeout(Duration::from_secs(20), async {
        while let Some(line) = talk.out.next_line().await.map_err(err)? {
            if serde_json::from_str::<Value>(&line).is_ok_and(|row| row["type"] == "control_response") { return Ok(()); }
        }
        Err("Claude Code đã đóng.".to_owned())
    })
    .await
    .map_err(|_| "Claude Code chưa trả lời.".to_owned())??;
    Ok(talk)
}
/// The session's account. Its token is made sure to be valid, then handed to
/// the one child process: it is never an argument, a log line or an error.
async fn sign_in(req: &Value) -> Result<Option<String>, String> {
    match stored_account(field(req, "kind"), field(req, "slot"))? {
        Some(id) => claude_account::agent_hub_access_token(id).await.map(Some).map_err(|error| error.message().to_owned()),
        None => Ok(None),
    }
}
/// A very long block would not fit on a Windows command line. It goes with the message instead.
fn inline(context: &str) -> bool {
    context.len() > 20_000
}
/// One message, as the CLI reads it on its pipe.
fn message(req: &Value) -> Result<Value, String> {
    if field(req, "kind") == "agy" {
        return Ok(json!({"event":"user","message":{"content":req["text"]}}));
    }
    let context = field(req, "context").trim();
    let text = if inline(context) { json!(format!("{context}\n\n{}", field(req, "text"))) } else { req["text"].clone() };
    // An explicit frame avoids the CLI's 3-second piped-text detection window.
    let mut images = attachments::pasted(req, true)?;
    let content = if images.is_empty() { text } else {
        images.push(json!({"type":"text","text":text}));
        Value::Array(images)
    };
    Ok(json!({"type":"user","message":{"role":"user","content":content}}))
}
/// Starts the CLI for this request. It has not been sent anything yet.
fn start(req: &Value, token: Option<String>) -> Result<Talk, String> {
    let kind = field(req, "kind");
    let level = access(req)?;
    let ephemeral = req["ephemeral"] == true;
    let thread = if ephemeral { "" } else { field(req, "thread") };
    let folder = field(req, "folder");
    let mut cmd = command(kind, "")?;
    if let Some(token) = &token {
        cmd.env(CLAUDE_TOKEN, token);
    }
    let context = field(req, "context").trim();
    let mut allowed = HashSet::new();
    let mut read = Vec::new();
    match kind {
        "claude" => {
            // The same Claude Code the user runs in a terminal: its own tools,
            // MCP servers, plugins, skills and project settings. Permission
            // questions come to the Workspace window instead of the terminal.
            cmd.args([
                "-p",
                "--input-format",
                "stream-json",
                "--verbose",
                "--output-format",
                "stream-json",
                "--include-partial-messages",
                "--permission-prompt-tool",
                "stdio",
            ]);
            if !field(req,"model").is_empty(){
                let model=field(req,"model");
                if model.len()>100||model.starts_with('-')||!model.bytes().all(|b|b.is_ascii_alphanumeric()||b"/._:-[]".contains(&b)){return Err("Tên mô hình không hợp lệ.".into())}
                cmd.args(["--model",model]);
            }
            let effort=field(req,"effort");
            if matches!(effort,"low"|"medium"|"high"|"xhigh"|"max"){cmd.args(["--effort",effort]);}
            if req["speed"]=="fast"{cmd.args(["--settings",r#"{"fastMode":true}"#]);}
            if req["speed"]=="default"{cmd.args(["--settings",r#"{"fastMode":false}"#]);}
            // Read keeps the CLI's default mode: it asks before a change or a command.
            match level {
                Access::Full => { cmd.args(["--permission-mode", "bypassPermissions"]); }
                _ if req["auto"] == true => { cmd.args(["--permission-mode", "auto"]); }
                Access::Agent => { cmd.args(["--permission-mode", "acceptEdits"]); }
                Access::Read => {}
            }
            // A conversation that came from another AI is kept there, to be read without asking.
            if let Some(kept) = handoff::dir().ok().filter(|dir| std::fs::create_dir_all(dir).is_ok()) {
                cmd.arg("--add-dir").arg(kept);
            }
            if level != Access::Full { allowed = allowed_tools(req); }
            if !allowed.is_empty() {
                let mut names = allowed.iter().cloned().collect::<Vec<_>>();
                names.sort();
                cmd.args(["--allowedTools", &names.join(",")]);
            }
            if ephemeral {
                cmd.arg("--no-session-persistence");
            } else if !thread.is_empty() {
                cmd.args(["--resume", thread]);
            }
            if !context.is_empty() && !inline(context) {
                cmd.args(["--append-system-prompt", context]);
            }
            // What it reads as it starts. A change to any of these needs a new one.
            let home = saved::profile()?;
            read.push(PathBuf::from(cmd.as_std().get_program()));
            read.extend(["settings.json", "CLAUDE.md"].map(|name| home.join(name)));
            if token.is_none() { read.push(home.join(".credentials.json")); }
            read.extend(["CLAUDE.md", "CLAUDE.local.md", ".mcp.json", ".claude/CLAUDE.md", ".claude/settings.json", ".claude/settings.local.json"]
                .map(|name| Path::new(folder).join(name)));
        }
        "agy" => {
            cmd.args(agy::arguments(level == Access::Read, thread, field(req, "model"), field(req, "effort"))?);
        }
        _ => return Err("Nền tảng không hợp lệ.".into()),
    }
    let program = cmd.as_std().get_program().to_owned();
    cmd.current_dir(Path::new(folder))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let servers = if kind == "claude" { connections::claude_servers(folder) } else { 0 };
    let marks = keep::Marks::new(read, PathBuf::new());
    let (mut child, job) = hosted::spawn(&mut cmd).map_err(err)?;
    let out = BufReader::new(child.stdout.take().ok_or("Thiếu stdout")?).lines();
    let errors = BufReader::new(child.stderr.take().ok_or("Thiếu stderr")?).lines();
    let input = Some(child.stdin.take().ok_or("Thiếu stdin")?);
    Ok(Talk { input, out, errors, child, _job: job, program, token, allowed, servers, marks })
}
pub(super) async fn run(req: &Value, emit: &Stream, mut decisions: Inbox, steers: &mut Steers) -> Answer {
    let kind = field(req, "kind");
    let ephemeral = req["ephemeral"] == true;
    let mut thread = if ephemeral { String::new() } else { field(req, "thread").to_string() };
    let folder = field(req, "folder");
    let stored = stored_account(kind, field(req, "slot"))?;
    let token = sign_in(req).await?;
    // Tools the user already allowed for this session, plus those allowed during this run.
    let mut allowed = allowed_tools(req);
    let body = message(req)?;
    let mut kept = None;
    if kind == "claude" && !ephemeral {
        if let Some(mut talk) = OPEN.take(field(req, "id"), &seal(req)).await {
            // A pipe that refuses the message has not taken it in, so a new CLI may get it.
            if talk.ready(&token, &allowed, folder) && write(&mut talk.input, &body).await.is_ok() { kept = Some(talk); }
        }
    }
    let talk = match kept {
        Some(talk) => talk,
        None => {
            let mut talk = start(req, token)?;
            write(&mut talk.input, &body).await?;
            talk
        }
    };
    let Talk { mut input, mut out, mut errors, mut child, _job, program, token, allowed: launched, servers, mut marks } = talk;
    let mut turn = (kind == "claude").then(|| TurnLog::start(&program, stored));
    // Claude Code asks for permission on this pipe, so it stays open until
    // the turn ends. Antigravity reads one message and needs the end of input.
    if kind != "claude" {
        if let Some(mut pipe) = input.take() { pipe.shutdown().await.map_err(err)?; }
    }
    // The CLI stays open for the next message unless something may still go on in it.
    let mut stays = kind == "claude" && !ephemeral && req["keep"] == true && roomy();
    let mut open = false;
    let mut error = String::new();
    let mut stderr_open = true;
    let mut answer: Option<String> = None;
    // Text of the current assistant message. It is a progress note when a
    // tool call follows and the answer when the turn ends.
    let mut spoken = String::new();
    let mut last_note = String::new();
    let mut streamed = false;
    // The helpers Claude opened, which may work on after it has answered.
    let mut crew = helpers::Crew::default();
    // Claude has answered and said nothing since, and when to stop waiting for more.
    let (mut rested, mut until) = (false, None::<tokio::time::Instant>);
    // Token counts before and after Claude Code compacted the conversation.
    let mut compacted: Option<(u64, u64)> = None;
    loop {
        tokio::select! {
        // Typed while Claude works. The CLI takes the message in at its next step, as in a terminal.
        Some(added)=steers.recv(),if kind=="claude"&&input.is_some()=>{
            // A picture that cannot be read any more: the message is not confirmed, so it waits for the next turn.
            let Ok(body)=message(&added) else{continue};
            write(&mut input,&body).await?;
            // It may run as a turn of its own after this one, so the end is only known when the CLI ends.
            stays=false;
            emit(json!({"type":"steered","text":added["text"]}))?;
        }
        // The last helper has ended and Claude had nothing to add.
        _=tokio::time::sleep_until(until.unwrap_or_else(tokio::time::Instant::now)),if until.is_some()=>{
            until=None;
            if let Some(mut pipe)=input.take(){let _=pipe.shutdown().await;}
        }
        l=errors.next_line(),if stderr_open=>match l{
        Ok(Some(s))=>{if error.len()<800{error.push_str(&s);error.push('\n')}},
        _=>stderr_open=false
        },
        l=out.next_line()=>{
        let Some(line)=l.map_err(err)? else{break};
        let Ok(v)=serde_json::from_str::<Value>(&line)else{continue};
        let id=if kind=="claude"{field(&v,"session_id")}else{field(&v,"conversation_id")};
        if !ephemeral&&!id.is_empty()&&id!=thread&&uuid::Uuid::parse_str(id).is_ok(){
            thread=id.to_string();emit(json!({"type":"thread","text":thread}))?;
        }
        let main=v["parent_tool_use_id"].is_null();
        if main&&(matches!(field(&v,"type"),"assistant"|"stream_event")||v["subtype"]=="init"){(rested,until)=(false,None)}
        match field(&v,"type"){
        "stream_event" if main=>{
            let event=&v["event"];
            match field(event,"type"){
            "message_start"=>{
                streamed=false;
                // A message added at the last moment runs as a turn of its own:
                // what looked like the answer was a step on the way.
                if let Some(earlier)=answer.take(){
                    if !earlier.trim().is_empty(){
                        emit(json!({"type":"clear","text":""}))?;
                        emit(json!({"type":"commentary","text":earlier.trim()}))?;
                        last_note=earlier;
                    }
                    spoken.clear();
                }
            }
            "content_block_start" if event["content_block"]["type"]=="thinking"=>emit(json!({"type":"status","text":"Đang suy nghĩ"}))?,
            "content_block_delta" if event["delta"]["type"]=="text_delta"=>{
                let text=field(&event["delta"],"text");
                streamed=true;spoken.push_str(text);
                emit(json!({"type":"delta","text":text}))?;
            }
            _=>{}
            }
        }
        "assistant"=>{
            if main { if let Some(usage)=claude_usage(&v["message"]["usage"]){emit(usage)?} }
            for item in v["message"]["content"].as_array().into_iter().flatten(){
                if main&&item["type"]=="text"&&!streamed{
                    spoken.push_str(field(item,"text"));
                    emit(json!({"type":"delta","text":item["text"]}))?;
                }
                // Claude's reasoning, when the model shares it. It is shown as it is in the CLI.
                if main&&item["type"]=="thinking"{
                    let thought=field(item,"thinking").trim();
                    if !thought.is_empty(){emit(json!({"type":"thinking","text":tail(thought,20_000)}))?}
                }
                if item["type"]=="tool_use"{
                    if lingers(item){stays=false}
                    if main&&!spoken.trim().is_empty(){
                        emit(json!({"type":"clear","text":""}))?;
                        emit(json!({"type":"commentary","text":spoken.trim()}))?;
                        last_note=std::mem::take(&mut spoken);
                    }
                    if matches!(field(item,"name"),"Agent"|"Task"){emit(crew.call(field(item,"id"),&item["input"]))?;continue}
                    let step=activity::tool_started(field(item,"id"),field(item,"name"),&item["input"],!main);
                    if !main{if let Some(now)=crew.step(field(&v,"parent_tool_use_id"),field(&step,"text")){emit(now)?}}
                    emit(step)?;
                }
            }
        }
        "user"=>for item in v["message"]["content"].as_array().into_iter().flatten(){
            if item["type"]!="tool_result"{continue}
            let ended=activity::tool_ended(item);
            if !crew.opened(field(item,"tool_use_id")){emit(ended)?}
            else if let Some(row)=crew.returned(field(item,"tool_use_id"),item["is_error"]==true,field(&ended,"detail")){emit(row)?}
        },
        "control_request"=>{
            let request=&v["request"];
            if request["subtype"]!="can_use_tool"{
                write(&mut input,&json!({"type":"control_response","response":{"subtype":"error","request_id":v["request_id"],"error":"Unsupported request"}})).await?;
                continue;
            }
            let name=field(request,"tool_name");
            if name=="AskUserQuestion"{
                // Claude asks the user to choose. The answers go back inside the tool's input.
                let reply=match questions(emit,&mut decisions,&request["input"]).await?{
                    Some(input)=>json!({"behavior":"allow","updatedInput":input}),
                    None=>json!({"behavior":"deny","message":"Người dùng chưa trả lời câu hỏi này. Hãy tiếp tục theo phán đoán tốt nhất và nêu rõ giả định."}),
                };
                write(&mut input,&json!({"type":"control_response","response":{"subtype":"success","request_id":v["request_id"],"response":reply}})).await?;
                continue;
            }
            let allow=allowed.contains(name)||{
                let ticket=uuid::Uuid::new_v4().to_string();
                emit(json!({"type":"approval","ticket":ticket,"text":permission_text(request),"tool":name}))?;
                let choice=verdict(&mut decisions,&ticket).await;
                if choice==Choice::Always&&tool_name(name){allowed.insert(name.to_owned());}
                emit(json!({"type":"decision","text":match choice{
                    Choice::Once=>"Đã cho phép một lần".to_owned(),
                    Choice::Always=>format!("Luôn cho phép {name} trong phiên này"),
                    _=>"Đã từ chối".to_owned(),
                }}))?;
                matches!(choice,Choice::Once|Choice::Always)
            };
            write(&mut input,&permission_reply(&v["request_id"],request,allow)).await?;
        }
        "rate_limit_event"=>if let Some(quota)=claude_quota(&v["rate_limit_info"]){emit(quota)?},
        "system"=>match field(&v,"subtype"){
            // What "/" offers in this CLI right now: its own commands, the project's and the installed skills.
            "init" if main=>{
                let names=v["slash_commands"].as_array().into_iter().flatten().filter_map(Value::as_str)
                    .filter(|name|!name.is_empty()&&name.len()<=60).take(200).map(|name|format!("/{}",name.trim_start_matches('/'))).collect::<Vec<_>>();
                if !names.is_empty(){emit(json!({"type":"commands","items":names}))?}
            }
            // Work that goes on in the background reports this way.
            name if name.starts_with("task_")=>{
                stays=false;
                if let Some(row)=crew.task(&v){emit(row)?}
                // Claude speaks again by itself when a helper reports. If it does not, the turn is over.
                if rested&&!crew.working()&&until.is_none(){until=Some(tokio::time::Instant::now()+Duration::from_secs(10))}
            }
            "status" if v["status"]=="compacting"=>emit(json!({"type":"status","text":"Đang nén hội thoại"}))?,
            "compact_boundary"=>{
                let meta=&v["compact_metadata"];
                if let (Some(before),Some(after))=(meta["pre_tokens"].as_u64(),meta["post_tokens"].as_u64()){
                    compacted=Some((before,after));
                    emit(json!({"type":"context","used":after}))?;
                }
            }
            _=>{}
        },
        "result"=>{
            // The turn is over. Closing the pipe lets the CLI exit.
            open=stays&&v["is_error"]!=true;
            // Helpers are still at work: Claude can be told something in the meantime, so the pipe stays open for it.
            rested=crew.working()&&v["is_error"]!=true;
            if rested{emit(json!({"type":"status","text":"Đang chờ phiên con làm xong"}))?}
            else if !open{if let Some(mut pipe)=input.take(){let _=pipe.shutdown().await;}}
            if v["is_error"]==true{
                let reason=[field(&v,"result"),field(&v,"subtype")].into_iter().find(|t|!t.is_empty()).unwrap_or("Claude Code báo lỗi.").to_owned();
                // The pipe is closed, so the CLI ends by itself: its exit code belongs in the log.
                if let Ok(Ok(status))=timeout(Duration::from_secs(5),child.wait()).await{
                    if let Some(log)=turn.as_mut(){log.exited(status)}
                }
                return Err(if kind=="claude"&&login_refused(&reason){login_expired(stored.is_some()).to_owned()}else{reason})
            }
            answer=Some(field(&v,"result").to_string());
            if open{break}
        }
        _=>{}
        }
        if v["event"]=="step_update" && v["step_update"]["step_type"]=="agent_response"{
        emit(json!({"type":"delta","text":v["step_update"]["text_delta"]}))?;
        }
        if v["event"]=="result"{
        let r=&v["result"];
        if r["status"]!="SUCCESS"{return Err(format!("Antigravity · {}",field(r,"error")))}
        answer=Some(field(r,"response").to_string());
        if !field(r,"conversation_id").is_empty(){thread=field(r,"conversation_id").into();}
        }
        }
        }
    }
    let mut success = open;
    if !open {
        drop(input.take());
        let status = timeout(Duration::from_secs(10), child.wait())
            .await
            .map_err(|_| "CLI chưa kết thúc.")?
            .map_err(err)?;
        if let Some(log) = turn.as_mut() { log.exited(status) }
        success = status.success();
    }
    let Some(mut text) = answer.filter(|_| success) else {
        if kind == "claude" && login_refused(&error) {
            return Err(login_expired(stored.is_some()).into());
        }
        return Err(format!(
            "{kind} chưa trả về kết quả. Kiểm tra đăng nhập CLI. {}",
            error.chars().take(380).collect::<String>()
        ));
    };
    // A turn can end on a tool call. The last thing the AI said is then the answer.
    if text.trim().is_empty() { text = if spoken.trim().is_empty() { last_note } else { spoken }; }
    if text.trim().is_empty() {
        text = match compacted {
            Some((before, after)) => format!("Đã nén hội thoại: {before} → {after} token. Các lượt sau dùng bản tóm tắt thay cho toàn bộ nội dung cũ."),
            None => "(AI kết thúc lượt mà không viết câu trả lời.)".into(),
        };
    }
    if open {
        if let Some(log) = turn.as_mut() { log.exit = Some("vẫn mở cho tin sau".to_owned()) }
        let mut seal = seal(req);
        seal["thread"] = json!(thread);
        marks.park(saved::file(folder, &thread).ok());
        let talk = Talk { input, out, errors, child, _job, program, token, allowed: launched, servers, marks };
        OPEN.put(field(req, "id"), seal, async { Some(talk) });
    }
    Ok(json!({"thread":thread,"text":text}))
}

fn claude_usage(usage:&Value)->Option<Value>{
    let fresh=usage["input_tokens"].as_u64()?;
    let cached=usage["cache_read_input_tokens"].as_u64().unwrap_or(0);
    let created=usage["cache_creation_input_tokens"].as_u64().unwrap_or(0);
    let output=usage["output_tokens"].as_u64()?;
    let input=fresh.checked_add(cached)?.checked_add(created)?;
    Some(json!({"type":"context","used":input.checked_add(output)?,"input":input,"cached":cached,"output":output}))
}

#[cfg(test)]
mod usage_tests{
    use super::*;
    #[test]
    fn reports_claude_cache_as_part_of_input_once(){
        let x=claude_usage(&json!({"input_tokens":20,"output_tokens":3,"cache_creation_input_tokens":12,"cache_read_input_tokens":90})).unwrap();
        assert_eq!(x["input"],122);assert_eq!(x["cached"],90);assert_eq!(x["used"],125);
        assert!(claude_usage(&json!({})).is_none());
    }
    #[tokio::test]
    async fn a_question_from_claude_returns_inside_the_tool_input(){
        let input=json!({"questions":[{"question":"Which fruit do you prefer?","header":"Fruit","multiSelect":false,
            "options":[{"label":"Apple","description":"Choose Apple"},{"label":"Banana","description":"Choose Banana"}]}]});
        for (reply,expected) in [(Choice::Answer("Banana".into()),Some(json!({"Which fruit do you prefer?":"Banana"}))),(Choice::Deny,None)]{
            let (tx,mut rx)=mpsc::unbounded_channel();
            let seen=std::sync::Arc::new(Mutex::new(Vec::new()));
            let log=seen.clone();
            let emit=move|v:Value|->Result<(),String>{
                if v["type"]=="approval"{tx.send((field(&v,"ticket").to_owned(),reply.clone())).unwrap();}
                log.lock().unwrap().push(v);Ok(())
            };
            let filled=questions(&emit,&mut rx,&input).await.unwrap();
            assert_eq!(filled.as_ref().map(|v|v["answers"].clone()),expected);
            if let Some(filled)=filled{assert_eq!(filled["questions"],input["questions"]);}
            let seen=seen.lock().unwrap();
            assert_eq!(field(&seen[0],"text"),"Fruit\nWhich fruit do you prefer?");
            assert_eq!((seen[0]["options"][1]["label"].clone(),seen[0]["free"].clone()),(json!("Banana"),json!(true)));
        }
    }
    #[test]
    fn claude_models_keep_only_what_the_menu_needs_and_nothing_about_the_account(){
        let answer=json!({"type":"control_response","response":{"response":{"account":{"email":"ai-do@example.invalid"},"models":[
            {"value":"default","resolvedModel":"claude-opus-5-6","displayName":"Default (recommended)","supportedEffortLevels":["low","max"]},
            {"value":"fable","resolvedModel":"claude-fable-5-2","displayName":"Fable","supportedEffortLevels":["low"],"supportsFastMode":true},
            {"value":"","displayName":"No id"},
            {"displayName":"Missing id"},
            {"value":"haiku"}]}}});
        let list=claude_model_list(&answer);
        assert_eq!(list.len(),3);
        assert_eq!(list[0],json!({"id":"default","label":"Default (recommended)","resolved":"claude-opus-5-6","base":true,"efforts":["low","max"],"tiers":[]}));
        assert_eq!(list[1]["tiers"],json!(["fast"]));
        assert_eq!(list[1]["base"],false);
        assert_eq!(list[2],json!({"id":"haiku","label":"haiku","resolved":"","base":false,"efforts":[],"tiers":[]}));
        assert!(!Value::Array(list).to_string().contains("example.invalid"));
        assert!(claude_model_list(&json!({"type":"control_response","response":{}})).is_empty());
        assert!(claude_model_list(&json!({"response":{"response":{"models":"none"}}})).is_empty());
    }
    #[test]
    fn usage_windows_become_the_account_quota(){
        let info=json!({"unifiedWindows":{"five_hour":{"utilization":0.63,"resetsAt":1798055400},"seven_day":{"utilization":0.525,"resetsAt":1798261200}}});
        let x=claude_quota(&info).unwrap();
        assert_eq!(x["quota"][0],json!({"used":63.0,"minutes":300,"reset":1798055400}));
        assert_eq!(x["quota"][1]["used"],52.5);
        assert!(claude_quota(&json!({"status":"allowed"})).is_none());
    }
    #[test]
    fn a_permission_question_shows_the_real_action_and_answers_in_protocol_terms(){
        let request=json!({"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"npm install","description":"Cài thư viện"}});
        assert_eq!(permission_text(&request),"$ npm install\nCài thư viện");
        let yes=permission_reply(&json!("r1"),&request,true);
        assert_eq!(yes["response"]["request_id"],"r1");
        assert_eq!(yes["response"]["response"],json!({"behavior":"allow","updatedInput":{"command":"npm install","description":"Cài thư viện"}}));
        assert_eq!(permission_reply(&json!("r1"),&request,false)["response"]["response"]["behavior"],"deny");
    }
    #[test]
    fn claude_code_stays_open_only_for_the_same_session_settings_and_never_with_work_left_behind(){
        let base=json!({"slot":"","folder":"D:\\a","access":"agent","auto":false,"model":"m","effort":"low","speed":"","context":"c","thread":"t","text":"x"});
        for (key,value) in [("slot",json!("claude_1")),("folder",json!("D:\\b")),("access",json!("full")),("auto",json!(true)),("model",json!("n")),
            ("effort",json!("high")),("speed",json!("fast")),("context",json!("d")),("thread",json!("u"))]{
            let mut other=base.clone();other[key]=value;
            assert_ne!(seal(&base),seal(&other),"{key}");
        }
        let mut other=base.clone();other["text"]=json!("y");
        assert_eq!(seal(&base),seal(&other));
        for item in [json!({"name":"Bash","input":{"command":"npm run dev","run_in_background":true}}),json!({"name":"Agent","input":{}}),json!({"name":"Monitor","input":{}})]{
            assert!(lingers(&item),"{item}");
        }
        assert!(!lingers(&json!({"name":"Bash","input":{"command":"git status"}})));
    }
    #[test]
    fn a_message_carries_the_context_only_when_it_is_too_long_for_the_command_line(){
        let req=json!({"kind":"claude","context":"ngắn","text":"Sửa lỗi"});
        assert_eq!(message(&req).unwrap()["message"]["content"],"Sửa lỗi");
        let long="x".repeat(20_001);
        let req=json!({"kind":"claude","context":long,"text":"Sửa lỗi"});
        assert_eq!(message(&req).unwrap()["message"]["content"],format!("{long}\n\nSửa lỗi"));
        assert_eq!(message(&json!({"kind":"agy","text":"Chào"})).unwrap(),json!({"event":"user","message":{"content":"Chào"}}));
        // Added to a running turn: the words alone, or with the pictures that go along.
        assert_eq!(message(&json!({"text":"Thêm"})).unwrap()["message"]["content"],"Thêm");
        let added=message(&json!({"text":"Xem","pasted":["data:image/png;base64,iVBORw0KGgo="]})).unwrap();
        assert_eq!((added["message"]["content"][0]["type"].clone(),added["message"]["content"][1]["text"].clone()),(json!("image"),json!("Xem")));
    }
    #[test]
    fn a_stored_account_is_a_plain_id_and_the_computers_own_login_is_none(){
        assert_eq!(stored_account("claude",""),Ok(None));
        assert_eq!(stored_account("claude","claude_0123abcd"),Ok(Some("claude_0123abcd")));
        // Only Claude Code signs in with an account of the app's store.
        assert_eq!(stored_account("agy","claude_0123abcd"),Ok(None));
        let long="x".repeat(81);
        for bad in ["../secrets","a/b","a\\b","a b","claude.json",long.as_str()]{
            assert!(stored_account("claude",bad).is_err(),"{bad}");
        }
    }
    #[test]
    fn a_refused_login_is_told_apart_and_answered_with_what_to_do(){
        for text in [
            "API Error: 401 {\"type\":\"error\",\"error\":{\"type\":\"authentication_error\",\"message\":\"OAuth token has expired.\"}}",
            "Invalid API key · Please run /login","OAuth token revoked · Please run /login","Not logged in · Please run /login","Invalid bearer token",
        ]{
            assert!(login_refused(text),"{text}");
        }
        for text in ["Claude AI usage limit reached|1798055400","API Error: 500 Internal server error","error_during_execution","Đã dừng.",""]{
            assert!(!login_refused(text),"{text}");
        }
        for stored in [true,false]{
            let words=login_expired(stored);
            assert!(words.contains("mở trang tài khoản Claude để đăng nhập lại"));
            // One sentence, and nothing the interface would read as a quota problem.
            assert_eq!(words.matches('.').count(),1);
            assert!(!words.contains("hạn mức"));
        }
    }
    #[test]
    fn only_plain_tool_names_reach_the_command_line(){
        assert!(tool_name("Bash")&&tool_name("mcp__github__search_code")&&tool_name("Web.Fetch-2"));
        assert!(!tool_name("")&&!tool_name("--dangerously-skip-permissions")&&!tool_name("Bash(rm:*)")&&!tool_name("a b"));
    }
}
