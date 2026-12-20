//! Agent Hub: the main local webview can start a bounded provider operation.
//! Never accept a shell command, executable, arbitrary environment or RPC from JS.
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

fn director_schema()->Value{
    json!({
            "type":"object","additionalProperties":false,
            "required":["action","title","answer","tasks","renames"],
            "properties":{
                "action":{"type":"string","enum":["reply","rename","research","implement"]},
                "title":{"type":"string"},"answer":{"type":"string"},
                "tasks":{"type":"array","items":{"type":"object","additionalProperties":false,
                    "required":["title","task"],"properties":{"title":{"type":"string"},"task":{"type":"string"}}}},
                "renames":{"type":"array","items":{"type":"object","additionalProperties":false,
                    "required":["index","title"],"properties":{"index":{"type":"integer"},"title":{"type":"string"}}}}
            }
        })
}
mod activity;
mod business;
pub(super) mod attachments;
mod codex;
#[path = "../../modules/codex_proxy_engine_process.rs"]
mod hosted;
mod other;
mod projects;
mod discovery;
mod connections;

type Answer = Result<Value, String>;
type Signal = mpsc::UnboundedSender<(String, bool)>;
type Inbox = mpsc::UnboundedReceiver<(String, bool)>;
type Pipe = Lines<BufReader<ChildStdout>>;
type Stream = dyn Fn(Value) -> Result<(), String> + Send + Sync;
fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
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
            if let Some(h) = dirs::home_dir() {
                options.push(h.join(".local/bin/claude.exe"));
            }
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
fn command(kind: &str, slot: &str) -> Result<Command, String> {
    let mut cmd = Command::new(binary(kind)?);
    for (k, _) in std::env::vars_os() {
        let name = k.to_string_lossy().to_uppercase();
        if name.starts_with("CODEX_")
            || name.starts_with("OPENAI_")
            || name == "CLAUDECODE"
            || name == "ANTHROPIC_API_KEY"
            || name == "ANTHROPIC_AUTH_TOKEN"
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
    Ok(
        json!({"slots":names,"codex":binary("codex").is_ok(),"claude":binary("claude").is_ok(),"agy":binary("agy").is_ok(),"parallel":projects::capacity()}),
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
    let mut cmd = command(kind, &selected)?.into_std();
    if kind == "claude" {
        cmd.arg("auth");
    }
    cmd.arg("login").current_dir(local()?);
    #[cfg(windows)]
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
    root: Option<PathBuf>,
    identity: String,
    tx: Signal,
}
static LIVE: LazyLock<Mutex<HashMap<String, Running>>> = LazyLock::new(Default::default);
fn live() -> std::sync::MutexGuard<'static, HashMap<String, Running>> {
    LIVE.lock().unwrap_or_else(|e| e.into_inner())
}
struct Lease(String);
impl Drop for Lease {
    fn drop(&mut self) {
        live().remove(&self.0);
    }
}
fn claim(id: &str, dir: &Path, writer: bool, identity: String) -> Result<(Lease, Inbox), String> {
    if uuid::Uuid::parse_str(id).is_err() {
        return Err("Mã phiên không hợp lệ.".into());
    }
    let mut root = None;
    if writer {
        let abs = dir.canonicalize().map_err(err)?;
        let tree = abs
            .ancestors()
            .find(|p| p.join(".git").exists())
            .unwrap_or(&abs);
        if tree.parent().is_none() {
            return Err("Hãy chọn thư mục dự án cụ thể.".into());
        }
        let home = dirs::home_dir().ok_or("Không xác định được thư mục người dùng.")?;
        for path in [
            homes()?,
            home.join(".codex"),
            home.join(".cockpit_tools"),
            local()?.join("com.dnminh.ai-workspace"),
        ] {
            if let Ok(p) = path.canonicalize() {
                if tree.starts_with(&p) || p.starts_with(tree) {
                    return Err("Không mở quyền ghi trên thư mục chứa hồ sơ tài khoản.".into());
                }
            }
        }
        root = Some(PathBuf::from(tree.to_string_lossy().to_lowercase()));
    }
    let mut jobs = live();
    if jobs.contains_key(id) {
        return Err("Phiên này đang chạy.".into());
    }
    if jobs.len() >= 12 {
        return Err("Đã có 12 phiên đang chạy.".into());
    }
    if let Some(ref a) = root {
        if jobs
            .values()
            .filter_map(|x| x.root.as_ref())
            .any(|b| a.starts_with(b) || b.starts_with(a))
        {
            return Err(
                "Một phiên khác đang sửa cùng dự án. Chọn Chỉ đọc hoặc một worktree riêng.".into(),
            );
        }
    }
    let (tx, rx) = mpsc::unbounded_channel();
    jobs.insert(id.into(), Running { root, tx, identity });
    Ok((Lease(id.into()), rx))
}
pub(super) async fn dispatch(req: Value, emit: &Stream) -> Answer {
    let kind = field(&req, "kind");
    let slot = field(&req, "slot");
    let id = field(&req, "id");
    let action = field(&req, "action");
    match action {
        "connections" => return connections::handle(&req).await,
        "list" => return inventory(),
        "discover" => return discovery::find(&req).await,
        "chatFolder" => return discovery::chat_folder(),
        "resources" => return Ok(projects::resources().1),
        "capacity" => return Ok(json!(projects::capacity())),
        "integrateWork" => return projects::combine::integrate(&req).await,
        "project" | "worktree" | "worktrees" | "selectWorktree" => return projects::inspect(&req).await,
        "login" if slot!="desktop" => return login(kind, slot),
        "stop" | "decision" => {
            let key = if action == "stop" {
                "stop"
            } else {
                field(&req, "ticket")
            };
            let jobs = live();
            let job = jobs.get(id).ok_or("Phiên đã kết thúc.")?;
            job.tx
                .send((key.to_owned(), req["approve"] == true))
                .map_err(err)?;
            return Ok(Value::Null);
        }
        "profile" if kind == "codex" => {
            return timeout(Duration::from_secs(35), codex::run(&req, emit, None))
                .await
                .map_err(|_| "Quá thời gian đọc hồ sơ. Hãy thử lại.")?
        }
        "profile" if kind == "claude" || kind == "agy" => return other::status(kind).await,
        "run" | "history" if kind == "codex" => {}
        "run" if matches!(kind, "claude" | "agy") => {}
        _ => return Err("Thao tác không hợp lệ.".into()),
    }
    let dir = Path::new(field(&req, "folder"));
    if !dir.is_absolute() || !dir.is_dir() {
        return Err("Chọn thư mục dự án còn tồn tại.".into());
    }
    let text = field(&req, "text");
    if action == "history" {
        if uuid::Uuid::parse_str(field(&req, "thread")).is_err() {
            return Err("Không tìm thấy hội thoại đã lưu.".into());
        }
        return timeout(Duration::from_secs(35), codex::run(&req, emit, None))
            .await
            .map_err(|_| "Chưa tải được lịch sử. Hãy thử lại.")?;
    }
    if text.trim().is_empty() || text.len() > 160000 {
        return Err("Nhập yêu cầu từ 1 đến 160.000 byte.".into());
    }
    let thread = field(&req, "thread");
    if !thread.is_empty() && uuid::Uuid::parse_str(thread).is_err() {
        return Err("Mã hội thoại không hợp lệ.".into());
    }
    if matches!(field(&req,"purpose"),"director"|"summary") &&
        (!matches!(kind,"codex"|"claude") || req["mode"]!="read" ||
         ["full","network","auto","connectors","interactive"].iter().any(|flag|req[*flag]==true) ||
         !field(&req,"server").is_empty()){
        return Err("Lượt phân công và tổng hợp chỉ được đọc, không được thay đổi quyền.".into());
    }
    if req["purpose"] == "schedule" &&
        (kind != "codex" || !valid_slot(slot) || !thread.is_empty() || req["mode"] != "read"
        || field(&req,"email").is_empty() || !field(&req,"requiredMcp").is_empty()
        || !field(&req,"server").is_empty()
        || ["full","auto","network","interactive","connectors"].iter().any(|k|req[*k]==true)) {
        return Err("Lịch tự tiếp tục cần một phiên Codex chỉ đọc, không dùng kết nối.".into());
    }
    let writer = match field(&req, "mode") {
        "read" => kind == "agy",
        "write" => true,
        _ => return Err("Hãy chọn quyền.".into()),
    };
    if req["full"]==true && (req["interactive"]!=true || !writer || !field(&req,"purpose").is_empty() || req["mode"]!="write" || kind=="agy"){
        return Err("Toàn quyền chỉ dùng khi bạn gửi trực tiếp ở phiên riêng.".into())
    }
    let (_lease, mut rx) = claim(id, dir, writer, format!("{kind}/{slot}"))?;
    if kind == "claude" {
        let now = other::status(kind).await?;
        if now["logged"] != true || field(&now, "email") != field(&req, "email") {
            return Err("Tài khoản Claude đã đổi. Hãy làm mới danh sách.".into());
        }
    }
    let (approval, decisions) = mpsc::unbounded_channel();
    let execute = async {
        if writer && req.get("expectedStamp").is_some(){
            projects::verify_stamp(dir,field(&req,"expectedStamp")).await?;
        }
        if kind == "codex" {
            codex::run(&req, emit, Some(decisions)).await
        } else {
            other::run(&req, emit).await
        }
    };
    tokio::pin!(execute);
    loop {
        tokio::select! {
        result=&mut execute=>return result,
        message=rx.recv()=>match message{
        Some((key,yes)) if key!="stop"=>{let _=approval.send((key,yes));},
        _=>return Err("Đã dừng. Những thay đổi trước đó vẫn được giữ.".into())
        }
        }
    }
}
