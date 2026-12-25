//! Paths that something on this computer starts or points at: a running program, a shortcut,
//! what starts with Windows, a task, a service, a pin on the Dock.
//!
//! Tidying must never move such a thing, nor a folder that holds one: the shortcut, the pin or
//! the task would lead nowhere afterwards. The paths are gathered once before a plan is made;
//! this file only keeps them and answers whether an item is, or contains, one of them.

/// A set of paths in one spelling: lower case, backslashes, no quotes, no trailing separator.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InUse {
    paths: Vec<String>,
    sorted: bool,
}

/// One spelling for a path: case, the direction of the separators, quotes, the long-path prefix
/// and a trailing separator do not tell two paths apart.
pub fn normal(path: &str) -> String {
    let p = path.trim().trim_matches('"').trim().replace('/', "\\").to_lowercase();
    let p = p.strip_prefix(r"\\?\").or_else(|| p.strip_prefix(r"\??\")).unwrap_or(&p);
    // "c:\" is a drive and keeps its separator; everything else loses it.
    let cut = p.trim_end_matches('\\');
    if cut.len() == 2 && cut.ends_with(':') {
        format!(r"{cut}\")
    } else {
        cut.to_owned()
    }
}

/// Does this begin like a path on a drive, "c:\" or "c:/"?
fn starts_drive(b: &[u8]) -> bool {
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

/// Does the last part of this path look like a file with an extension?
fn names_a_file(path: &str) -> bool {
    let last = path.rsplit(['\\', '/']).next().unwrap_or(path);
    last.rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && (1..=5).contains(&ext.len()) && ext.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// Every path named in a command line: the program and whatever its arguments point at.
///
/// Inside quotes a path ends at the closing quote. Without quotes nobody can tell where a path
/// with spaces ends, so the whole rest counts (it still shows which folder is meant), and so
/// does every shorter piece that ends in a file name before a space or a comma.
pub fn paths_in(command: &str) -> Vec<String> {
    let b = command.as_bytes();
    let mut out = Vec::new();
    let mut quoted = false;
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'"' {
            quoted = !quoted;
            i += 1;
            continue;
        }
        let begins = starts_drive(&b[i..]) && (i == 0 || !b[i - 1].is_ascii_alphanumeric());
        if !begins {
            i += 1;
            continue;
        }
        let rest = &command[i..];
        if quoted {
            let end = rest.find('"').unwrap_or(rest.len());
            out.push(rest[..end].to_owned());
            i += end;
            continue;
        }
        // Up to the next quote, or the next path that clearly begins anew.
        let mut end = rest.find('"').unwrap_or(rest.len());
        let bytes = rest.as_bytes();
        for k in 3..end {
            if matches!(bytes[k - 1], b' ' | b',' | b';' | b'=') && starts_drive(&bytes[k..]) {
                end = k;
                break;
            }
        }
        let piece = rest[..end].trim_end_matches([' ', ',', ';', '=']);
        for (k, c) in piece.char_indices() {
            if matches!(c, ' ' | ',') && names_a_file(&piece[..k]) {
                out.push(piece[..k].to_owned());
            }
        }
        out.push(piece.to_owned());
        i += end.max(1);
    }
    out
}

impl InUse {
    pub fn new() -> InUse {
        InUse::default()
    }

    /// A path as it is: a program file, the target of a shortcut, a working folder.
    pub fn add_path(&mut self, path: &str) {
        let p = normal(path);
        // Only full paths on a drive can be matched against what lies in a folder.
        if starts_drive(p.as_bytes()) && p.len() > 3 {
            self.paths.push(p);
            self.sorted = false;
        }
    }

    /// A command line, or arguments: every path in it counts.
    pub fn add_command(&mut self, command: &str) {
        for p in paths_in(command) {
            self.add_path(&p);
        }
    }

    /// Call once after the last path was added.
    pub fn seal(&mut self) {
        self.paths.sort();
        self.paths.dedup();
        self.sorted = true;
    }

    pub fn len(&self) -> usize {
        self.paths.len()
    }

    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    /// Is this file or folder one of the paths, or does it hold one? A neighbour whose name
    /// merely begins the same way ("App1" beside "App10") does not count.
    pub fn holds(&self, item: &str) -> bool {
        let n = normal(item);
        if n.is_empty() {
            return false;
        }
        let below = if n.ends_with('\\') { n.clone() } else { format!(r"{n}\") };
        if !self.sorted {
            return self.paths.iter().any(|p| *p == n || p.starts_with(&below));
        }
        if self.paths.binary_search(&n).is_ok() {
            return true;
        }
        let at = self.paths.partition_point(|p| p.as_str() < below.as_str());
        self.paths.get(at).is_some_and(|p| p.starts_with(&below))
    }
}

/// Paths in one line of the Dock's list of pinned apps: fields are separated by tabs, and any
/// field that is a full path counts.
pub fn pins(text: &str) -> Vec<String> {
    text.lines()
        .flat_map(|l| l.split('\t'))
        .map(str::trim)
        .filter(|f| starts_drive(f.trim_matches('"').as_bytes()))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(paths: &[&str]) -> InUse {
        let mut u = InUse::new();
        for p in paths {
            u.add_path(p);
        }
        u.seal();
        u
    }

    #[test]
    fn an_item_that_is_or_holds_a_path_counts() {
        let u = set(&[r"D:\Tai ve\Cong cu A\tool.exe", r"D:\Tai ve\ghi chu.pdf", r"D:\Tai ve\Bo B\bin\run.cmd"]);
        // The file itself, the folder that holds it, and any folder further up.
        assert!(u.holds(r"D:\Tai ve\Cong cu A\tool.exe"));
        assert!(u.holds(r"D:\Tai ve\Cong cu A"));
        assert!(u.holds(r"D:\Tai ve\Bo B"));
        assert!(u.holds(r"D:\Tai ve\Bo B\bin"));
        assert!(u.holds(r"D:\Tai ve"));
        assert!(u.holds(r"D:\Tai ve\ghi chu.pdf"));
        // What merely lies beside it, or inside the same folder, does not.
        assert!(!u.holds(r"D:\Tai ve\Cong cu A\readme.txt"));
        assert!(!u.holds(r"D:\Tai ve\khac.pdf"));
        assert!(!u.holds(r"D:\Tai ve\ghi chu.pdf.bak"));
        assert!(!u.holds(r"E:\Tai ve\Cong cu A"));
        assert!(!u.holds(""));
        assert!(!InUse::new().holds(r"D:\Tai ve"));
    }

    #[test]
    fn case_and_separators_do_not_matter() {
        let u = set(&[r"d:/tai ve/CONG CU A/Tool.EXE"]);
        assert!(u.holds(r"D:\Tai ve\Cong cu A"));
        assert!(u.holds(r"D:\TAI VE\cong cu a\TOOL.exe"));
        assert!(u.holds("D:/Tai ve/Cong cu A/"));
        assert!(u.holds(r"\\?\D:\Tai ve\Cong cu A"));
        assert!(u.holds(r#""D:\Tai ve\Cong cu A""#));
        // Vietnamese letters fold too.
        let u = set(&[r"D:\Tải về\Ứng Dụng Đỏ\chạy.exe"]);
        assert!(u.holds(r"d:\tải về\ứng dụng đỏ"));
        assert_eq!(normal(r"C:\"), r"c:\");
        assert_eq!(normal(r#" "C:\A\B\" "#), r"c:\a\b");
    }

    #[test]
    fn names_that_only_begin_alike_are_not_mixed_up() {
        let u = set(&[r"D:\Tai ve\App10\app.exe", r"D:\Tai ve\Bao cao 2.xlsx", r"D:\Tai ve\Kho\data"]);
        assert!(u.holds(r"D:\Tai ve\App10"));
        assert!(!u.holds(r"D:\Tai ve\App1"));
        assert!(!u.holds(r"D:\Tai ve\App"));
        assert!(!u.holds(r"D:\Tai ve\App100"));
        assert!(!u.holds(r"D:\Tai ve\App10.old"));
        assert!(!u.holds(r"D:\Tai ve\App10 ban sao"));
        assert!(!u.holds(r"D:\Tai ve\Bao cao 2"));
        assert!(!u.holds(r"D:\Tai ve\Bao cao 2.xlsx.tmp"));
        assert!(!u.holds(r"D:\Tai ve\Kho\dat"));
        // Sorted or not, the answer is the same: names with a space or a dot sort before the separator.
        let mut loose = InUse::new();
        for p in [r"D:\Tai ve\App10 ban sao\x.exe", r"D:\Tai ve\App10.old\y.exe", r"D:\Tai ve\App10\app.exe", r"D:\Tai ve\App1\z.exe"] {
            loose.add_path(p);
        }
        let mut sealed = loose.clone();
        sealed.seal();
        for item in
            [r"D:\Tai ve\App10", r"D:\Tai ve\App1", r"D:\Tai ve\App", r"D:\Tai ve\App10 ban sao", r"D:\Tai ve\App10.old", r"D:\Tai ve\App2"]
        {
            assert_eq!(loose.holds(item), sealed.holds(item), "{item}");
        }
        assert!(sealed.holds(r"D:\Tai ve\App1") && !sealed.holds(r"D:\Tai ve\App") && !sealed.holds(r"D:\Tai ve\App2"));
    }

    #[test]
    fn command_lines_give_up_their_paths() {
        // Quoted program with arguments.
        assert_eq!(paths_in(r#""D:\Tai ve\Cong cu A\tool.exe" --tray --port 80"#), [r"D:\Tai ve\Cong cu A\tool.exe"]);
        // A path among the arguments counts as well.
        assert_eq!(
            paths_in(r#""C:\Trinh thong dich\run.exe" "D:\Tai ve\Kich ban\viec.py" -q"#),
            [r"C:\Trinh thong dich\run.exe", r"D:\Tai ve\Kich ban\viec.py"]
        );
        // Without quotes: the program, and the whole rest as a hint at the folder.
        let p = paths_in(r"D:\Tai ve\Cong cu A\tool.exe /tray");
        assert!(p.contains(&r"D:\Tai ve\Cong cu A\tool.exe".to_owned()));
        // A library and its entry point, as rundll32 takes them.
        let p = paths_in(r"rundll32.exe D:\Tai ve\Bo B\lib.dll,Start now");
        assert!(p.contains(&r"D:\Tai ve\Bo B\lib.dll".to_owned()), "{p:?}");
        // Two paths without quotes.
        let p = paths_in(r"D:\A\run.exe D:\Tai ve\Kho\data.db");
        assert!(p.contains(&r"D:\A\run.exe".to_owned()) && p.contains(&r"D:\Tai ve\Kho\data.db".to_owned()), "{p:?}");
        // A switch that carries a path.
        assert_eq!(paths_in(r#"tool.exe --config="D:\Tai ve\Cau hinh\a.ini""#), [r"D:\Tai ve\Cau hinh\a.ini"]);
        let p = paths_in(r"tool.exe --dir=D:\Tai ve\Kho");
        assert_eq!(p, [r"D:\Tai ve\Kho"]);
        // The way services name a program.
        assert_eq!(paths_in(r"\??\D:\Tai ve\Dich vu\svc.exe"), [r"D:\Tai ve\Dich vu\svc.exe"]);
        // Nothing that is not a path on a drive.
        assert!(paths_in("").is_empty());
        assert!(paths_in(r"system32\drivers\x.sys").is_empty());
        assert!(paths_in(r"\\may-chu\chia se\a.exe").is_empty());
        assert!(paths_in("http://vi-du.test/a").is_empty());
        assert!(paths_in("--speed=1:2").is_empty());
    }

    #[test]
    fn paths_from_command_lines_protect_the_right_items() {
        let mut u = InUse::new();
        u.add_command(r#""D:\Tai ve\Cong cu A\tool.exe" --tray"#);
        u.add_command(r"D:\Tai ve\Bo C co cach\chay.exe /min");
        u.add_command(r"rundll32.exe D:\Tai ve\Bo B\lib.dll,Start");
        u.add_command(r#"py.exe "D:\Tai ve\Kich ban\viec.py""#);
        u.seal();
        for item in [
            r"D:\Tai ve\Cong cu A",
            r"D:\Tai ve\Bo C co cach",
            r"D:\Tai ve\Bo C co cach\chay.exe",
            r"D:\Tai ve\Bo B",
            r"D:\Tai ve\Kich ban\viec.py",
        ] {
            assert!(u.holds(item), "{item}");
        }
        // The space inside an unquoted path does not make "Bo" a protected name.
        for item in [
            r"D:\Tai ve\Bo",
            r"D:\Tai ve\Bo C",
            r"D:\Tai ve\Cong cu",
            r"D:\Tai ve\Kich ban\khac.py",
            r"D:\Tai ve\Cong cu A\tool.exe --tray",
        ] {
            assert!(!u.holds(item), "{item}");
        }
    }

    #[test]
    fn only_full_paths_are_kept() {
        let mut u = InUse::new();
        for p in ["", "tool.exe", r"C:\", "C:", r"..\a\b.exe", r"\\may-chu\chia se\a.exe", "shell:AppsFolder\\x"] {
            u.add_path(p);
        }
        u.seal();
        assert!(u.is_empty());
        u.add_path(r"C:\a.exe");
        u.add_path(r"c:\A.EXE");
        u.seal();
        assert_eq!(u.len(), 1);
    }

    #[test]
    fn the_dock_s_pins_are_read_field_by_field() {
        let text = "Cong cu A\tD:\\Tai ve\\Cong cu A\\tool.exe\t--tray\t0\nTrinh duyet\tC:\\Chuong trinh\\tb.exe\n\nghi chu khong co duong dan\n\"E:\\Co ngoac\\x.exe\"\t1\n";
        assert_eq!(pins(text), [r"D:\Tai ve\Cong cu A\tool.exe", r"C:\Chuong trinh\tb.exe", "\"E:\\Co ngoac\\x.exe\""]);
        let mut u = InUse::new();
        for p in pins(text) {
            u.add_path(&p);
        }
        u.seal();
        assert!(u.holds(r"D:\Tai ve\Cong cu A") && u.holds(r"E:\Co ngoac"));
    }
}
