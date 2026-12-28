//! What stands around a session: the project folders its work went through, the notes its AI
//! reads there and the connectors it starts with. Everything here only looks.
use super::*;

/// Work folders shown at most. A session that went through more shows the latest.
const MOST: usize = 6;

/// The project a path lies in, which for a separate work folder is that folder itself.
fn project(path: &str) -> Option<PathBuf> {
    if files::remote(path) || !Path::new(path).is_absolute() {
        return None;
    }
    let root = Path::new(path).ancestors().find(|p| p.join(".git").exists())?;
    // Written as it is on disk, so one folder named in two ways is one row.
    let root = PathBuf::from(discovery::normal(&root.canonicalize().ok()?));
    (!files::remote(&root.to_string_lossy())).then_some(root)
}
/// The instructions the AI of `kind` reads when it starts in `folder`: the project's, then the person's own.
fn guides(kind: &str, folder: &Path, root: Option<&Path>, home: Option<&Path>) -> Vec<String> {
    let names: &[&str] = match kind {
        "claude" => &["CLAUDE.md", ".claude/CLAUDE.md", "CLAUDE.local.md"],
        "codex" => &["AGENTS.override.md", "AGENTS.md"],
        _ => &["GEMINI.md", "AGENTS.md"],
    };
    let mut found: Vec<String> = Vec::new();
    for dir in [Some(folder), root, home].into_iter().flatten() {
        for file in names.iter().map(|name| dir.join(name)).filter(|file| file.is_file()) {
            let path = file.canonicalize().map(|p| discovery::normal(&p)).unwrap_or_default();
            if !path.is_empty() && !found.contains(&path) { found.push(path); }
        }
    }
    found
}
pub(super) async fn look(req: &Value) -> Answer {
    let (kind, slot, folder) = (field(req, "kind"), field(req, "slot"), field(req, "folder"));
    let mut roots: Vec<PathBuf> = Vec::new();
    for root in req["paths"].as_array().into_iter().flatten().filter_map(Value::as_str).take(200).filter_map(project) {
        if !roots.contains(&root) { roots.push(root); }
        if roots.len() == MOST { break; }
    }
    let places = futures::future::join_all(roots.iter().map(|root| async move {
        projects::inspect(&json!({"action":"project","folder":root})).await.ok().filter(|row| !row.is_null())
    })).await;
    let home = if kind == "agy" { dirs::home_dir().map(|home| home.join(".gemini")) } else { connections::home(kind, slot) };
    let here = PathBuf::from(if files::remote(folder) { "" } else { folder });
    let (guides, connectors) = if here.is_absolute() {
        let root = project(folder);
        (guides(kind, &here, root.as_deref(), home.as_deref()), connections::names(kind, slot, root.as_deref().unwrap_or(&here)))
    } else {
        (vec![], connections::names(kind, slot, Path::new("")))
    };
    Ok(json!({"places":places.into_iter().flatten().collect::<Vec<_>>(),"guides":guides,"connectors":if kind == "agy" { vec![] } else { connectors }}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn each_work_folder_is_named_once_with_its_own_branch() {
        let dir = std::env::temp_dir().join(format!("around-{}", uuid::Uuid::new_v4()));
        let (main, tree) = (dir.join("cua-hang"), dir.join("lam-rieng"));
        std::fs::create_dir_all(main.join("src")).unwrap();
        std::fs::write(main.join("src/a.ts"), "a").unwrap();
        std::fs::write(main.join("CLAUDE.md"), "Quy tắc").unwrap();
        for args in [&["init", "-q", "-b", "main"][..], &["add", "."], &["-c", "user.name=t", "-c", "user.email=t@example.invalid", "commit", "-q", "-m", "a"],
            &["worktree", "add", "-q", "-b", "viec-moi", tree.to_str().unwrap()]] {
            projects::git(&main, args).await.unwrap();
        }
        std::fs::write(tree.join("moi.txt"), "x").unwrap();
        let text = |p: PathBuf| p.to_string_lossy().into_owned();
        let paths = [text(tree.join("src/a.ts")), text(tree.join("moi.txt")).to_uppercase(), text(main.join("src/a.ts")), text(dir.join("ngoai.txt")),
            r"\\may-khac\chung\a.ts".to_owned(), "src/a.ts".to_owned()];
        let seen = look(&json!({"kind":"claude","slot":"","folder":main,"paths":paths})).await.unwrap();
        let rows: Vec<_> = seen["places"].as_array().unwrap().iter().map(|r| (field(r, "name"), field(r, "branch"), r["dirty"] == true)).collect();
        assert_eq!(rows, [("cua-hang", "viec-moi", true), ("cua-hang", "main", false)]);
        assert!(field(&seen["places"][0], "root").ends_with("lam-rieng"));
        assert!(field_at(&seen["guides"], 0).ends_with(r"cua-hang\CLAUDE.md"));
        let _ = std::fs::remove_dir_all(dir);
    }
    fn field_at(list: &Value, at: usize) -> &str {
        list[at].as_str().unwrap_or_default()
    }
}
