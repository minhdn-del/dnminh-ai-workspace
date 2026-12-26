use super::*;

const LIMIT: usize = 8 * 1024 * 1024;
/// Keeps a conversation as a file for the AI that takes it over.
/// One file per session, replaced when it moves again and removed with an empty `text`.
/// Those older than a week go too: their sessions were closed while the app could not tell.
pub(super) fn save(dir: &Path, id: &str, text: &str) -> Answer {
    if uuid::Uuid::parse_str(id).is_err() || text.len() > LIMIT {
        return Err("Không lưu được hội thoại để chuyển.".into());
    }
    let week = Duration::from_secs(7 * 24 * 3600);
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let ours = path.extension().is_some_and(|e| e == "md")
            && path.file_stem().and_then(|n| n.to_str()).is_some_and(|n| uuid::Uuid::parse_str(n).is_ok());
        let old = entry.metadata().and_then(|m| m.modified()).is_ok_and(|at| at.elapsed().is_ok_and(|age| age > week));
        if ours && old { let _ = std::fs::remove_file(path); }
    }
    let path = dir.join(format!("{id}.md"));
    if text.is_empty() {
        let _ = std::fs::remove_file(path);
        return Ok(Value::Null);
    }
    std::fs::create_dir_all(dir).map_err(err)?;
    std::fs::write(&path, text).map_err(err)?;
    Ok(json!(path))
}
/// Where those files are. Claude Code is told of this folder, so opening one needs no permission.
pub(super) fn dir() -> Result<PathBuf, String> {
    Ok(local()?.join("com.dnminh.ai-workspace").join("handoff"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conversation_is_kept_for_the_next_ai_and_leaves_with_its_session() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("handoff");
        let id = uuid::Uuid::new_v4().to_string();
        let path = save(&dir, &id, "Người dùng: chào").unwrap();
        let path = PathBuf::from(path.as_str().unwrap());
        assert!(path.starts_with(&dir));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "Người dùng: chào");
        // Moved once more: one session never keeps two.
        save(&dir, &id, "Mới").unwrap();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        assert_eq!(save(&dir, &id, "").unwrap(), Value::Null);
        assert!(!path.exists());
        assert!(save(&dir, "../a", "x").is_err());
        assert!(save(&dir, &id, &"x".repeat(LIMIT + 1)).is_err());
    }
    #[test]
    fn files_nobody_came_back_for_are_cleared_and_other_files_are_left_alone() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("handoff");
        let (old, new) = (uuid::Uuid::new_v4().to_string(), uuid::Uuid::new_v4().to_string());
        let stale = PathBuf::from(save(&dir, &old, "cũ").unwrap().as_str().unwrap());
        std::fs::write(dir.join("ghi-chu.txt"), "của người dùng").unwrap();
        let long_ago = std::time::SystemTime::now() - Duration::from_secs(8 * 24 * 3600);
        for file in [stale.clone(), dir.join("ghi-chu.txt")] {
            std::fs::File::options().write(true).open(file).unwrap().set_modified(long_ago).unwrap();
        }
        save(&dir, &new, "mới").unwrap();
        assert!(!stale.exists());
        assert!(dir.join("ghi-chu.txt").exists());
    }
}
