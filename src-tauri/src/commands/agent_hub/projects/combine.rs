use super::*;
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;

// Git for Windows expands short TEMP aliases (e.g. RUNNER~1) when
// registering a worktree. Validate the real directory, not its spelling.
fn registered(root: &Path, registry: &[Value], head: &str, branch: &str) -> Result<bool, String> {
    let actual = root.canonicalize().map_err(err)?;
    Ok(registry.iter().any(|r| {
        field(r, "head") == head
            && field(r, "branch") == branch
            && r["locked"] == false
            && r["stale"] == false
            && Path::new(field(r, "path"))
                .canonicalize()
                .is_ok_and(|registered| registered == actual)
    }))
}

const INVALID: &str = "Thay đổi ngoài phạm vi, trùng tệp hoặc sai mốc Git. Đã dừng ghép.";
fn allowed(path: &str) -> bool {
    path.len() <= 190
        && path.split('/').all(|part| {
            let base = part.split('.').next().unwrap_or("").to_ascii_lowercase();
            !base.is_empty()
                && !part.ends_with([' ', '.'])
                && !part.starts_with(' ')
                && !matches!(base.as_str(), "nul" | "aux" | "prn" | "con" | "com" | "lpt")
                && !base
                    .starts_with("com")
                    .then(|| base[3..].parse::<u8>().is_ok())
                    .unwrap_or(false)
                && !base
                    .starts_with("lpt")
                    .then(|| base[3..].parse::<u8>().is_ok())
                    .unwrap_or(false)
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || " _-.".contains(c))
        })
}
fn check_node(p: &Path, dir: bool) -> Result<(), String> {
    let m = fs::symlink_metadata(p).map_err(err)?;
    if m.is_symlink() || (dir && !m.is_dir()) || (!dir && !m.is_file()) {
        return Err(INVALID.into());
    }
    #[cfg(windows)]
    if std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x400 != 0 {
        return Err(INVALID.into());
    }
    Ok(())
}
fn paths(records: &str) -> Result<Vec<(&str, bool)>, String> {
    records
        .split_terminator('\0')
        .map(|rec| {
            let (name, new) = if let Some(p) = rec.strip_prefix("? ") {
                (p, true)
            } else if rec.starts_with("1 .M N... ") {
                let f: Vec<_> = rec.splitn(9, ' ').collect();
                if f.len() != 9 || f[3] != f[5] || !matches!(f[3], "100644" | "100755") {
                    return Err(INVALID.into());
                }
                (f[8], false)
            } else {
                return Err(INVALID.into());
            };
            if !allowed(name) {
                return Err(INVALID.into());
            }
            Ok((name, new))
        })
        .collect()
}
async fn changes(root: &Path) -> Result<String, String> {
    git(
        root,
        &[
            "status",
            "--porcelain=v2",
            "-z",
            "--no-renames",
            "--untracked-files=all",
            "--ignore-submodules=none",
        ],
    )
    .await
}
fn put(root: &Path, name: &str, new: bool, data: &[u8]) -> Result<(), String> {
    let dest = root.join(name);
    check_node(root, true)?;
    let mut part = root.to_owned();
    for component in name.split('/').take(name.matches('/').count()) {
        part.push(component);
        if new && !part.try_exists().map_err(err)? {
            fs::create_dir(&part).map_err(err)?
        }
        check_node(&part, true)?;
        if part.join(".git").exists() {
            return Err(INVALID.into());
        }
    }
    if !new {
        check_node(&dest, false)?
    }
    let tmp = dest.with_file_name(uuid::Uuid::new_v4().to_string());
    let mut out = fs::File::create_new(&tmp).map_err(err)?;
    out.write_all(data).map_err(err)?;
    out.sync_all().map_err(err)?;
    drop(out);
    if new {
        fs::hard_link(&tmp, &dest).map_err(err)?;
        fs::remove_file(tmp).map_err(err)?;
    } else {
        fs::set_permissions(&tmp, fs::metadata(&dest).map_err(err)?.permissions()).map_err(err)?;
        fs::rename(tmp, dest).map_err(err)?;
    }
    Ok(())
}

// Sources must be distinct registered Hub trees. Only populate a NEW tree.
// No checkout, index mutation, commit or merge in any existing directory.
pub(crate) async fn integrate(req: &Value) -> Answer {
    let origin = Path::new(field(req, "folder"));
    let stamp = field(req, "stamp");
    let head = field(req, "head");
    let lanes = req["lanes"].as_array().ok_or(INVALID)?;
    if req["confirm"] != true
        || lanes.len() != 2
        || stamp.len() != 64
        || !origin.is_absolute()
        || !origin.join(".git").exists()
    {
        return Err(INVALID.into());
    }
    verify_stamp(origin, stamp).await?;
    if !changes(origin).await?.is_empty() {
        return Err(INVALID.into());
    }
    let registry = list(origin).await?;
    let mut leases = Vec::new();
    let mut names = BTreeSet::new();
    let mut edits = Vec::new();
    let mut bytes = 16 * 1024 * 1024u64;
    for lane in lanes {
        let root = Path::new(field(lane, "folder"));
        let branch = field(lane, "branch");
        let id = branch.strip_prefix("dn-hub/").ok_or(INVALID)?;
        if id.len() != 10
            || !id.bytes().all(|c| c.is_ascii_hexdigit())
            || root != origin.with_file_name(format!("dn-work-{id}"))
            || root == origin
        {
            return Err("Tên thư mục không khớp với nhánh riêng.".into());
        }
        check_node(root, true)?;
        if !registered(root, &registry, head, branch)? {
            return Err("Thư mục, nhánh hoặc phiên bản không khớp danh sách Git.".into());
        }
        leases.push(claim(
            &uuid::Uuid::new_v4().to_string(),
            root,
            true,
            "git".into(),
        )?);
        let expected = field(lane, "stamp");
        if expected.len() != 64 {
            return Err(INVALID.into());
        }
        verify_stamp(root, expected).await?;
        let records = changes(root).await?;
        let files = lane["files"].as_array().ok_or(INVALID)?;
        let actual = paths(&records)
            .map_err(|_| "Phát hiện thay đổi không phải sửa hoặc thêm tệp bình thường.")?;
        if files.is_empty() || files.len() > 12 || actual.len() != files.len() {
            return Err("Số tệp thay đổi không khớp phần việc đã giao.".into());
        }
        for (name, new) in actual {
            if !files.iter().any(|f| f.as_str() == Some(name))
                || !names.insert(name.to_ascii_lowercase())
            {
                return Err(INVALID.into());
            }
            let path = root.join(name);
            check_node(&path, false)?;
            bytes = bytes
                .checked_sub(fs::metadata(&path).map_err(err)?.len())
                .ok_or(INVALID)?;
            let data = fs::read(path).map_err(err)?;
            if data.contains(&0) || std::str::from_utf8(&data).is_err() {
                return Err(INVALID.into());
            }
            edits.push((name.to_owned(), new, data));
        }
        if digest_changes(root, branch, head, &records)? != expected {
            return Err(
                "Nội dung tệp hoặc trạng thái mô-đun con thay đổi trong lúc đối chiếu.".into(),
            );
        }
    }
    let created=inspect(&json!({"action":"worktree","group":req["group"],"head":head,"folder":origin,"confirm":true})).await?;
    let dest = Path::new(field(&created, "folder"));
    let result: Answer = async {
        let _guard = claim(&uuid::Uuid::new_v4().to_string(), dest, true, "git".into())?;
        verify_stamp(origin, stamp).await?;
        if !changes(dest).await?.is_empty() {
            return Err(INVALID.into());
        }
        for (name, new, data) in &edits {
            put(dest, name, *new, data)?
        }
        let state = inspect(&json!({"action":"project","folder":dest,"fingerprint":true})).await?;
        let records = changes(dest).await?;
        let actual = paths(&records)?;
        if actual.len() != edits.len()
            || state["branch"] != created["branch"]
            || field(&state, "head") != head
        {
            return Err(INVALID.into());
        }
        for (name, new, data) in &edits {
            if !actual.contains(&(name.as_str(), *new))
                || fs::read(dest.join(name)).map_err(err)? != *data
            {
                return Err(INVALID.into());
            }
        }
        for lane in lanes {
            verify_stamp(Path::new(field(lane, "folder")), field(lane, "stamp")).await?
        }
        verify_stamp(origin, stamp).await?;
        Ok(state)
    }
    .await;
    result.map_err(|e| {
        format!(
            "{e} Kiểm tra thư mục riêng chưa nghiệm thu {}",
            dest.display()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_unsafe_or_non_edit() {
        for p in [
            "../a",
            "C:/src",
            ".git/hooks/x",
            ".env",
            "a//b",
            "con.txt",
            "a:b",
            "./a",
            "x./a",
            "a\\b",
            "lpt1",
        ] {
            assert!(!allowed(p), "{p}")
        }
        assert!(allowed("src/Account-2.ts"));
        for r in [
            "1 .D N... 100644 100644 000000 1 1 a\0",
            "? .git/x\0",
            "1 M. N... 100644 100644 100644 1 1 a\0",
        ] {
            assert!(paths(r).is_err())
        }
    }
    #[tokio::test]
    async fn combine_two_real_trees() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("sample");
        fs::create_dir(&dir).unwrap();
        git(&dir, &["init"]).await.unwrap();
        fs::write(dir.join("a.txt"), "old").unwrap();
        git(&dir, &["add", "a.txt"]).await.unwrap();
        git(
            &dir,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-m",
                "base",
            ],
        )
        .await
        .unwrap();
        let mut req = inspect(&json!({"action":"project","folder":dir,"fingerprint":true}))
            .await
            .unwrap();
        req["folder"] = json!(dir);
        req["action"] = json!("worktree");
        req["confirm"] = json!(true);
        let mut lanes = Vec::new();
        for name in ["a.txt", "b.txt"] {
            let tree = inspect(&req).await.unwrap();
            let path = Path::new(field(&tree, "folder"));
            fs::write(path.join(name), "changed").unwrap();
            let mut row = inspect(&json!({"action":"project","folder":path,"fingerprint":true}))
                .await
                .unwrap();
            row["folder"] = tree["folder"].clone();
            row["files"] = json!([name]);
            lanes.push(row);
        }
        let registry = list(&dir).await.unwrap();
        for lane in &lanes {
            let path = Path::new(field(lane, "folder"));
            assert!(
                registered(path, &registry, field(&req, "head"), field(lane, "branch")).unwrap()
            );
            assert!(
                !registered(&dir, &registry, field(&req, "head"), field(lane, "branch")).unwrap()
            );
        }
        req["lanes"] = json!(lanes);
        req["lanes"][1]["files"] = json!(["a.txt"]);
        assert_eq!(integrate(&req).await.unwrap_err(), INVALID);
        req["lanes"] = json!(lanes);
        let state = integrate(&req).await.unwrap();
        for name in ["a.txt", "b.txt"] {
            assert_eq!(
                fs::read_to_string(Path::new(field(&state, "root")).join(name)).unwrap(),
                "changed"
            )
        }
        assert_eq!(fs::read_to_string(dir.join("a.txt")).unwrap(), "old");
        assert!(!dir.join("b.txt").exists());
    }
}
