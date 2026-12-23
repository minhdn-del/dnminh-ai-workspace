//! Finds the user's projects when the AI asks for one by name.
//! Reads folder names, `.git/config` remotes and the working folders of saved
//! Codex conversations. Never reads conversation text or credentials.
use super::*;
use rusqlite::{Connection, OpenFlags};
use std::collections::{HashSet, VecDeque};
use std::fs;
use std::time::Instant;

const MAX_RESULTS: usize = 20;
const MAX_FOLDERS: usize = 6000;

fn normal(p: &Path) -> String {
    p.to_string_lossy().trim_start_matches(r"\\?\").to_string()
}
fn regular(p: &Path) -> bool {
    let Ok(meta) = p.symlink_metadata() else {
        return false;
    };
    // A junction or a symlink can loop or lead to another disk.
    #[cfg(windows)]
    if std::os::windows::fs::MetadataExt::file_attributes(&meta) & 0x400 != 0 {
        return false;
    }
    !meta.is_symlink()
}
/// Folders that are never a project and are slow to walk.
fn skipped(name: &str) -> bool {
    name.starts_with('.') || name.starts_with('$') || matches!(
        name.to_ascii_lowercase().as_str(),
        "node_modules" | "vendor" | "target" | "dist" | "build" | "out" | "bin" | "obj" | "venv" | "__pycache__"
            | "appdata" | "application data" | "windows" | "program files" | "program files (x86)" | "programdata"
            | "system volume information" | "recovery" | "perflogs" | "library" | "applications" | "luu-tru-claude"
    )
}
fn expand(raw: &str) -> PathBuf {
    let raw = raw.trim().trim_matches('"');
    match raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")).or((raw == "~").then_some("")) {
        Some(rest) => dirs::home_dir().map(|home| home.join(rest)).unwrap_or_else(|| PathBuf::from(raw)),
        None => PathBuf::from(raw),
    }
}
/// Whether a folder named by the AI or the user exists, and its real path.
pub(super) fn check_folder(raw: &str) -> Value {
    let path = expand(raw);
    let found = path.is_absolute().then(|| path.canonicalize().ok()).flatten().filter(|p| p.is_dir());
    match found {
        Some(p) => json!({"exists":true,"root":normal(&p)}),
        None => json!({"exists":false,"root":raw.trim()}),
    }
}

/// The last part of "owner/repo", a URL or a path, in lower case.
fn wanted(query: &str) -> String {
    let query = query.trim().trim_end_matches(['/', '\\']).trim_end_matches(".git");
    query.rsplit(['/', '\\', ':']).next().unwrap_or(query).trim().to_lowercase()
}
/// 3 = same name, 2 = starts with it, 1 = contains it or its remote names it.
fn score(dir: &Path, name: &str, word: &str, full: &str) -> u8 {
    let name = name.to_lowercase();
    if word.is_empty() { return 1; }
    if name == word { return 3; }
    if name.starts_with(word) { return 2; }
    if name.contains(word) { return 1; }
    // A clone can live in a folder with another name. The remote still names it.
    let config = dir.join(".git").join("config");
    if config.metadata().is_ok_and(|m| m.is_file() && m.len() <= 64 * 1024) {
        if let Ok(text) = fs::read_to_string(config) {
            let text = text.to_lowercase();
            return u8::from(text.lines().any(|line| {
                let line = line.trim();
                line.starts_with("url") && (line.contains(&format!("/{word}.git")) || line.ends_with(&format!("/{word}"))
                    || (full.contains('/') && line.contains(full)))
            }));
        }
    }
    0
}
struct Found {
    name: String,
    root: PathBuf,
    score: u8,
    depth: usize,
}
/// Walks the given folders breadth first and collects Git projects.
fn walk(roots: &[(PathBuf, usize)], query: &str, deadline: Instant) -> Vec<Found> {
    let word = wanted(query);
    let full = query.trim().trim_end_matches(".git").to_lowercase();
    let mut queue: VecDeque<(PathBuf, usize, usize)> = roots.iter().map(|(p, max)| (p.clone(), 0, *max)).collect();
    let mut seen = HashSet::new();
    let mut found: Vec<Found> = Vec::new();
    let mut visited = 0;
    while let Some((dir, depth, max)) = queue.pop_front() {
        if Instant::now() > deadline || visited >= MAX_FOLDERS || found.iter().filter(|f| f.score == 3).count() >= MAX_RESULTS {
            break;
        }
        if !seen.insert(dir.clone()) { continue; }
        visited += 1;
        if dir.join(".git").exists() {
            let name = dir.file_name().unwrap_or_default().to_string_lossy().to_string();
            let score = score(&dir, &name, &word, &full);
            if score > 0 { found.push(Found { name, root: dir.clone(), score, depth }); }
            // A project's own folders are not searched for more projects.
            continue;
        }
        if depth >= max { continue; }
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten().take(2000) {
            let name = entry.file_name().to_string_lossy().to_string();
            if skipped(&name) || !entry.file_type().is_ok_and(|t| t.is_dir()) || !regular(&entry.path()) { continue; }
            queue.push_back((entry.path(), depth + 1, max));
        }
    }
    found.sort_by(|a, b| b.score.cmp(&a.score).then(a.depth.cmp(&b.depth)).then(a.name.cmp(&b.name)));
    found
}
/// Working folders of saved Codex conversations, newest first.
fn recent(db: &Path) -> Vec<PathBuf> {
    if !regular(db) || !db.is_file() {
        return vec![];
    }
    let Ok(c) = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX) else {
        return vec![];
    };
    if c.busy_timeout(Duration::from_millis(80)).is_err()
        || c.execute_batch("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF;").is_err() {
        return vec![];
    }
    let Ok(mut q) = c.prepare("SELECT cwd FROM threads WHERE archived=0 ORDER BY updated_at DESC LIMIT 400") else {
        return vec![];
    };
    let Ok(rows) = q.query_map([], |r| r.get::<_, String>(0)) else { return vec![] };
    let mut seen = HashSet::new();
    rows.flatten().filter(|cwd| cwd.len() <= 1024 && seen.insert(cwd.to_lowercase())).map(PathBuf::from).collect()
}
/// Where people keep code: the home folder, its usual subfolders and other disks.
fn places() -> Vec<(PathBuf, usize)> {
    let mut rows = Vec::new();
    if let Some(home) = dirs::home_dir() {
        for name in ["source", "repos", "projects", "Projects", "dev", "code", "work", "workspace", "git", "GitHub", "src",
            "Documents", "Desktop", "Documents/GitHub", "Documents/Codex", "source/repos"] {
            rows.push((home.join(name), 4));
        }
        if let Some(docs) = dirs::document_dir() { rows.push((docs, 4)); }
        if let Some(desk) = dirs::desktop_dir() { rows.push((desk, 3)); }
        rows.push((home, 3));
    }
    #[cfg(windows)]
    for letter in b'C'..=b'Z' {
        let drive = PathBuf::from(format!("{}:\\", letter as char));
        if drive.is_dir() { rows.push((drive, 3)); }
    }
    rows.into_iter().filter(|(p, _)| p.is_dir()).collect()
}
fn search(query: String) -> Value {
    let deadline = Instant::now() + Duration::from_millis(3500);
    let word = wanted(&query);
    let full = query.trim().trim_end_matches(".git").to_lowercase();
    let mut rows: Vec<Found> = Vec::new();
    // Folders the user already worked in with Codex are the best guess.
    let mut stores = Vec::new();
    if let Some(home) = dirs::home_dir() { stores.push(home.join(".codex")); }
    if let Ok(entries) = homes().and_then(|root| fs::read_dir(root).map_err(err)) {
        stores.extend(entries.flatten().filter(|e| slot_path(&e.file_name().to_string_lossy()).is_ok()).map(|e| e.path()));
    }
    for store in stores {
        let db = [store.join("state_5.sqlite"), store.join("sqlite/state_5.sqlite")].into_iter().find(|p| p.is_file());
        for cwd in db.map(|db| recent(&db)).unwrap_or_default() {
            if !cwd.is_absolute() || !cwd.is_dir() { continue; }
            let root = cwd.ancestors().find(|p| p.join(".git").exists()).unwrap_or(&cwd).to_path_buf();
            let name = root.file_name().unwrap_or_default().to_string_lossy().to_string();
            let score = score(&root, &name, &word, &full);
            if score > 0 && !skipped(&name) { rows.push(Found { name, root, score, depth: 0 }); }
        }
    }
    rows.sort_by(|a, b| b.score.cmp(&a.score));
    rows.extend(walk(&places(), &query, deadline));
    rows.sort_by(|a, b| b.score.cmp(&a.score));
    let mut seen = HashSet::new();
    json!(rows.into_iter().filter(|f| seen.insert(normal(&f.root).to_lowercase())).take(MAX_RESULTS)
        .map(|f| json!({"name":f.name,"root":normal(&f.root)})).collect::<Vec<_>>())
}
/// Git projects on this computer whose folder or remote matches the name.
pub(super) async fn find_repos(query: &str) -> Answer {
    let query = query.trim().chars().take(200).collect::<String>();
    tokio::task::spawn_blocking(move || search(query)).await.map_err(err)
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
    fn repo(base: &Path, rel: &str, remote: &str) -> PathBuf {
        let dir = base.join(rel);
        fs::create_dir_all(dir.join(".git")).unwrap();
        if !remote.is_empty() {
            fs::write(dir.join(".git/config"), format!("[remote \"origin\"]\n\turl = {remote}\n")).unwrap();
        }
        dir
    }
    fn later() -> Instant {
        Instant::now() + Duration::from_secs(5)
    }
    #[test]
    fn finds_projects_by_folder_name_best_match_first() {
        let tmp = scope();
        let base = tmp.path().canonicalize().unwrap();
        let exact = repo(&base, "work/shop", "");
        repo(&base, "work/shop-admin", "");
        repo(&base, "deep/a/b/my-shop-tools", "");
        repo(&base, "work/blog", "");
        fs::create_dir_all(base.join("work/shop-notes")).unwrap();
        let found = walk(&[(base.clone(), 4)], "shop", later());
        assert_eq!(found.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["shop", "shop-admin", "my-shop-tools"]);
        assert_eq!(found[0].root, exact);
        assert_eq!(walk(&[(base.clone(), 4)], "", later()).len(), 4);
        assert!(walk(&[(base, 1)], "shop", later()).is_empty());
    }
    #[test]
    fn a_github_name_matches_the_remote_of_a_renamed_clone() {
        let tmp = scope();
        let base = tmp.path().canonicalize().unwrap();
        repo(&base, "code/ws", "https://github.com/acme/ai-workspace.git");
        repo(&base, "code/other", "git@github.com:acme/else.git");
        let found = walk(&[(base.clone(), 3)], "acme/ai-workspace", later());
        assert_eq!(found.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["ws"]);
        assert_eq!(walk(&[(base.clone(), 3)], "https://github.com/acme/ai-workspace.git", later()).len(), 1);
        assert!(walk(&[(base, 3)], "missing", later()).is_empty());
    }
    #[test]
    fn heavy_and_hidden_folders_are_not_walked() {
        let tmp = scope();
        let base = tmp.path().canonicalize().unwrap();
        repo(&base, "node_modules/pkg", "");
        repo(&base, ".cache/pkg", "");
        let inner = repo(&base, "app", "");
        repo(&inner, "packages/pkg", "");
        assert!(walk(&[(base.clone(), 4)], "pkg", later()).is_empty());
        assert!(walk(&[(base, 4)], "pkg", Instant::now() - Duration::from_secs(1)).is_empty());
        assert_eq!(wanted("C:\\code\\Shop\\"), "shop");
        assert_eq!(wanted("acme/Shop.git"), "shop");
    }
    #[test]
    fn a_folder_is_checked_before_a_session_moves_there() {
        let tmp = scope();
        let dir = tmp.path().canonicalize().unwrap();
        let ok = check_folder(&dir.to_string_lossy());
        assert_eq!(ok, json!({"exists":true,"root":normal(&dir)}));
        assert_eq!(check_folder("relative/path")["exists"], false);
        assert_eq!(check_folder(&dir.join("missing").to_string_lossy())["exists"], false);
        fs::write(dir.join("file.txt"), "x").unwrap();
        assert_eq!(check_folder(&dir.join("file.txt").to_string_lossy())["exists"], false);
    }
    #[test]
    fn recent_reads_only_the_folder_column() {
        let tmp = scope();
        let dir = tmp.path().canonicalize().unwrap();
        let db = dir.join("state.sqlite");
        let c = Connection::open(&db).unwrap();
        c.execute_batch("CREATE TABLE threads(id TEXT,cwd TEXT,updated_at INTEGER,archived INTEGER,body TEXT);").unwrap();
        for (cwd, at, archived) in [("C:/code/a", 2, 0), ("C:/code/b", 3, 0), ("C:/CODE/A", 1, 0), ("C:/code/old", 9, 1)] {
            c.execute("INSERT INTO threads VALUES('x',?,?,?,'never-forward')", rusqlite::params![cwd, at, archived]).unwrap();
        }
        drop(c);
        let bytes = fs::read(&db).unwrap();
        assert_eq!(recent(&db), [PathBuf::from("C:/code/b"), PathBuf::from("C:/code/a")]);
        assert_eq!(fs::read(&db).unwrap(), bytes);
        assert!(recent(&dir.join("absent.sqlite")).is_empty());
    }
}
