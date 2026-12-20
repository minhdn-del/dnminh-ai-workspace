use super::*;
pub(super) mod combine;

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

async fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    #[cfg(windows)]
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
    #[cfg(not(windows))]
    let exe = "git";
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
        let path=if cfg!(windows){path.replace('/',"\\")}else{path.to_string()};
        Some(json!({"path":path,"branch":branch,"head":head,"locked":locked,"stale":stale,"bare":bare}))
    }).collect()
}

async fn list(root:&Path)->Result<Vec<Value>,String>{
    let raw=git(root,&["worktree","list","--porcelain","-z"]).await?;
    Ok(worktree_rows(&raw))
}

// Only a guarded write needs this. Status codes alone cannot distinguish
// two different edits of a file that was already dirty at planning time.
fn digest_changes(root:&Path, branch:&str, head:&str, records:&str)->Result<String,String>{
    use sha2::{Digest,Sha256};
    use std::io::Read;
    let bad="Không xác minh được các thay đổi trong dự án. Chưa cho phép ghi.";
    let mut hash=Sha256::new();
    for value in [root.canonicalize().map_err(|_|bad)?.to_string_lossy().as_ref(),branch,head,records]{
        hash.update((value.len() as u64).to_le_bytes());
        hash.update(value.as_bytes());
    }
    let mut remaining=128_u64*1024*1024;
    let mut buffer=[0u8;32768];
    for (i,record) in records.split_terminator('\0').enumerate(){
        if i>=5000||record.contains('\u{fffd}'){return Err(bad.into())}
        // Porcelain v2, NUL-delimited, no rename records or quoted paths.
        let name=if let Some(name)=record.strip_prefix("? "){name}
            else if record.starts_with("1 "){record.splitn(9,' ').nth(8).ok_or(bad)?}
            else{return Err("Có tệp xung đột hoặc trạng thái Git chưa xác định. Chưa cho phép ghi.".into())};
        let mut path=root.to_owned();
        let mut missing=false;
        if name.is_empty(){return Err(bad.into())}
        for part in Path::new(name).components(){
            let std::path::Component::Normal(piece)=part else{return Err(bad.into())};
            path.push(piece);
            let meta=match path.symlink_metadata(){
                Ok(m)=>m,
                Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{missing=true;break},
                Err(_)=>return Err(bad.into()),
            };
            if meta.is_symlink(){return Err(bad.into())}
            #[cfg(windows)]
            if std::os::windows::fs::MetadataExt::file_attributes(&meta)&0x400!=0{return Err(bad.into())}
        }
        if missing{
            if !record.starts_with("1 ")||!record[2..4].contains('D'){return Err(bad.into())}
            hash.update([0]);continue
        }
        if !path.is_file(){return Err(bad.into())}
        let mut file=std::fs::File::open(path).map_err(|_|bad)?;
        let meta=file.metadata().map_err(|_|bad)?;
        remaining=remaining.checked_sub(meta.len()).ok_or("Các tệp thay đổi vượt 128 MB. Hãy thu gọn phạm vi trước khi ghi.")?;
        hash.update([1]);hash.update(meta.len().to_le_bytes());
        let mut seen=0;
        loop{
            let n=file.read(&mut buffer).map_err(|_|bad)?;
            if n==0{break}
            seen+=n as u64;
            if seen>meta.len(){return Err(bad.into())}
            hash.update(&buffer[..n]);
        }
        let after=file.metadata().map_err(|_|bad)?;
        if seen!=meta.len()||meta.modified().ok()!=after.modified().ok(){return Err(bad.into())}
    }
    Ok(format!("{:x}",hash.finalize()))
}

pub(super) async fn verify_stamp(dir:&Path,expected:&str)->Result<(),String>{
    let state=inspect(&json!({"action":"project","folder":dir,"fingerprint":true})).await?;
    if (state.is_null()&&expected=="no-git")||
        (expected.len()==64&&field(&state,"stamp")==expected){return Ok(())}
    Err("Tệp hoặc thư mục dự án đã đổi sau khi lập kế hoạch. Đã chặn lệnh ghi.".into())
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
    let guarded=req["action"]=="project"&&req["fingerprint"]==true;
    let (dirty,stamp)=if guarded{
        let records=git(root,&["status","--porcelain=v2","-z","--no-renames","--untracked-files=all","--ignore-submodules=all"]).await?;
        let dirty=!records.is_empty();
        let (base,b,h)=(root.to_owned(),branch.clone(),head.clone());
        let digest=tokio::task::spawn_blocking(move||digest_changes(&base,&b,&h,&records)).await.map_err(err)??;
        (dirty,Some(digest))
    }else{(!git(
        root,
        &[
            "status",
            "--porcelain=v1",
            "--untracked-files=normal",
            "--ignore-submodules=all",
        ],
    )
    .await?
    .is_empty(),None)};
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
            json!({"group":common,"name":name,"branch":branch,"head":head,"dirty":dirty,"root":root,"stamp":stamp,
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
    let (_guard, _) = claim(&uuid::Uuid::new_v4().to_string(), root, true, "git".into())?;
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

#[cfg(test)]
mod worktree_tests {
    use super::*;
    #[test]
    fn digest_detects_dirty_edits_and_rejects_unsupported_paths(){
        let tmp=tempfile::tempdir().unwrap();
        let file=tmp.path().join("Bảng kê.txt");
        let hash=|line:&str|digest_changes(tmp.path(),"main","test",line);
        std::fs::write(&file,"123").unwrap();
        let before=hash("? Bảng kê.txt\0").unwrap();
        std::fs::write(&file,"321").unwrap();
        assert_ne!(before,hash("? Bảng kê.txt\0").unwrap());
        assert!(hash("? ../secret\0").is_err());
        assert!(hash("u UU unresolved\0").is_err());
        assert!(hash("? missing\0").is_err());
    }
    #[tokio::test]
    async fn no_git_stamp_cannot_be_reused_after_init(){
        let tmp=tempfile::tempdir().unwrap();
        if tmp.path().ancestors().any(|p|p.join(".git").exists()){return}
        assert!(verify_stamp(tmp.path(),"no-git").await.is_ok());
        assert!(verify_stamp(tmp.path(),"").await.is_err());
        std::fs::create_dir(tmp.path().join(".git")).unwrap();
        assert!(verify_stamp(tmp.path(),"no-git").await.is_err());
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
