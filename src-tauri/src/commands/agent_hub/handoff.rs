use super::*;

const LIMIT: usize = 8 * 1024 * 1024;
/// Keeps a conversation as a file for the AI that takes it over.
pub(super) fn save(_dir: &Path, _id: &str, _text: &str) -> Answer {
    Ok(Value::Null)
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
