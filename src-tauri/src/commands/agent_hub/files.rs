use super::*;

// What a person opens from an answer: a file or a picture the AI named, read for their own
// window. Nothing here writes, runs what it reads, or reaches another computer.
const MAX_TEXT_FILE: u64 = 2 * 1024 * 1024;

/// Names that usually hold a key or a sign-in. They are never shown in the window.
fn secret(path: &Path) -> bool {
    let lower = |part: Option<&std::ffi::OsStr>| part.map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
    let (name, ext) = (lower(path.file_name()), lower(path.extension()));
    let sample = matches!(ext.as_str(), "example" | "sample" | "template");
    name == ".env" || (name.starts_with(".env.") && !sample)
        || matches!(name.as_str(), "auth.json" | ".credentials.json" | "credentials.json" | ".npmrc" | ".netrc" | ".git-credentials" | "id_rsa" | "id_ed25519" | "cookies")
        || matches!(ext.as_str(), "pem" | "key" | "pfx" | "p12" | "kdbx" | "jks")
}
/// A share on another computer, however it is written. Opening one would sign in there.
pub(super) fn remote(raw: &str) -> bool {
    raw.starts_with("\\\\") || raw.starts_with("//") || raw.starts_with("\\/") || raw.starts_with("/\\")
}
/// The file meant by `path`: a full path on this computer, or one inside the session's folder.
/// A bare name, or the end of a path, finds the project file that ends with it.
async fn locate(req: &Value) -> Result<(PathBuf, PathBuf), String> {
    let missing = "Không tìm thấy tệp này. Tệp có thể đã đổi tên, đã xoá hoặc nằm ở thư mục khác.";
    let raw = field(req, "path").trim();
    if raw.is_empty() || raw.len() > 1000 || remote(raw) {
        return Err(missing.into());
    }
    let folder = match field(req, "folder") {
        "" => PathBuf::from(discovery::chat_folder()?.as_str().unwrap_or_default()),
        given => PathBuf::from(given),
    };
    if !folder.is_absolute() || !folder.is_dir() {
        return Err("Thư mục của phiên không còn tồn tại.".into());
    }
    let wanted = Path::new(raw);
    let mut found = if wanted.is_absolute() { wanted.to_path_buf() } else { folder.join(wanted) };
    if !wanted.is_absolute() && !found.is_file() {
        let end = raw.replace('\\', "/").trim_start_matches("./").to_lowercase();
        if let Some(hit) = projects::ending(&folder, &end).await {
            found = folder.join(hit);
        }
    }
    let path = found.canonicalize().map_err(|_| missing)?;
    // A link or a mapped drive can still lead to a share.
    let here = matches!(path.components().next(), Some(std::path::Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::VerbatimDisk(_) | std::path::Prefix::Disk(_)));
    if !here || !path.is_file() {
        return Err(missing.into());
    }
    let folder = folder.canonicalize().map_err(err)?;
    Ok((folder, path))
}
/// The lines a `--unified=0` diff adds to the file as it is now, and how many lines came and went.
fn fresh(diff: &str) -> (Vec<(u64, u64)>, u64, u64) {
    let (mut lines, mut added, mut removed) = (Vec::new(), 0, 0);
    for line in diff.lines() {
        let Some((old, new)) = line.strip_prefix("@@ -").and_then(|rest| rest.split_once(" @@")).and_then(|(spans, _)| spans.split_once(" +")) else { continue };
        let span = |text: &str| {
            let (at, count) = text.split_once(',').unwrap_or((text, "1"));
            (at.parse::<u64>().unwrap_or(0), count.parse::<u64>().unwrap_or(0))
        };
        let ((_, gone), (at, came)) = (span(old), span(new));
        removed += gone;
        added += came;
        if came > 0 { lines.push((at, at + came - 1)); }
    }
    (lines, added, removed)
}

/// A file as text, with the lines that differ from what Git has saved.
pub(super) async fn text(req: &Value) -> Answer {
    let (folder, path) = locate(req).await?;
    let shown = discovery::normal(&path);
    let inside = path.strip_prefix(&folder).ok().map(|p| p.to_string_lossy().replace('\\', "/"));
    let answer = |more: Value| {
        let mut v = json!({"path":shown,"inside":inside});
        if let (Some(all), Some(extra)) = (v.as_object_mut(), more.as_object()) { all.extend(extra.clone()); }
        Ok(v)
    };
    if secret(&path) {
        return answer(json!({"note":"Tệp này có thể chứa khoá hoặc mật khẩu nên app không mở ở đây."}));
    }
    if tokio::fs::metadata(&path).await.map_err(err)?.len() > MAX_TEXT_FILE {
        return answer(json!({"note":"Tệp lớn hơn 2 MB. Hãy mở bằng app sửa mã."}));
    }
    let bytes = tokio::fs::read(&path).await.map_err(|_| "Không đọc được tệp này.")?;
    if bytes.iter().take(8192).any(|b| *b == 0) {
        return answer(json!({"note":"Tệp này không phải dạng chữ nên app không xem trước được."}));
    }
    let text = String::from_utf8_lossy(&bytes);
    let text = text.trim_start_matches('\u{feff}');
    let (Some(parent), Some(name)) = (path.parent().map(discovery::normal), path.file_name().and_then(|n| n.to_str())) else {
        return answer(json!({"text":text}));
    };
    let parent = Path::new(&parent);
    let diff = projects::git(parent, &["diff", "--unified=0", "--no-color", "--no-ext-diff", "--no-textconv", "HEAD", "--", name]).await.unwrap_or_default();
    let (lines, added, removed) = fresh(&diff);
    // A file Git does not know yet is new from its first line to its last.
    let new = lines.is_empty() && removed == 0
        && projects::git(parent, &["ls-files", "--others", "--exclude-standard", "--", name]).await.is_ok_and(|out| !out.is_empty());
    answer(json!({"text":text,"fresh":lines,"added":added,"removed":removed,"new":new}))
}
/// A picture named in an answer, ready to be shown.
pub(super) async fn image(req: &Value) -> Answer {
    let (_, path) = locate(req).await?;
    attachments::picture(&path, "Không hiện được ảnh này.").await
}
/// Opens a file in the code editor of this computer, at the line asked for, or in Notepad.
pub(super) async fn edit(req: &Value) -> Answer {
    let (_, path) = locate(req).await?;
    let file = discovery::normal(&path);
    let line = req["line"].as_u64().filter(|n| *n > 0);
    let roots = [("LOCALAPPDATA", "Programs/"), ("ProgramFiles", "")];
    let editor = [("VS Code", "Microsoft VS Code/Code.exe"), ("Cursor", "cursor/Cursor.exe")].into_iter().find_map(|(name, exe)| {
        roots.iter().filter_map(|(key, sub)| std::env::var_os(key).map(|root| PathBuf::from(root).join(sub).join(exe)))
            .find(|p| p.is_file()).map(|p| (name, p))
    });
    let (name, mut cmd) = match editor {
        Some((name, exe)) => {
            let mut cmd = std::process::Command::new(exe);
            cmd.arg("--goto").arg(line.map_or(file.clone(), |n| format!("{file}:{n}")));
            (name, cmd)
        }
        None => {
            let root = std::env::var_os("SystemRoot").ok_or("Không tìm thấy Windows.")?;
            let mut cmd = std::process::Command::new(PathBuf::from(root).join("System32/notepad.exe"));
            cmd.arg(&file);
            ("Notepad", cmd)
        }
    };
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
        .map_err(|e| format!("Không mở được {name}: {e}"))?;
    Ok(json!(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_that_hold_keys_are_never_shown() {
        for name in [".env", ".env.local", "a/auth.json", ".credentials.json", "server.PEM", "id_rsa", ".npmrc"] {
            assert!(secret(Path::new(name)), "{name}");
        }
        for name in [".env.example", "environment.ts", "auth.ts", "keys.md", "monkey.json"] {
            assert!(!secret(Path::new(name)), "{name}");
        }
    }
    #[test]
    fn a_diff_says_which_lines_are_new() {
        let diff = "diff --git a/a.ts b/a.ts\n--- a/a.ts\n+++ b/a.ts\n@@ -1 +1,2 @@\n-x\n+y\n+z\n@@ -9,2 +10,0 @@ fn main() {\n-a\n-b\n@@ -20,0 +20 @@\n+c";
        assert_eq!(fresh(diff), (vec![(1, 2), (20, 20)], 3, 3));
        assert_eq!(fresh(""), (vec![], 0, 0));
    }
    #[tokio::test]
    async fn a_named_file_is_found_in_the_folder_and_shares_are_refused() {
        let root = std::env::temp_dir().join(format!("dnminh-view-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("src/deep")).unwrap();
        for (name, text) in [("src/deep/phi-giao.ts", "một\nhai"), (".env", "KEY=1"), ("anh.bin", "a\0b")] {
            std::fs::write(root.join(name), text).unwrap();
        }
        let ask = |path: &str| json!({"folder":root.to_str().unwrap(),"path":path});
        // By its place in the project, and by its name alone.
        for path in ["src/deep/phi-giao.ts", "src\\deep\\phi-giao.ts", "phi-giao.ts", "deep/phi-giao.ts"] {
            let got = text(&ask(path)).await.unwrap();
            assert_eq!((got["text"].as_str(), got["inside"].as_str()), (Some("một\nhai"), Some("src/deep/phi-giao.ts")), "{path}");
        }
        let hidden = text(&ask(".env")).await.unwrap();
        assert!(hidden["text"].is_null() && hidden["note"].is_string());
        assert!(text(&ask("anh.bin")).await.unwrap()["text"].is_null());
        for path in ["", "khong-co.ts", "\\\\server\\share\\a.ts", "//server/share/a.ts", "src/deep"] {
            assert!(text(&ask(path)).await.is_err(), "{path}");
        }
        // Text dressed up as a picture is not one.
        assert!(image(&ask("phi-giao.ts")).await.is_err());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
