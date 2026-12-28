//! Agent Hub: the local webview starts the provider's own CLI for the user.
//! The CLI decides what the AI can do (its sandbox, approvals, MCP servers,
//! plugins and skills), exactly as when the user runs it in a terminal.
//! The webview still never passes a shell command, an executable, an
//! environment variable or a raw RPC: it only sends the prompt and the choices
//! the user made in the interface.
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{LazyLock, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{ChildStdin, ChildStdout, Command},
    sync::mpsc,
    time::timeout,
};

mod activity;
mod agy;
mod around;
mod business;
pub(super) mod attachments;
mod codex;
mod keep;
mod handoff;
mod helpers;
mod carry;
mod awake;
#[path = "../../modules/codex_proxy_engine_process.rs"]
mod hosted;
mod other;
mod projects;
mod saved;
mod discovery;
mod files;
mod connections;

type Answer = Result<Value, String>;
/// The user's answer to one request from the AI.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Choice {
    Deny,
    Once,
    Always,
    /// What the user picked or typed when the AI asked a question.
    Answer(String),
}
type Signal = mpsc::UnboundedSender<(String, Choice)>;
type Inbox = mpsc::UnboundedReceiver<(String, Choice)>;
/// Messages added to a turn that is running: the words, with the pictures that go along.
type Steers = mpsc::UnboundedReceiver<Value>;
type Pipe = Lines<BufReader<ChildStdout>>;
type Stream = dyn Fn(Value) -> Result<(), String> + Send + Sync;
fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
/// How far one run may go without asking. The provider's own sandbox and
/// approval flow enforce it, so it behaves the same as in the CLI.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Access {
    /// Read and analyse. A change or a command is asked first. The user never
    /// picks this for a session: the AI does, for a piece of work it hands out.
    Read,
    /// Work inside the project. Anything beyond it is asked first.
    Agent,
    /// No sandbox and no questions. Only when the user turned it on.
    Full,
}
fn access(req: &Value) -> Result<Access, String> {
    match field(req, "access") {
        "read" => Ok(Access::Read),
        "agent" => Ok(Access::Agent),
        "full" => Ok(Access::Full),
        _ => Err("Lượt chạy thiếu mức quyền.".into()),
    }
}
/// Whether the computer has room to leave a CLI open: with several MCP servers it takes a few hundred MB.
fn roomy() -> bool {
    projects::resources().1["available"].as_u64().unwrap_or(0) > 3 * 1024 * 1024 * 1024
}
/// Closes what is left open for a session, an account or a conversation.
fn cool(key: &str, value: &str) {
    codex::close(key, value);
    other::close(key, value);
}
/// Waits for the user's answer to one request. There is no time limit: the
/// request stays open until the user answers or stops the run.
async fn verdict(decisions: &mut Inbox, ticket: &str) -> Choice {
    while let Some((key, choice)) = decisions.recv().await {
        if key == ticket {
            return choice;
        }
    }
    Choice::Deny
}
/// Shows a question the AI asks, with the choices it offers, and waits for the
/// user's words. `None` when they skip it.
async fn ask(emit: &Stream, decisions: &mut Inbox, text: &str, options: &[(String, String)], free: bool, secret: bool) -> Result<Option<String>, String> {
    let ticket = uuid::Uuid::new_v4().to_string();
    let offered = options.iter().map(|(label, detail)| json!({"label":label,"detail":detail})).collect::<Vec<_>>();
    emit(json!({"type":"approval","ticket":ticket,"text":text,"options":offered,"free":free || options.is_empty(),"secret":secret}))?;
    let answer = match verdict(decisions, &ticket).await {
        Choice::Answer(text) if !text.trim().is_empty() => Some(text.trim().to_owned()),
        _ => None,
    };
    emit(json!({"type":"decision","text":match &answer {
        Some(_) if secret => "Đã trả lời".to_owned(),
        Some(text) => format!("Đã trả lời: {}", brief(text, 200)),
        None => "Đã bỏ qua câu hỏi".to_owned(),
    }}))?;
    Ok(answer)
}
/// One line for the progress list. Keeps the real command, path or query.
fn brief(text: &str, max: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= max {
        return line;
    }
    line.chars().take(max).collect::<String>() + "…"
}
/// The end of a long output, where the result usually is.
fn tail(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text.to_owned();
    }
    "…".to_owned() + &text.chars().skip(count - max).collect::<String>()
}
fn homes() -> Result<PathBuf, String> {
    dirs::home_dir()
        .map(|p| p.join(".codex-soat"))
        .ok_or("Không tìm thấy thư mục cá nhân.".into())
}
fn local() -> Result<PathBuf, String> {
    dirs::data_local_dir().ok_or("Không tìm thấy LocalAppData.".into())
}
fn valid_slot(s: &str) -> bool {
    s.strip_prefix("tk").is_some_and(|v| {
        v.as_bytes().first().is_some_and(u8::is_ascii_digit)
            && v.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            && v.len() < 80
    })
}
fn slot_path(s: &str) -> Result<PathBuf, String> {
    let base = homes()?;
    let p = base.join(s);
    if !valid_slot(s)
        || !p.is_dir()
        || p.is_symlink()
        || p.canonicalize().map_err(err)?.parent()
            != Some(base.canonicalize().map_err(err)?.as_path())
    {
        return Err("Hồ sơ CLI không hợp lệ.".into());
    }
    Ok(p)
}
/// A wrapper script. Its arguments pass through cmd.exe, which refuses the
/// multi-line text a turn carries, so the Hub only starts a real program.
fn script(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("cmd") || ext.eq_ignore_ascii_case("bat"))
}
fn binary(kind: &str) -> Result<PathBuf, String> {
    let mut options = Vec::new();
    match kind {
        "codex" => {
            let npm = dirs::data_dir()
                .ok_or("Không tìm thấy AppData.")?
                .join("npm/node_modules/@openai/codex");
            let location = "vendor/x86_64-pc-windows-msvc/bin/codex.exe";
            options.push(
                npm.join("node_modules/@openai/codex-win32-x64")
                    .join(location),
            );
            options.push(npm.join(location));
        }
        "claude" => {
            // The same lookup as the account pages, so the whole app runs one program.
            let path = super::cli_launch_path::resolve_claude_cli()
                .map_err(|_| "Chưa tìm thấy claude.exe trên máy.".to_string())?;
            if script(&path) {
                return Err("Chỉ tìm thấy Claude Code dạng tệp lệnh (.cmd hoặc .bat), Agent Hub không chạy được dạng này. Hãy cài Claude Code bản chính thức hoặc chỉ đường dẫn tới claude.exe trong Cài đặt.".into());
            }
            return Ok(path);
        }
        "agy" => options.push(local()?.join("agy/bin/agy.exe")),
        _ => return Err("Nền tảng không hợp lệ.".into()),
    }
    if let Some(path) = std::env::var_os("PATH") {
        options.extend(
            std::env::split_paths(&path)
                .filter(|d| d.is_absolute())
                .map(|d| d.join(format!("{kind}.exe"))),
        );
    }
    options
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| format!("Chưa tìm thấy {kind}.exe trên máy."))
}
/// How Claude Code is handed the login of an account kept in the app's store.
/// The value only ever lives in the child process's environment.
const CLAUDE_TOKEN: &str = "CLAUDE_CODE_OAUTH_TOKEN";
fn command(kind: &str, slot: &str) -> Result<Command, String> {
    let mut cmd = Command::new(binary(kind)?);
    for (k, _) in std::env::vars_os() {
        let name = k.to_string_lossy().to_uppercase();
        if name.starts_with("CODEX_")
            || name.starts_with("OPENAI_")
            || name == "CLAUDECODE"
            || name == "ANTHROPIC_API_KEY"
            || name == "ANTHROPIC_AUTH_TOKEN"
            // Only the account chosen for a run may sign Claude Code in. A token
            // the app itself happened to start with must not leak into every run.
            || name == CLAUDE_TOKEN
        {
            cmd.env_remove(k);
        }
    }
    if kind == "codex" && slot!="desktop" {
        cmd.env("CODEX_HOME", slot_path(slot)?);
    }
    Ok(cmd)
}
fn inventory() -> Answer {
    let mut names = vec![];
    if let Ok(entries) = std::fs::read_dir(homes()?) {
        for item in entries.flatten() {
            let s = item.file_name().to_string_lossy().into_owned();
            if slot_path(&s).is_ok() {
                names.push(s);
            }
        }
    }
    names.sort();
    // Claude Code signs in with the accounts of the app's own account page:
    // their id, email and plan are listed here, never a token.
    let claude_accounts = crate::modules::claude_account::agent_hub_accounts();
    Ok(
        json!({"slots":names,"codex":binary("codex").is_ok(),"claude":binary("claude").is_ok(),"agy":binary("agy").is_ok(),"parallel":projects::capacity(),"claudeAccounts":claude_accounts}),
    )
}
fn login(kind: &str, slot: &str) -> Answer {
    binary(kind)?;
    let mut selected = slot.to_string();
    if kind == "codex" && slot.is_empty() {
        let root = homes()?;
        std::fs::create_dir_all(&root).map_err(err)?;
        let id = (1..=1000)
            .map(|i| format!("tk{i}"))
            .find(|s| !root.join(s).exists())
            .ok_or("Không còn chỗ cho hồ sơ mới.")?;
        let p = root.join(&id);
        std::fs::create_dir(&p).map_err(err)?;
        std::fs::write(
            p.join("config.toml"),
            "cli_auth_credentials_store = \"file\"\n[windows]\nsandbox = \"mxc\"\n",
        )
        .map_err(err)?;
        selected = id;
    }
    if live()
        .values()
        .any(|job| job.identity == format!("{kind}/{selected}"))
    {
        return Err("Chờ phiên đang chạy xong trước khi đăng nhập lại.".into());
    }
    if kind == "codex" { codex::close("slot", &selected); }
    let mut cmd = command(kind, &selected)?.into_std();
    cmd.arg("login").current_dir(local()?);
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x10);
    }
    let mut child = cmd.spawn().map_err(err)?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(json!({"slot":selected}))
}

struct Running {
    identity: String,
    tx: Signal,
    steer: mpsc::UnboundedSender<Value>,
}
/// A ceiling for runaway loops only. The interface opens far fewer sessions.
const MAX_RUNNING: usize = 32;
/// A sanity bound for one message, not a prompt rule.
const MAX_TEXT: usize = 1_000_000;
static LIVE: LazyLock<Mutex<HashMap<String, Running>>> = LazyLock::new(Default::default);
fn live() -> std::sync::MutexGuard<'static, HashMap<String, Running>> {
    LIVE.lock().unwrap_or_else(|e| e.into_inner())
}
/// Whether an answer is still being written. Its steps go to the page that asked for it.
pub fn has_running_turns() -> bool {
    !live().is_empty()
}
struct Lease(String);
impl Drop for Lease {
    fn drop(&mut self) {
        live().remove(&self.0);
    }
}
fn claim(id: &str, identity: String) -> Result<(Lease, Inbox, Steers), String> {
    if uuid::Uuid::parse_str(id).is_err() {
        return Err("Mã phiên không hợp lệ.".into());
    }
    let mut jobs = live();
    if jobs.contains_key(id) {
        return Err("Phiên này đang chạy.".into());
    }
    if jobs.len() >= MAX_RUNNING {
        return Err(format!("Đã có {MAX_RUNNING} phiên đang chạy. Hãy chờ bớt phiên hoàn tất."));
    }
    let (tx, rx) = mpsc::unbounded_channel();
    let (steer, steers) = mpsc::unbounded_channel();
    jobs.insert(id.into(), Running { tx, identity, steer });
    Ok((Lease(id.into()), rx, steers))
}
pub(super) async fn dispatch(req: Value, emit: &Stream) -> Answer {
    let kind = field(&req, "kind");
    let slot = field(&req, "slot");
    let id = field(&req, "id");
    let action = field(&req, "action");
    match action {
        "connections" => return connections::handle(&req).await,
        "list" => return inventory(),
        "chatFolder" => return discovery::chat_folder(),
        "checkFolder" => return Ok(discovery::check_folder(field(&req, "folder"))),
        "findRepos" => return discovery::find_repos(field(&req, "query")).await,
        "resources" => return Ok(projects::resources().1),
        "files" => return projects::files(&req).await,
        "checkpoint" => return projects::checkpoint(&req).await,
        "around" => return around::look(&req).await,
        "carry" if kind == "codex" => return carry::run(&req).await,
        "handoff" => return handoff::save(&handoff::dir()?, id, field(&req, "text")),
        "readFile" => return files::text(&req).await,
        "readImage" => return files::image(&req).await,
        "openEditor" => return files::edit(&req).await,
        "capacity" => return Ok(json!(projects::capacity())),
        "project" | "worktree" | "worktrees" | "selectWorktree" => return projects::inspect(&req).await,
        // Claude Code has one place to sign in: the app's own account page.
        "login" if kind == "claude" => return Err("Hãy đăng nhập Claude ở trang tài khoản Claude của app.".into()),
        "login" if slot!="desktop" => return login(kind, slot),
        "stop" | "decision" => {
            let key = if action == "stop" {
                "stop"
            } else {
                field(&req, "ticket")
            };
            let choice = if action == "stop" || req["approve"] != true {
                Choice::Deny
            } else if let Some(answer) = req["answer"].as_str() {
                Choice::Answer(answer.chars().take(8000).collect())
            } else if req["always"] == true {
                Choice::Always
            } else {
                Choice::Once
            };
            let jobs = live();
            let job = jobs.get(id).ok_or("Phiên đã kết thúc.")?;
            job.tx.send((key.to_owned(), choice)).map_err(err)?;
            return Ok(Value::Null);
        }
        "steer" => {
            // Typed while the AI is working. The running turn takes it in, as in the CLI.
            let text = field(&req, "text");
            if text.trim().is_empty() || text.len() > MAX_TEXT {
                return Err("Tin nhắn không hợp lệ.".into());
            }
            let mut added = json!({"text":text});
            for key in ["images", "pasted"] {
                if let Some(files) = req[key].as_array().filter(|files| !files.is_empty()) { added[key] = json!(files); }
            }
            // A picture that cannot be used is said now, while the message can still wait for the next turn.
            codex::items(&added)?;
            let jobs = live();
            let job = jobs.get(id).ok_or("Phiên đã kết thúc.")?;
            job.steer.send(added).map_err(err)?;
            return Ok(Value::Null);
        }
        "profile" if kind == "codex" => {
            return timeout(Duration::from_secs(35), codex::run(&req))
                .await
                .map_err(|_| "Quá thời gian đọc hồ sơ. Hãy thử lại.")?
        }
        "profile" if kind == "claude" || kind == "agy" => return other::status(kind, slot).await,
        // The conversation of this session was closed or started over.
        "cool" => {
            cool("id", id);
            // What was written down for another AI leaves with it.
            let _ = handoff::dir().and_then(|dir| handoff::save(&dir, id, ""));
            return Ok(Value::Null);
        }
        "run" | "history" | "threads" | "rewind" | "warm" if kind == "codex" => {}
        // Antigravity ends with every message, so there is nothing to open ahead.
        "warm" if kind == "agy" => return Ok(Value::Null),
        "warm" if kind == "claude" => {}
        // Claude Code keeps its conversations as files; they are read without starting it.
        "history" | "threads" if kind == "claude" => return saved::claude(&req).await,
        "run" if matches!(kind, "claude" | "agy") => {}
        _ => return Err("Thao tác không hợp lệ.".into()),
    }
    let dir = Path::new(field(&req, "folder"));
    if !dir.is_absolute() || !dir.is_dir() {
        return Err("Thư mục làm việc không còn tồn tại. Hãy chọn lại thư mục.".into());
    }
    if matches!(action, "history" | "threads" | "rewind") {
        if action != "threads" && uuid::Uuid::parse_str(field(&req, "thread")).is_err() {
            return Err("Không tìm thấy hội thoại đã lưu.".into());
        }
        if action == "rewind" && !field(&req, "turn").is_empty() && uuid::Uuid::parse_str(field(&req, "turn")).is_err() {
            return Err("Không tìm thấy lượt cần bỏ.".into());
        }
        // It changes the history of the conversation, which an open CLI would not see.
        if action == "rewind" { codex::close("thread", field(&req, "thread")); }
        return timeout(Duration::from_secs(35), codex::run(&req))
            .await
            .map_err(|_| "Codex chưa trả lời. Hãy thử lại.")?;
    }
    let text = field(&req, "text");
    if action != "warm" && text.trim().is_empty() {
        return Err("Hãy nhập yêu cầu.".into());
    }
    if text.len() + field(&req, "context").len() > MAX_TEXT {
        return Err("Tin nhắn dài hơn 1 MB. Hãy gửi tệp thay vì dán toàn bộ nội dung.".into());
    }
    // The value becomes a CLI argument, so it must be a plain identifier.
    let thread = field(&req, "thread");
    if !thread.is_empty() && uuid::Uuid::parse_str(thread).is_err() {
        return Err("Mã hội thoại không hợp lệ.".into());
    }
    access(&req)?;
    if action == "warm" {
        if uuid::Uuid::parse_str(id).is_ok() && !live().contains_key(id) && roomy() {
            if kind == "codex" { codex::warm(&req) } else { other::warm(&req) }
        }
        return Ok(Value::Null);
    }
    let (_lease, mut rx, mut steers) = claim(id, format!("{kind}/{slot}"))?;
    let _awake = (req["awake"] == true).then(awake::hold);
    let (approval, decisions) = mpsc::unbounded_channel();
    let execute = async {
        if kind == "codex" {
            codex::turn(&req, emit, decisions, &mut steers).await
        } else {
            other::run(&req, emit, decisions, &mut steers).await
        }
    };
    tokio::pin!(execute);
    loop {
        tokio::select! {
        result=&mut execute=>return result,
        message=rx.recv()=>match message{
        Some((key,choice)) if key!="stop"=>{let _=approval.send((key,choice));},
        _=>return Err("Đã dừng. Những thay đổi trước đó vẫn được giữ.".into())
        }
        }
    }
}

#[cfg(test)]
mod hub_tests {
    use super::*;
    #[test]
    fn a_run_must_name_its_access_level() {
        assert_eq!(access(&json!({"access":"read"})), Ok(Access::Read));
        assert_eq!(access(&json!({"access":"agent"})), Ok(Access::Agent));
        assert_eq!(access(&json!({"access":"full"})), Ok(Access::Full));
        assert!(access(&json!({})).is_err());
        assert!(access(&json!({"access":"root"})).is_err());
    }
    #[test]
    fn progress_text_keeps_the_real_content_within_a_size() {
        assert_eq!(brief("git  status\n --short", 40), "git status --short");
        assert_eq!(brief("abcdef", 3), "abc…");
        assert_eq!(tail("abcdef", 3), "…def");
        assert_eq!(tail("abc", 3), "abc");
    }
    #[tokio::test]
    async fn an_approval_waits_for_its_own_ticket() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        tx.send(("other".to_owned(), Choice::Always)).unwrap();
        tx.send(("mine".to_owned(), Choice::Once)).unwrap();
        assert_eq!(verdict(&mut rx, "mine").await, Choice::Once);
        // A question is answered with the user's own words, or skipped.
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = seen.clone();
        let answers = tx.clone();
        let emit = move |v: Value| -> Result<(), String> {
            if v["type"] == "approval" {
                let reply = if field(&v, "text") == "Màu nào?" { Choice::Answer("  Xanh ".into()) } else { Choice::Deny };
                answers.send((field(&v, "ticket").to_owned(), reply)).unwrap();
            }
            log.lock().unwrap().push(v);
            Ok(())
        };
        let options = [("Xanh".to_owned(), "Mát".to_owned())];
        assert_eq!(ask(&emit, &mut rx, "Màu nào?", &options, false, false).await.unwrap().as_deref(), Some("Xanh"));
        assert_eq!(ask(&emit, &mut rx, "Mật khẩu?", &[], false, true).await.unwrap(), None);
        let seen = seen.lock().unwrap();
        assert_eq!(seen[0]["options"], json!([{"label":"Xanh","detail":"Mát"}]));
        assert_eq!((seen[0]["free"].clone(), seen[2]["free"].clone(), seen[2]["secret"].clone()), (json!(false), json!(true), json!(true)));
        assert_eq!((field(&seen[1], "text"), field(&seen[3], "text")), ("Đã trả lời: Xanh", "Đã bỏ qua câu hỏi"));
        // A run that ends closes every sender, and whatever still waits is refused.
        drop(emit);
        drop(tx);
        assert_eq!(verdict(&mut rx, "mine").await, Choice::Deny);
    }
}
