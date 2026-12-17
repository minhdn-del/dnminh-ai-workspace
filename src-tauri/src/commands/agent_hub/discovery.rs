//! A local index of working folders and checkpoint headers. Never read conversation
//! bodies, raw messages, credentials, or launch a provider during discovery.
use super::*;
use rusqlite::{Connection, OpenFlags};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Read;
use std::time::{Instant, UNIX_EPOCH};

#[derive(Clone)]
struct Thread {
    id: String,
    name: String,
    updated: i64,
    provider: String,
}
type Index = BTreeMap<PathBuf, Vec<Thread>>;

fn local_path(p: &Path) -> bool {
    if !p.is_absolute() || p.parent().is_none() {
        return false;
    }
    #[cfg(windows)]
    if !matches!(p.components().next(),Some(std::path::Component::Prefix(pre)) if matches!(pre.kind(),
        std::path::Prefix::Disk(_)|std::path::Prefix::VerbatimDisk(_)))
    {
        return false;
    }
    true
}
fn normal(p: &Path) -> String {
    p.to_string_lossy().trim_start_matches(r"\\?\").to_string()
}
fn safe_part(part: &str) -> bool {
    !part.is_empty()
        && !part.contains(':')
        && !part.starts_with('.')
        && !matches!(
            part.to_ascii_lowercase().as_str(),
            "luu-tru-claude"
                | "node_modules"
                | "vendor"
                | "target"
                | "dist"
                | "build"
                | "before"
                | "archive"
                | "archives"
                | "backup"
                | "old"
                | "appdata"
        )
}
fn root(p: &Path) -> Option<PathBuf> {
    if !local_path(p) {
        return None;
    }
    let path = p.canonicalize().ok()?;
    if !local_path(&path)||!path.is_dir()||path.parent()?.parent().is_none()||
        path.components().any(|c|matches!(c,std::path::Component::Normal(n) if matches!(n.to_str().unwrap_or_default().to_ascii_lowercase().as_str(),
        "luu-tru-claude"|".ssh"|".git"|".codex-soat"|"appdata"|"node_modules"|"windows"))) {return None}
    if path.components().any(|c| c.as_os_str() == ".codex")
        && !path.components().any(|c| c.as_os_str() == "worktrees")
    {
        return None;
    }
    Some(path)
}
fn regular(p: &Path) -> bool {
    let Ok(meta) = p.symlink_metadata() else {
        return false;
    };
    #[cfg(windows)]
    if std::os::windows::fs::MetadataExt::file_attributes(&meta) & 0x400 != 0 {
        return false;
    }
    !meta.is_symlink()
}
fn label(s: &str) -> String {
    let line = s
        .lines()
        .next()
        .unwrap_or_default()
        .trim()
        .trim_start_matches('#')
        .trim();
    let lower = line.to_lowercase();
    if [
        "password",
        "authorization",
        "bearer ",
        "api_key",
        "sk-",
        "token=",
        "secret",
        "http://",
        "https://",
        "@",
    ]
    .iter()
    .any(|t| lower.contains(t))
    {
        return String::new();
    }
    line.chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(160)
        .collect()
}
fn threads(db: &Path, provider: &str, index: &mut Index) -> Result<(), ()> {
    if !regular(db) || !db.is_file() {
        return Err(());
    }
    let c = Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|_| ())?;
    c.busy_timeout(Duration::from_millis(80)).map_err(|_| ())?;
    c.execute_batch("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF;")
        .map_err(|_| ())?;
    let mut q=c.prepare("SELECT id,cwd,coalesce(name,''),updated_at FROM threads WHERE archived=0 AND (thread_source='user' OR thread_source IS NULL) ORDER BY updated_at DESC LIMIT 500")
        .or_else(|_|c.prepare("SELECT id,cwd,'',updated_at FROM threads WHERE archived=0 ORDER BY updated_at DESC LIMIT 500")).map_err(|_|())?;
    let rows = q
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })
        .map_err(|_| ())?;
    let mut cache = HashMap::new();
    for (id, cwd, title, at) in rows.flatten() {
        if uuid::Uuid::parse_str(&id).is_err() || cwd.len() > 1024 || index.len() >= 160 {
            continue;
        }
        let Some(path) = cache
            .entry(cwd.clone())
            .or_insert_with(|| root(Path::new(&cwd)))
            .clone()
        else {
            continue;
        };
        let list = index.entry(path).or_default();
        if list.len() < 40 && !list.iter().any(|r| r.id == id) {
            list.push(Thread {
                id,
                name: label(&title),
                updated: at.saturating_mul(1000),
                provider: provider.into(),
            });
        }
    }
    Ok(())
}
fn header(path: &Path) -> Option<(String, Value, u64)> {
    if !regular(path) || !path.is_file() {
        return None;
    }
    let file = fs::File::open(path).ok()?;
    let t = file
        .metadata()
        .ok()?
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_millis() as u64;
    let mut bytes = Vec::new();
    file.take(8192).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    if text.trim().is_empty() || text.contains('\0') {
        return None;
    }
    let mut record = Value::Null;
    let mut title = String::new();
    for line in text.trim_start_matches('\u{feff}').lines().take(18) {
        if line.starts_with("# ") && title.is_empty() {
            title = label(line)
        }
        if let Some(raw) = line
            .strip_prefix("<!-- dn-resume ")
            .and_then(|s| s.strip_suffix(" -->"))
        {
            record = serde_json::from_str(raw).ok()?;
        }
    }
    Some((title, record, t))
}
fn point_name(name: &str) -> bool {
    let s = name.to_ascii_lowercase();
    s.ends_with(".md")
        && (s == "checkpoint.md"
            || s.starts_with("checkpoint-")
            || s.starts_with("checkpoint_")
            || s.starts_with("resume_")
            || s.starts_with("resume-"))
        && !["-old.", "_old.", "-backup.", "_backup."]
            .iter()
            .any(|x| s.contains(x))
}
fn resolve_in(dir: &Path, rel: &str) -> Option<PathBuf> {
    if rel.is_empty() || rel.len() > 450 {
        return None;
    }
    let mut out = dir.to_owned();
    for piece in Path::new(rel).components() {
        let std::path::Component::Normal(v) = piece else {
            return None;
        };
        if !safe_part(v.to_str()?) {
            return None;
        }
        out.push(v);
        if !regular(&out) {
            return None;
        }
    }
    let abs = out.canonicalize().ok()?;
    abs.starts_with(dir).then_some(abs)
}
// The source may be separate from the conversation folder. A free-text path
// is never a binding. Require an existing local project plus manifest proof.
fn source(meta: &Value, point: &Path, known: &Index, docs: &[PathBuf]) -> Option<PathBuf> {
    use sha2::{Digest, Sha256};
    let dir = root(Path::new(meta["source"].as_str()?))?;
    if !known.contains_key(&dir) && !docs.iter().any(|d| dir.starts_with(d)) {
        return None;
    }
    let base = point.parent()?;
    let file = resolve_in(base, "source-sha256.json")?;
    if file.metadata().ok()?.len() > 256 * 1024 {
        return None;
    }
    let list: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    let mut matched = HashSet::new();
    for (name, rec) in list.as_object()?.iter().take(24) {
        if !name.starts_with("src/") && !name.starts_with("src-tauri/") {
            continue;
        }
        let Some(src) = resolve_in(&dir, name) else {
            continue;
        };
        if !src.is_file() || src.metadata().ok()?.len() > 1048576 {
            continue;
        }
        if format!("{:x}", Sha256::digest(fs::read(&src).ok()?)) == field(rec, "after") {
            matched.insert(src);
        }
        if matched.len() >= 2 {
            return Some(dir);
        }
    }
    None
}
fn collect(dir: &Path, entries: &mut Vec<PathBuf>, depth: usize, deadline: Instant) {
    if depth > 2 || entries.len() >= 200 || Instant::now() > deadline {
        return;
    }
    let Ok(files) = fs::read_dir(dir) else { return };
    let mut children = Vec::new();
    for e in files.flatten().take(512) {
        if Instant::now() > deadline {
            break;
        }
        let name = e.file_name().to_string_lossy().to_string();
        let low = name.to_lowercase();
        if !safe_part(&name) {
            continue;
        }
        if point_name(&name) && regular(&e.path()) && e.path().is_file() {
            entries.push(e.path());
        } else if depth < 2
            && children.len() < 40
            && (depth == 0
                || matches!(
                    low.as_str(),
                    "checkpoints" | "checkpoint" | "docs" | "handoff"
                )
                || low.starts_with("ceo-"))
            && e.file_type().is_ok_and(|t| t.is_dir())
            && regular(&e.path())
        {
            children.push(e.path());
        }
    }
    for child in children {
        collect(&child, entries, depth + 1, deadline)
    }
}
fn records(index: Index, docs: &[PathBuf]) -> Value {
    let deadline = Instant::now() + Duration::from_secs(4);
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    let mut roots = index.iter().collect::<Vec<_>>();
    roots.sort_by_key(|(_, list)| {
        std::cmp::Reverse(list.iter().map(|r| r.updated).max().unwrap_or(i64::MAX))
    });
    for (cwd, threads) in roots {
        if Instant::now() > deadline {
            break;
        }
        let mut points = Vec::new();
        collect(cwd, &mut points, 0, deadline);
        let name = label(&cwd.file_name().unwrap_or_default().to_string_lossy());
        let recent = threads.iter().max_by_key(|s| s.updated);
        if let Some(row) = recent {
            rows.push(
                json!({"folder":normal(cwd),"name":name,"session":row.name,"provider":row.provider,
                "sessionAt":row.updated,"ref":&row.id[..8],"at":row.updated}),
            );
        }
        for point in points {
            let Some((mut heading, mut meta, mut at)) = header(&point) else {
                if let Some(t) = point
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
                {
                    rows.push(
                        json!({"name":name,"folder":normal(cwd),"at":t.as_millis() as u64,
                        "checkpoint":normal(&point),"invalid":true}),
                    );
                }
                continue;
            };
            let mut file = point.clone();
            let base = point.parent().unwrap_or(cwd);
            let mut invalid = false;
            if let Some(next) = meta["checkpoint"].as_str() {
                let found = resolve_in(base, next)
                    .filter(|p| point_name(&p.file_name().unwrap_or_default().to_string_lossy()));
                if let Some((p, (h, m, t))) = found.and_then(|p| header(&p).map(|v| (p, v))) {
                    file = p;
                    heading = h;
                    meta = m;
                    at = t;
                } else {
                    invalid = true
                }
            }
            if !seen.insert(file.clone()) {
                continue;
            }
            let linked = if meta["source"]
                .as_str()
                .and_then(|s| root(Path::new(s)))
                .as_deref()
                == Some(cwd)
            {
                Some(cwd.clone())
            } else {
                source(&meta, &file, &index, docs)
            };
            if meta.get("source").is_some() && linked.is_none() {
                invalid = true
            }
            let source = linked.as_deref().unwrap_or(cwd);
            let owner = threads.iter().find(|r| r.id == field(&meta, "thread"));
            let session = owner.or(recent);
            let title = label(field(&meta, "name"));
            let title = if title.is_empty() {
                if heading.is_empty() {
                    name.clone()
                } else {
                    heading
                }
            } else {
                title
            };
            rows.push(json!({"name":title,"folder":normal(source),"home":normal(cwd),"at":at,
                "checkpoint":normal(&file),"invalid":invalid,"summary":label(field(&meta,"summary")),
                "session":session.map(|t|&t.name),"ref":session.map(|t|&t.id[..8]),"linked":owner.is_some(),
                "sessionAt":session.map(|t|t.updated),"provider":session.map(|t|&t.provider)}));
        }
    }
    json!({"rows":rows,"limited":Instant::now()>deadline})
}
fn scan(req: Value) -> Answer {
    let user = dirs::home_dir().ok_or("Không tìm thấy thư mục người dùng.")?;
    let mut index = Index::new();
    let mut docs = Vec::new();
    let mut homes = vec![(user.join(".codex"), "Codex Desktop".to_string())];
    if let Some(d) = dirs::document_dir() {
        docs.push(d.join("Codex"))
    }
    docs.push(user.join("Documents/Codex"));
    if let Some(slots) = req["slots"].as_array() {
        for key in slots.iter().take(16).filter_map(Value::as_str) {
            if let Ok(p) = slot_path(key) {
                homes.push((p, "Codex CLI".into()))
            }
        }
    }
    let docs = docs
        .into_iter()
        .filter_map(|d| d.canonicalize().ok())
        .collect::<Vec<_>>();
    if let Some(folders) = req["folders"].as_array() {
        for folder in folders.iter().take(40).filter_map(Value::as_str) {
            if let Some(p) = root(Path::new(folder)) {
                index.entry(p).or_default();
            }
        }
    }
    let mut skipped = 0;
    for (home, label) in homes {
        let mut db = home.join("state_5.sqlite");
        if !db.is_file() {
            db = home.join("sqlite/state_5.sqlite")
        }
        if db.is_file() && threads(&db, &label, &mut index).is_err() {
            skipped += 1;
        }
    }
    let mut result = records(index, &docs);
    result["unavailable"] = json!(skipped);
    Ok(result)
}
pub(super) async fn find(req: &Value) -> Answer {
    let query = req.clone();
    tokio::task::spawn_blocking(move || scan(query))
        .await
        .map_err(err)?
}
pub(super) fn chat_folder() -> Answer {
    let parent = local()?.join("com.dnminh.ai-workspace");
    let dir = parent.join("conversation");
    fs::create_dir_all(&dir).map_err(err)?;
    if !regular(&dir)
        || dir.canonicalize().map_err(err)?.parent()
            != Some(parent.canonicalize().map_err(err)?.as_path())
    {
        return Err("Không mở được thư mục trò chuyện riêng.".into());
    }
    Ok(json!(dir))
}

#[cfg(test)]
mod discovery_tests {
    use super::*;
    fn scope() -> tempfile::TempDir {
        tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap()
    }
    #[test]
    fn reads_only_current_user_rows_and_checkpoint_headers() {
        let tmp = scope();
        let dir = tmp.path().canonicalize().unwrap();
        let db = dir.join("test.db");
        let c = Connection::open(&db).unwrap();
        c.execute_batch("CREATE TABLE threads(id TEXT,cwd TEXT,name TEXT,updated_at INTEGER,thread_source TEXT,archived INTEGER,body TEXT);").unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        for (src, arc) in [("user", 0), ("user", 1), ("subagent", 0)] {
            let key = if src == "user" && arc == 0 {
                id.clone()
            } else {
                uuid::Uuid::new_v4().to_string()
            };
            c.execute(
                "INSERT INTO threads VALUES(?,?,?,123,?,?,'never-forward')",
                rusqlite::params![key, normal(&dir), "Dự án", src, arc],
            )
            .unwrap();
        }
        drop(c);
        let bytes = fs::read(&db).unwrap();
        let mut index = Index::new();
        threads(&db, "Local", &mut index).unwrap();
        assert_eq!(index[&dir].len(), 1);
        assert_eq!(fs::read(db).unwrap(), bytes);
        fs::write(
            dir.join("CHECKPOINT.md"),
            format!(
                "<!-- dn-resume {} -->\nnever-forward",
                json!({"name":"Project","thread":id})
            ),
        )
        .unwrap();
        let result = records(index, &[]);
        assert!(!result.to_string().contains("never-forward"));
        assert_eq!(result["rows"][1]["linked"], true);
        assert_eq!(result["rows"][1]["sessionAt"], 123000);
    }
    #[test]
    fn rejects_traversal_missing_db_old_or_sensitive_content() {
        let tmp = scope();
        let dir = tmp.path().canonicalize().unwrap();
        assert!(threads(&dir.join("absent.db"), "Test", &mut Index::new()).is_err());
        assert!(!dir.join("absent.db").exists());
        assert!(resolve_in(&dir, "../CHECKPOINT.md").is_none());
        assert!(resolve_in(&dir, "C:/other/CHECKPOINT.md").is_none());
        assert!(label("Authorization: Bearer demo").is_empty());
        assert!(!point_name("checkpoint_backup.md"));
        assert!(!safe_part("luu-tru-claude"));
        fs::write(
            dir.join("CHECKPOINT.md"),
            "<!-- dn-resume {\"checkpoint\":\"../CHECKPOINT.md\"} -->",
        )
        .unwrap();
        let result = records(Index::from([(dir, vec![])]), &[]);
        assert_eq!(result["rows"][0]["invalid"], true);
        let dir = tmp.path().canonicalize().unwrap();
        fs::write(dir.join("CHECKPOINT.md"), "<!-- dn-resume {malformed} -->").unwrap();
        let result = records(Index::from([(dir, vec![])]), &[]);
        assert_eq!(result["rows"][0]["invalid"], true);
    }
    #[test]
    fn separate_source_requires_two_distinct_matching_local_files() {
        use sha2::{Digest, Sha256};
        let tmp = scope();
        let dir = tmp.path().canonicalize().unwrap();
        let dest = dir.join("other");
        fs::create_dir_all(dest.join("src")).unwrap();
        let point = dir.join("CHECKPOINT.md");
        let record = json!({"source":normal(&dest)});
        let index = Index::from([(dest.clone(), vec![])]);
        let hash = json!({"after":format!("{:x}",Sha256::digest(b"a"))});
        fs::write(
            dir.join("source-sha256.json"),
            json!({"src/a":hash,"src/b":hash}).to_string(),
        )
        .unwrap();
        fs::write(dest.join("src/a"), "a").unwrap();
        assert_eq!(source(&record, &point, &index, &[]), None);
        fs::write(dest.join("src/b"), "a").unwrap();
        assert_eq!(source(&record, &point, &index, &[]), Some(dest.clone()));
        assert_eq!(source(&record, &point, &Index::new(), &[]), None);
    }
}
