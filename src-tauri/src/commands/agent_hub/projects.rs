use super::*;

// A conservative ceiling for simultaneous team members, not for open chats.
pub(super) fn capacity() -> usize { resources().0 }
pub(super) fn resources() -> (usize,Value) {
    static MONITOR: LazyLock<Mutex<(sysinfo::System,Option<std::time::Instant>,f32)>> =
        LazyLock::new(||Mutex::new((sysinfo::System::new(),None,0.0)));
    let mut state = MONITOR.lock().unwrap_or_else(|e|e.into_inner());
    let (sys,at,usage)=&mut *state;
    let sampled=at.is_some();
    sys.refresh_memory();
    // Windows needs two CPU samples. The first one often reports 100% on idle systems.
    if at.is_none_or(|t|t.elapsed()>=sysinfo::MINIMUM_CPU_UPDATE_INTERVAL){
        sys.refresh_cpu_usage();
        if at.is_some(){*usage=sys.global_cpu_usage();}
        *at=Some(std::time::Instant::now());
    }
    let load_cap=if *usage>=90.0{1}else if *usage>=75.0{2}else{4};
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2);
    let memory = sys.available_memory() / 1_073_741_824;
    let capacity=(threads / 2).min((memory / 2) as usize).clamp(1, load_cap);
    (capacity,json!({"parallel":capacity,"cpu":sampled.then_some(*usage),
        "available":sys.available_memory(),"total":sys.total_memory()}))
}

pub(super) async fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let exe = ["ProgramFiles", "LOCALAPPDATA"]
        .iter()
        .filter_map(std::env::var_os)
        .flat_map(|p| {
            [
                PathBuf::from(&p).join("Git/cmd/git.exe"),
                PathBuf::from(p).join("Programs/Git/cmd/git.exe"),
            ]
        })
        .find(|p| p.is_file())
        .ok_or("Chưa tìm thấy Git cho Windows.")?;
    let mut cmd = Command::new(exe);
    cmd.current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR")
        .args(["--no-optional-locks", "-c", "core.fsmonitor=false"])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let (child, _job) = hosted::spawn(&mut cmd).map_err(err)?;
    let data = timeout(
        Duration::from_secs(if args.starts_with(&["worktree","add"]) { 120 } else { 8 }),
        child.wait_with_output(),
    )
    .await
    .map_err(|_| "Git phản hồi chậm. Kiểm tra danh sách thư mục trước khi thử lại.")?
    .map_err(err)?;
    if !data.status.success() {
        return Err("Git không thực hiện được. Kiểm tra quyền và trạng thái dự án.".into());
    }
    Ok(String::from_utf8_lossy(&data.stdout).trim().to_string())
}
/// Files and folders of the project that match what was typed after "@", best first.
/// Git lists them where there is a repository, so ignored files stay out; elsewhere a bounded walk does.
pub(super) async fn files(req: &Value) -> Answer {
    let dir = PathBuf::from(field(req, "folder"));
    if !dir.is_absolute() || !dir.is_dir() {
        return Ok(json!([]));
    }
    let query = field(req, "query").trim().replace('\\', "/").to_lowercase();
    if query.len() > 200 {
        return Ok(json!([]));
    }
    Ok(json!(ranked(&listed(&dir).await, &query, 40)))
}
/// Every file of the project, by its path inside the folder.
async fn listed(dir: &Path) -> Vec<String> {
    match git(dir, &["ls-files", "--cached", "--others", "--exclude-standard", "-z"]).await {
        Ok(raw) => raw.split('\0').filter(|p| !p.is_empty() && !p.contains('\u{fffd}')).take(200_000).map(str::to_owned).collect(),
        Err(_) => {
            let dir = dir.to_path_buf();
            tokio::task::spawn_blocking(move || walk(&dir)).await.unwrap_or_default()
        }
    }
}
/// The project file whose path ends with `end`, in lower case. The shortest one when several do.
pub(super) async fn ending(dir: &Path, end: &str) -> Option<String> {
    let inner = format!("/{end}");
    listed(dir).await.into_iter().filter(|path| {
        let path = path.to_lowercase();
        path == end || path.ends_with(&inner)
    }).min_by_key(String::len)
}
/// Every file under `root`, without what is never the user's own work. Bounded in depth and number.
fn walk(root: &Path) -> Vec<String> {
    const SKIP: [&str; 9] = ["node_modules", "target", "dist", "build", "out", "vendor", "__pycache__", "venv", "bin"];
    let (mut found, mut queue) = (Vec::new(), std::collections::VecDeque::from([(root.to_path_buf(), 0usize)]));
    while let Some((dir, depth)) = queue.pop_front() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else { continue };
            if name.starts_with('.') || kind.is_symlink() { continue }
            if kind.is_dir() {
                if depth < 7 && !SKIP.contains(&name.as_str()) { queue.push_back((entry.path(), depth + 1)); }
            } else if let Ok(rest) = entry.path().strip_prefix(root) {
                found.push(rest.to_string_lossy().replace('\\', "/"));
                if found.len() >= 20_000 { return found; }
            }
        }
    }
    found
}
/// The best matches for `query` among the files and the folders that hold them.
/// A name that is the query comes first, then one that starts with it, then one that contains it,
/// then a path that contains it, then one that has its letters in order. Shorter paths win a tie.
fn ranked(files: &[String], query: &str, limit: usize) -> Vec<String> {
    let mut folders = std::collections::BTreeSet::new();
    for file in files {
        let mut path = file.as_str();
        while let Some((parent, _)) = path.rsplit_once('/') {
            if !folders.insert(format!("{parent}/")) { break; }
            path = parent;
        }
    }
    let ordered = |text: &str| { let mut letters = query.chars(); let mut want = letters.next();
        for c in text.chars() { if Some(c) == want { want = letters.next(); } } want.is_none() };
    let mut hits = files.iter().map(String::as_str).chain(folders.iter().map(String::as_str)).filter_map(|path| {
        let lower = path.to_lowercase();
        let bare = lower.trim_end_matches('/');
        let name = bare.rsplit('/').next().unwrap_or_default();
        let score = if query.is_empty() { (bare.matches('/').count() * 2 + usize::from(!path.ends_with('/'))).min(250) }
            else if name == query || bare == query { 0 }
            else if name.starts_with(query) { 1 }
            else if name.contains(query) { 2 }
            else if lower.contains(query) { 3 }
            else if ordered(&lower) { 4 }
            else { return None };
        Some((score, path.len(), path))
    }).collect::<Vec<_>>();
    hits.sort_unstable();
    hits.into_iter().take(limit).map(|(_, _, path)| path.to_owned()).collect()
}
// Use NUL delimiters: paths may contain spaces, Unicode or literal newlines.
// Do not run status in every checkout. Inspect just the selected folder.
fn worktree_rows(raw:&str)->Vec<Value>{
    raw.split("\0\0").filter_map(|record|{
        let mut fields=record.split('\0');
        let path=fields.next()?.strip_prefix("worktree ")?;
        if path.is_empty() || path.contains('\u{fffd}') {return None;}
        let (mut branch, mut head)=("","");
        let (mut locked,mut stale,mut bare)=(false,false,false);
        for field in fields{
            if let Some(value)=field.strip_prefix("branch refs/heads/"){branch=value}
            if let Some(value)=field.strip_prefix("HEAD "){head=value}
            match field.split(' ').next(){
                Some("locked")=>locked=true,
                Some("prunable")=>stale=true,
                Some("bare")=>bare=true,
                _=>{}
            }
        }
        let path=path.replace('/',"\\");
        Some(json!({"path":path,"branch":branch,"head":head,"locked":locked,"stale":stale,"bare":bare}))
    }).collect()
}

async fn list(root:&Path)->Result<Vec<Value>,String>{
    let raw=git(root,&["worktree","list","--porcelain","-z"]).await?;
    Ok(worktree_rows(&raw))
}

pub(super) async fn inspect(req: &Value) -> Answer {
    let dir = Path::new(field(req, "folder"));
    if !dir.is_absolute() || !dir.is_dir() {
        return Err("Không tìm thấy thư mục.".into());
    }
    let create = req["action"] == "worktree";
    let Some(root) = dir.ancestors().find(|p| p.join(".git").exists()) else {
        return if create {
            Err("Đây không phải dự án Git.".into())
        } else {
            Ok(Value::Null)
        };
    };
    let common = git(
        root,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )
    .await?;
    if req["action"]=="worktrees" {
        return Ok(json!({"group":common,"root":root,"rows":list(root).await?}));
    }
    let checked=req["action"]=="selectWorktree";
    if checked {
        // Recheck the registry when the user clicks a row. Never check out a
        // branch, prune an entry or grant trust while browsing.
        let candidate=field(req,"path");
        if common!=field(req,"group") || !list(root).await?.iter().any(|r|
            r["path"]==candidate && r["head"]==req["head"] && r["branch"]==req["branch"]
            && r["stale"]==false && r["bare"]==false) {
            return Err("Danh sách đã thay đổi. Làm mới rồi chọn lại.".into())
        }
    }
    let root=if checked{Path::new(field(req,"path"))}else{root};
    if checked && (!root.is_absolute()||!root.is_dir()||!root.join(".git").exists()
        ||git(root,&["rev-parse","--path-format=absolute","--git-common-dir"]).await?!=common){
        return Err("Không tìm thấy đúng thư mục của dự án. Hãy làm mới.".into())
    }
    let branch = git(root, &["branch", "--show-current"]).await?;
    let head = git(root, &["rev-parse", "--verify", "HEAD"])
        .await
        .unwrap_or_default();
    let dirty = !git(
        root,
        &[
            "status",
            "--porcelain=v1",
            "--untracked-files=normal",
            "--ignore-submodules=all",
        ],
    )
    .await?
    .is_empty();
    if !create {
        if checked && (head!=field(req,"head") || branch!=field(req,"branch")){
            return Err("Nhánh hoặc phiên bản đã đổi. Hãy làm mới.".into())
        }
        let name = Path::new(&common)
            .parent()
            .and_then(Path::file_name)
            .unwrap_or_default()
            .to_string_lossy();
        return Ok(
            json!({"group":common,"name":name,"branch":branch,"head":head,"dirty":dirty,"root":root,
                "connections":if checked{connections::project_names(root)}else{Value::Null}}),
        );
    }
    if req["confirm"] != true
        || dirty
        || head.len() < 8
        || head != field(req, "head")
        || common != field(req, "group")
        || !head.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(
            "Hãy kiểm tra lại dự án. Chỉ tách thư mục từ bản đã lưu trong Git và chưa thay đổi."
                .into(),
        );
    }
    let (_guard, _, _) = claim(&uuid::Uuid::new_v4().to_string(), "git".into())?;
    let id = uuid::Uuid::new_v4().simple().to_string();
    let folder = root
        .parent()
        .ok_or("Thiếu thư mục cha.")?
        .join(format!("dn-work-{}", &id[..10]));
    let dest = folder.to_str().ok_or("Tên thư mục không hợp lệ.")?;
    let new_branch = format!("dn-hub/{}", &id[..10]);
    if folder.exists() {
        return Err("Thư mục đã tồn tại.".into());
    }
    git(
        root,
        &["worktree", "add", "-b", &new_branch, "--", dest, &head],
    )
    .await?;
    if git(&folder, &["rev-parse", "HEAD"]).await? != head {
        return Err("Hãy kiểm tra lại phiên bản trong thư mục mới.".into());
    }
    Ok(json!({"folder":folder,"branch":new_branch}))
}

/// The project's own hand-over note, as it is written on disk.
/// The folder itself comes first, then the top of its repository, then the main copy a separate
/// work folder came from: such notes are often left out of Git, so the separate copy has none.
pub(super) async fn checkpoint(req: &Value) -> Answer {
    const ENOUGH: u64 = 64 * 1024;
    let dir = PathBuf::from(field(req, "folder"));
    if !dir.is_absolute() || !dir.is_dir() {
        return Ok(Value::Null);
    }
    let mut places = vec![dir.clone()];
    if let Some(root) = dir.ancestors().find(|p| p.join(".git").exists()) {
        places.push(root.to_path_buf());
        if root.join(".git").is_file() {
            let common = git(root, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).await.unwrap_or_default();
            places.extend(Path::new(&common).parent().map(Path::to_path_buf));
        }
    }
    for path in places.iter().map(|place| place.join("CHECKPOINT.md")) {
        let Ok(meta) = tokio::fs::symlink_metadata(&path).await else { continue };
        let Ok(file) = tokio::fs::File::open(&path).await else { continue };
        if !meta.is_file() { continue }
        let mut bytes = Vec::new();
        tokio::io::AsyncReadExt::read_to_end(&mut tokio::io::AsyncReadExt::take(file, ENOUGH), &mut bytes).await.map_err(err)?;
        let at = meta.modified().ok().and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |at| at.as_millis() as u64);
        let text = String::from_utf8_lossy(&bytes);
        return Ok(json!({"path":discovery::normal(&path),"at":at,"text":text.trim_start_matches('\u{feff}')}));
    }
    Ok(Value::Null)
}

#[cfg(test)]
mod worktree_tests {
    use super::*;

    #[tokio::test]
    async fn the_note_of_a_project_is_found_from_any_folder_of_it() {
        let root = std::env::temp_dir().join(format!("dnminh-note-{}", uuid::Uuid::new_v4()));
        let main = root.join("app");
        std::fs::create_dir_all(main.join("src")).unwrap();
        let read = |dir: PathBuf| async move { checkpoint(&json!({"folder":dir})).await.unwrap() };
        assert_eq!(read(main.clone()).await, Value::Null);
        assert_eq!(checkpoint(&json!({"folder":"app"})).await.unwrap(), Value::Null);
        for args in [&["init", "-q"][..], &["-c", "user.name=a", "-c", "user.email=a@example.test", "commit", "-q", "--allow-empty", "-m", "a"],
            &["worktree", "add", "-q", "../side", "-b", "side"]] {
            git(&main, args).await.unwrap();
        }
        std::fs::write(main.join("CHECKPOINT.md"), "\u{feff}# Dự án\n").unwrap();
        // The folder itself, a folder inside it, and a separate work folder whose copy has no note.
        for dir in [main.clone(), main.join("src"), root.join("side")] {
            let note = read(dir.clone()).await;
            assert_eq!(note["text"], "# Dự án\n", "{dir:?}");
            assert!(note["path"].as_str().unwrap().ends_with("CHECKPOINT.md"));
            assert!(note["at"].as_u64().unwrap() > 1_700_000_000_000);
        }
        // A folder's own note comes first, and a very long one is read by its beginning.
        std::fs::write(root.join("side/CHECKPOINT.md"), "đ".repeat(100_000)).unwrap();
        let own = read(root.join("side")).await;
        assert!(own["text"].as_str().unwrap().starts_with("đđ") && own["text"].as_str().unwrap().len() <= 70_000);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_file_mention_finds_the_closest_names_first() {
        let files = ["src/pages/Orders.tsx", "src/pages/OrdersTable.tsx", "src/utils/reorder.ts", "docs/orders/README.md", "src/main.rs", "Cargo.toml"]
            .map(str::to_owned);
        assert_eq!(ranked(&files, "orders", 4), ["docs/orders/", "src/pages/Orders.tsx", "src/pages/OrdersTable.tsx", "docs/orders/README.md"]);
        assert_eq!(ranked(&files, "pages/ord", 5), ["src/pages/Orders.tsx", "src/pages/OrdersTable.tsx"]);
        // Letters in order still find it: "smr" is src/main.rs.
        assert_eq!(ranked(&files, "smr", 5), ["src/main.rs"]);
        assert!(ranked(&files, "zzz", 5).is_empty());
        // Nothing typed yet: the top of the project first.
        assert_eq!(ranked(&files, "", 3), ["src/", "docs/", "Cargo.toml"]);
    }

    #[test]
    fn a_folder_without_git_is_walked_without_hidden_or_generated_files() {
        let root = std::env::temp_dir().join(format!("dnminh-files-{}", uuid::Uuid::new_v4()));
        for dir in ["src/deep", ".git", "node_modules/x", "target"] { std::fs::create_dir_all(root.join(dir)).unwrap(); }
        for file in ["src/a.ts", "src/deep/b.ts", ".git/config", "node_modules/x/index.js", "target/out.bin", ".env", "README.md"] {
            std::fs::write(root.join(file), "x").unwrap();
        }
        let mut found = walk(&root);
        found.sort();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, ["README.md", "src/a.ts", "src/deep/b.ts"]);
    }
    #[test]
    fn porcelain_keeps_unicode_and_excludes_lock_reason(){
        let rows=worktree_rows("worktree C:/Trúc Xanh/nhánh 2\0HEAD 1337\0branch refs/heads/v2/kế-toán\0locked private\0\0worktree X:/test\0HEAD f00\0detached\0prunable old\0\0worktree /test\0bare\0\0");
        assert_eq!(rows.len(),3);
        assert_eq!(rows[0]["branch"],"v2/kế-toán");
        assert!(rows[0]["path"].as_str().unwrap().contains("Trúc Xanh"));
        assert_eq!(rows[0]["locked"],true);
        assert!(!json!(rows).to_string().contains("private"));
        assert_eq!(rows[1]["stale"],true);assert_eq!(rows[1]["branch"],"");
        assert_eq!(rows[2]["bare"],true);
    }
}
