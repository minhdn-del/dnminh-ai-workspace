use super::*;
use std::collections::{BTreeMap, HashSet};

// Read declarations only. Do not print URLs, headers, environment variables,
// tool commands or errors containing fragments of user configuration.
pub(super) fn project_names(root:&Path)->Value{
    json!({"codex":inspect(root,".codex/config.toml",false).ok(),"claude":inspect(root,".mcp.json",false).ok()})
}

fn inspect(root:&Path,relative:&str,include_disabled:bool)->Result<Vec<String>,()>{
    let path=root.join(relative);
    let meta=match path.symlink_metadata(){
        Ok(m)=>m,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(vec![]),Err(_)=>return Err(())
    };
    if !meta.is_file()||meta.is_symlink()||meta.len()>512*1024||
        !path.canonicalize().map_err(|_|())?.starts_with(root.canonicalize().map_err(|_|())?){return Err(())}
    let text=std::fs::read_to_string(path).map_err(|_|())?;
    let text=text.trim_start_matches('\u{feff}');
    let mut names=Vec::new();
    if relative.ends_with(".json"){
        let doc=serde_json::from_str::<Value>(text).map_err(|_|())?;
        if let Some(map)=doc.get("mcpServers"){
            names.extend(map.as_object().ok_or(())?.keys().filter(|k|valid_name(k)).cloned());
        }
    }else{
        let doc=text.parse::<toml_edit::Document>().map_err(|_|())?;
        if let Some(table)=doc.get("mcp_servers"){
            for (key,value) in table.as_table_like().ok_or(())?.iter(){
                if valid_name(key)&&(include_disabled||value.get("enabled").and_then(|x|x.as_bool())!=Some(false)){names.push(key.to_string())}
            }
        }
    }
    names.sort();Ok(names)
}

// A profile probe cannot vouch for an identically named project server.
fn project_conflict(folder: &Path, root: &Path, key: &str) -> Result<bool, String> {
    let invalid = "Chưa xác minh được cấu hình MCP của dự án.";
    let folder = folder.canonicalize().map_err(|_| invalid)?;
    let root = root.canonicalize().map_err(|_| invalid)?;
    if !folder.is_dir() || !folder.starts_with(&root) {
        return Err(invalid.into());
    }
    for dir in folder.ancestors() {
        let names = inspect(dir, ".codex/config.toml", true).map_err(|_| invalid)?;
        if names.iter().any(|name| name.eq_ignore_ascii_case(key)) {
            return Ok(true);
        }
        if dir == root.as_path() { break; }
    }
    Ok(false)
}

pub(super) fn check_route(req: &Value, key: &str) -> Result<(), String> {
    let slot = field(req, "slot");
    if !valid_name(key) || slot == "desktop" || field(req, "email").is_empty() {
        return Err("Chưa xác minh được hồ sơ Codex CLI.".into());
    }
    let config = inventory("codex", &base("codex", slot)?)?;
    if config["servers"][key] != true ||
        config["missing"].as_array().is_some_and(|list| list.iter().any(|k| k == key)) {
        return Err("Hồ sơ MCP đã thay đổi. Hãy kiểm tra lại kết nối.".into());
    }
    let folder = Path::new(field(req, "folder"));
    let root = Path::new(field(req, "projectRoot"));
    if !folder.is_absolute() || !root.is_absolute() || project_conflict(folder, root, key)? {
        return Err("Tên MCP trùng hoặc chưa xác minh được cấu hình dự án.".into());
    }
    Ok(())
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && name.as_bytes()[0].is_ascii_alphanumeric()
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
}
fn plugin(v: &str) -> bool {
    v.split_once('@')
        .is_some_and(|(name, market)| valid_name(name) && valid_name(market))
}
fn base(kind: &str, slot: &str) -> Result<PathBuf, String> {
    let home = dirs::home_dir().ok_or("Không có thư mục người dùng.")?;
    match (kind, slot) {
        ("codex", "desktop") => Ok(home.join(".codex")),
        ("codex", s) => slot_path(s),
        ("claude", "") => Ok(std::env::var_os("CLAUDE_CONFIG_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".claude"))),
        _ => Err("Hồ sơ không được hỗ trợ.".into()),
    }
}
fn read(path: PathBuf) -> Result<String, String> {
    match std::fs::read_to_string(path) {
        Ok(s) => Ok(s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        _ => Err("Không đọc được cấu hình.".into()),
    }
}
fn read_json(path: PathBuf) -> Answer {
    let text = read(path)?;
    if text.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(&text).map_err(|_| "Cấu hình JSON không hợp lệ.".into())
}
// Only check explicit local launcher files. Relative commands are resolved by
// the CLI. Never execute a command or access an UNC target during inventory.
fn missing_local(path:&str)->bool {
    let p=Path::new(path);
    #[cfg(windows)]
    if !matches!(p.components().next(),Some(std::path::Component::Prefix(prefix)) if matches!(prefix.kind(),std::path::Prefix::Disk(_))){return false}
    p.is_absolute() && matches!(p.try_exists(),Ok(false))
}
fn missing_launcher(cmd:&str,args:Option<&toml_edit::Array>)->bool{
    if missing_local(cmd){return true}
    let Some(args)=args else{return false};
    let shell=Path::new(cmd).file_stem().and_then(|n|n.to_str()).unwrap_or("").to_ascii_lowercase();
    if !matches!(shell.as_str(),"powershell"|"pwsh"){return false}
    let mut file=false;
    for arg in args.iter().filter_map(|v|v.as_str()){
        if file{return missing_local(arg)}
        if arg.eq_ignore_ascii_case("-command"){break}
        file=arg.eq_ignore_ascii_case("-file");
    }
    false
}
fn claude_config(dir:&Path)->Answer{
    let root=if std::env::var_os("CLAUDE_CONFIG_DIR").is_some(){dir}else{dir.parent().ok_or("Thiếu hồ sơ.")?};
    read_json(root.join(".claude.json"))
}
fn shadowed(config:&Value,path:&Path,key:&str)->bool{
    let normalize=|s:&str|s.replace('\\',"/").trim_end_matches('/').to_lowercase();
    let expected=normalize(&path.to_string_lossy());
    config["projects"].as_object().is_some_and(|projects|projects.iter().any(|(folder,scope)|{
        let f=normalize(folder);
        (expected==f||expected.starts_with(&(f+"/"))) && !scope["mcpServers"][key].is_null()
    }))
}
pub(super) fn isolate(cmd:&mut Command, slot:&str)->Result<(),String>{
    let config=inventory("codex",&base("codex",slot)?)?;
    cmd.args(["-c","features.apps=false","-c","web_search=\"disabled\""]);
    for section in ["mcp_servers","plugins"] {
        let entries=&config[if section=="plugins"{"plugins"}else{"servers"}];
        for name in entries.as_object().ok_or("Không đọc được cấu hình lịch.")?.keys() {
            if !valid_name(name) && !plugin(name) {return Err("Không tách được kết nối cho lịch.".into())}
            cmd.arg("-c").arg(format!("{section}.\"{name}\".enabled=false"));
        }
    }
    Ok(())
}
fn inventory(kind: &str, dir: &Path) -> Answer {
    let mut plugins = BTreeMap::new();
    let mut servers = BTreeMap::new();
    let mut missing=Vec::new();
    if kind == "codex" {
        let doc = read(dir.join("config.toml"))?
            .parse::<toml_edit::Document>()
            .map_err(|_| "Chưa đọc được cấu hình Codex.")?;
        for (section, table) in [("plugins", &mut plugins), ("mcp_servers", &mut servers)] {
            if let Some(items) = doc.get(section).and_then(|item| item.as_table_like()) {
                for (name, val) in items.iter() {
                    if section=="mcp_servers" && val.get("enabled").and_then(|x|x.as_bool())!=Some(false)
                       && missing_launcher(val.get("command").and_then(|x|x.as_str()).unwrap_or(""),val.get("args").and_then(|x|x.as_array())){
                        missing.push(name.to_string());
                    }
                    table.insert(
                        name.to_owned(),
                        val.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true),
                    );
                }
            }
        }
    } else {
        if let Some(map) = claude_config(dir)?["mcpServers"].as_object() {
            for k in map.keys() {
                servers.insert(k.clone(), true);
            }
        }
        if let Some(map) =
            read_json(dir.join("plugins/installed_plugins.json"))?["plugins"].as_object()
        {
            for k in map.keys() {
                plugins.insert(k.clone(), false);
            }
        }
        if let Some(map) = read_json(dir.join("settings.json"))?["enabledPlugins"].as_object() {
            for (k, v) in map {
                plugins.insert(k.clone(), v == true);
            }
        }
    }
    let mut result=json!({"servers":servers,"plugins":plugins});
    if !missing.is_empty(){result["missing"]=json!(missing)}
    Ok(result)
}
fn endpoint(s: &str) -> bool {
    let Ok(url) = url::Url::parse(s) else {
        return false;
    };
    url.has_host()
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
        && url.query().is_none()
        && (url.scheme() == "https"
            || url.scheme() == "http"
                && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")))
}
fn catalog(data: &Value) -> Vec<String> {
    let mut items = vec![];
    for x in data["available"].as_array().into_iter().flatten() {
        let mut key = field(x, "pluginId").to_string();
        if key.is_empty() {
            key = field(x, "id").to_string();
        }
        if !plugin(&key) {
            key = format!("{}@{}", field(x, "name"), field(x, "marketplaceName"));
        }
        if plugin(&key) {
            items.push(key)
        }
    }
    items.sort();
    items.dedup();
    items.truncate(12000);
    items
}
static CHANGING: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);
struct Change(String);
impl Drop for Change {
    fn drop(&mut self) {
        if let Ok(mut m) = CHANGING.lock() {
            m.remove(&self.0);
        }
    }
}
pub(super) async fn handle(req: &Value) -> Answer {
    let (kind, slot, op, key) = (
        field(req, "kind"),
        field(req, "slot"),
        field(req, "op"),
        field(req, "key"),
    );
    let dir = base(kind, slot)?;
    let config = inventory(kind, &dir)?;
    if op == "list" {
        return Ok(config);
    }
    let is_codex = kind == "codex";
    let mut run_dir=local()?;
    let mut cmd = command(kind, slot)?;
    let _guard =
        if op == "catalog" {
            cmd.args(["plugin", "list", "--json", "--available"]);
            None
        } else {
            if req["confirm"] != true {
                return Err("Hãy xác nhận thay đổi kết nối.".into());
            }
            let identity = format!("{kind}/{slot}");
            if live().values().any(|v| v.identity == identity) {
                return Err("Đợi phiên sử dụng hồ sơ này kết thúc.".into());
            }
            if !CHANGING.lock().map_err(err)?.insert(identity.clone()) {
                return Err("Đang cập nhật hồ sơ này.".into());
            }
            let guard = Change(identity);
            let is_server = valid_name(key) && config["servers"].get(key).is_some();
            match op {
                "business" if is_codex && slot!="desktop" && !field(req,"email").is_empty()
                    && (is_server && config["servers"][key]==true || key=="codex_apps" && !is_server) => {
                    let _keep = guard;
                    return timeout(Duration::from_secs(70),codex::run(req,&|_|Ok(()),None))
                        .await.map_err(|_|"Hết thời gian chờ kết nối Mộc Sinh.")?;
                }
                "probe" if is_server && config["servers"][key] == true => {
                    if is_codex {
                        if config["missing"].as_array().is_some_and(|list|list.iter().any(|k|k==key)){
                            return Err("Thiếu tệp khởi động MCP. Khôi phục tệp rồi bấm Làm mới.".into())
                        }
                        let _keep = guard;
                        return timeout(Duration::from_secs(30),codex::run(req,&|_|Ok(()),None))
                            .await.map_err(|_| "Máy chủ chưa trả lời trong 30 giây.")?
                            .map_err(|_|"Không xác nhận được kết nối. Kiểm tra máy chủ hoặc đăng nhập lại.".into());
                    }
                    let requested=field(req,"folder");
                    if !requested.is_empty(){
                        let path=Path::new(requested);
                        if !path.is_absolute()||!path.is_dir(){
                            return Err("Thư mục kiểm tra không còn tồn tại. Chọn lại worktree.".into())
                        }
                        // Claude enforces its own trust decision. Never mark a
                        // project trusted or start a project override by name.
                        let names=project_names(path);
                        let declared=names["claude"].as_array().ok_or("Chưa đọc được .mcp.json của dự án.")?;
                        if declared.iter().any(|k|k==key)||shadowed(&claude_config(&dir)?,path,key){
                            return Err("Tên MCP trùng giữa dự án và tài khoản. Chọn thư mục khác để kiểm tra tài khoản.".into())
                        }
                        run_dir=path.to_path_buf();
                    }
                    cmd.args(["mcp","get",key]).env("NO_COLOR","1");
                }
                "add" if valid_name(key) && !is_server && endpoint(field(req, "url")) => {
                    let url = field(req, "url");
                    if is_codex {
                        cmd.args(["mcp", "add", key, "--url", url]);
                    } else {
                        cmd.args([
                            "mcp",
                            "add",
                            "--scope",
                            "user",
                            "--transport",
                            "http",
                            key,
                            url,
                        ]);
                    }
                }
                "remove" if is_server => {
                    cmd.args(["mcp", "remove"]);
                    if !is_codex {
                        cmd.args(["--scope", "user"]);
                    }
                    cmd.arg(key);
                }
                "login" | "logout" if is_server => {
                    cmd.args(["mcp", op, key]);
                }
                "install" | "uninstall" if plugin(key) => {
                    cmd.args([
                        "plugin",
                        if !is_codex {
                            op
                        } else if op == "install" {
                            "add"
                        } else {
                            "remove"
                        },
                        key,
                    ]);
                }
                "enable" | "disable" if !is_codex && plugin(key) => {
                    cmd.args(["plugin", op, key]);
                }
                _ => return Err(
                    "Kiểm tra tên, địa chỉ HTTPS và tránh trùng kết nối. Không dán khóa vào URL."
                        .into(),
                ),
            }
            Some(guard)
        };
    cmd.current_dir(run_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let (child, _job) = hosted::spawn(&mut cmd).map_err(err)?;
    let result = timeout(
        Duration::from_secs(if matches!(op, "catalog"|"probe") { 30 } else { 120 }),
        child.wait_with_output(),
    )
    .await
    .map_err(|_| "CLI chưa trả lời. Hãy làm mới trước khi thử lại.")?
    .map_err(err)?;
    if !result.status.success() {
        return Err("CLI không hoàn tất. Kiểm tra quyền, tên và trạng thái đăng nhập.".into());
    }
    if op == "probe" {
        let stdout=String::from_utf8_lossy(&result.stdout);
        if stdout.lines().any(|l|l.trim().starts_with("Status:") && l.to_ascii_lowercase().contains("not trusted")){
            return Err("Claude chưa tin cậy thư mục. Bấm MCP theo worktree và chọn một thư mục đã được bạn tin cậy.".into())
        }
        if stdout.lines().any(|l|l.trim().starts_with("Scope:")&&!l.trim().starts_with("Scope: User config")){
            return Err("MCP ở thư mục này không thuộc hồ sơ người dùng. Chọn thư mục khác để đối chiếu.".into())
        }
        // The Windows CLI emits a square root symbol instead of a checkmark.
        if stdout.lines().any(|line|matches!(line.trim(),"Status: √ Connected"|"Status: ✓ Connected"|"Status: Connected")){
            return Ok(json!({"connected":true}));
        }
        return Err("Chưa xác nhận kết nối. Kiểm tra máy chủ và đăng nhập Claude.".into())
    }
    if op == "catalog" {
        let v: Value =
            serde_json::from_slice(&result.stdout).map_err(|_| "Không đọc được kho tiện ích.")?;
        return Ok(json!(catalog(&v)));
    }
    inventory(kind, &dir)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_inspection_returns_names_only(){
        let tmp=tempfile::tempdir().unwrap();
        let root=tmp.path();
        std::fs::create_dir(root.join(".codex")).unwrap();
        std::fs::write(root.join(".codex/config.toml"),"[mcp_servers.inside]\ncommand='never-run'\n[mcp_servers.no]\nenabled=false").unwrap();
        std::fs::write(root.join(".mcp.json"),r#"{"mcpServers":{"reader":{"env":{"key":"never-print"}}}}"#).unwrap();
        assert_eq!(project_names(root),json!({"codex":["inside"],"claude":["reader"]}));
        std::fs::write(root.join(".mcp.json"),"{broken").unwrap();
        assert!(project_names(root)["claude"].is_null());
    }
    #[test]
    fn project_route_checks_parent_overrides_and_invalid_files() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let child = root.join("work");
        std::fs::create_dir(&child).unwrap();
        std::fs::create_dir(root.join(".codex")).unwrap();
        let config = root.join(".codex/config.toml");
        std::fs::write(&config, "[mcp_servers.Reports]\nenabled=false").unwrap();
        assert!(project_conflict(&child, root, "reports").unwrap());
        assert!(!project_conflict(&child, root, "other").unwrap());
        assert!(project_conflict(root, &child, "other").is_err());
        std::fs::write(config, "[").unwrap();
        assert!(project_conflict(&child, root, "reports").is_err());
    }
    #[test]
    fn shares_no_local_override(){
        let config=json!({"projects":{"C:/team/a":{"mcpServers":{"demo":{}}}}});
        assert!(shadowed(&config,Path::new("c:\\TEAM\\a\\child"),"demo"));
        assert!(!shadowed(&config,Path::new("C:/team/another"),"demo"));
        assert!(!shadowed(&config,Path::new("C:/team/a"),"other"));
    }
    #[test]
    fn missing_powershell_file(){
        let tmp=tempfile::tempdir().unwrap();
        let script=tmp.path().join("missing.ps1");
        let file=tmp.path().join("config.toml");
        std::fs::write(&file,format!("[mcp_servers.bridge]\ncommand='powershell.exe'\nargs=['-NoProfile','-File','{}']\n",script.display())).unwrap();
        assert_eq!(inventory("codex",tmp.path()).unwrap()["missing"],json!(["bridge"]));
        std::fs::write(&script,"").unwrap();
        assert!(inventory("codex",tmp.path()).unwrap()["missing"].is_null());
    }
    #[test]
    fn projection() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("config.toml"),"[plugins.'guide@local']\nenabled=true\n[mcp_servers.demo]\nurl='https://localhost/sensitive'\nbearer_token_env_var='private'\n").unwrap();
        let info = inventory("codex", tmp.path()).unwrap();
        assert_eq!(
            info,
            json!({"plugins":{"guide@local":true},"servers":{"demo":true}})
        );
        assert!(valid_name("local-1") && !valid_name("--commands") && !valid_name("a b"));
        assert!(plugin("abc@local") && !plugin("a@b@c") && !plugin("-x@abc"));
        assert!(
            !endpoint("javascript:bad")
                && !endpoint("https://test/?token=private")
                && !endpoint("http://example.com")
        );
        assert!(endpoint("https://example.com/mcp") && endpoint("http://127.0.0.1:9910"));
        assert_eq!(
            catalog(&json!({"available":[{"pluginId":"ok@market"},{"pluginId":"bad"}]})),
            vec!["ok@market"]
        );
    }
}
