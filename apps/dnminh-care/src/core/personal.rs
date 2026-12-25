//! Which large files are the user's own to delete, and which of several copies stays.

use super::category::{is_partial, Category};
use super::organize::strip_copy_mark;
use super::places::{self, Advice};
use super::text::split_ext;

/// Even pinned local copies in a sync folder can propagate a deletion to other devices.
pub fn sync_folder(name: &str) -> bool {
    if name.len() < 7 {
        return false;
    }
    let n = name.to_ascii_lowercase();
    matches!(
        n.as_str(),
        "onedrive" | "google drive" | "googledrive" | "my drive" | "icloud drive" | "iclouddrive" | "icloud photos" | "dropbox"
    ) || n.starts_with("onedrive - ")
        || n.starts_with("google drive (")
        || n.ends_with(" - google drive")
}

pub fn in_scope(path: &str, drives: &[char], selected: Option<char>) -> bool {
    let Some((root, rel)) = path.split_once(r":\") else {
        return false;
    };
    let Some(letter) = root.chars().next().filter(|_| root.len() == 1) else {
        return false;
    };
    drives.contains(&letter) && selected.is_none_or(|d| d == letter) && !rel.split('\\').any(|s| sync_folder(s) || matches!(s, "." | ".."))
}

/// Folders whose files belong to programs, however large and familiar they look.
const PROGRAMS: &[&str] = &[
    "appdata",
    "program files",
    "program files (x86)",
    "programdata",
    "windows",
    "windows.old",
    "windowsapps",
    "recovery",
    "system volume information",
    "msocache",
    "perflogs",
    "steamapps",
    "steamlibrary",
    "epic games",
    "riot games",
    "xboxgames",
    "garena",
    "games",
    "game",
    "node_modules",
    "docker",
    "wsl",
    "onedrivetemp",
];

/// Large things people make or download that have no category of their own.
const LOOSE: &[&str] = &[
    "vmdk",
    "vhd",
    "vhdx",
    "vdi",
    "ova",
    "ovf",
    "qcow2",
    "bak",
    "tib",
    "tibx",
    "gho",
    "wim",
    "esd",
    "dmp",
    "sql",
    "csv",
    "log",
    "json",
    "xml",
    "parquet",
    "pst",
    "nbk",
    "ipsw",
    "gguf",
    "safetensors",
    "ckpt",
    "pt",
    "onnx",
    "h5",
    "pcap",
    "etl",
    "whl",
];

/// Folders that programs and drivers put right at the top of a drive.
const TOP: &[&str] = &[
    "acer",
    "adobetemp",
    "amd",
    "anaconda3",
    "android",
    "asus",
    "autodesk",
    "cygwin64",
    "dell",
    "drivers",
    "esupport",
    "ghcup",
    "hostedtoolcache",
    "hp",
    "inetpub",
    "intel",
    "julia",
    "laragon",
    "lenovo",
    "mingw32",
    "mingw64",
    "miniconda",
    "miniconda3",
    "msi",
    "msys64",
    "nvidia",
    "oem",
    "onedrivetemp",
    "rtools45",
    "strawberry",
    "swsetup",
    "vcpkg",
    "wamp64",
    "xampp",
];

fn is_top_program(path: &str) -> bool {
    path.split('\\').filter(|p| !p.is_empty()).nth(1).is_some_and(|p| TOP.contains(&p) || p.starts_with("python"))
}

fn is_program_folder(name: &str) -> bool {
    PROGRAMS.contains(&name) || name.starts_with(['.', '$'])
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Owner {
    User,
    App,
    /// Comes back on its own after cleaning.
    Cache,
    Windows,
}

pub fn owner(path: &str) -> Owner {
    match places::describe(path).advice {
        Advice::Cache => return Owner::Cache,
        Advice::Windows => return Owner::Windows,
        Advice::Disk | Advice::Mixed => return Owner::App,
        Advice::Look => {}
    }
    let low = path.to_lowercase();
    let mut parts = low.split('\\').skip(1).filter(|p| !p.is_empty()).peekable();
    if parts.peek().is_some_and(|p| {
        matches!(*p, "windows" | "windows.old" | "recovery" | "perflogs" | "system volume information") || p.starts_with('$')
    }) {
        return Owner::Windows;
    }
    if parts.any(is_program_folder) || is_top_program(&low) {
        Owner::App
    } else {
        Owner::User
    }
}

/// May this file be offered for removal at all? Parts of programs never are.
pub fn is_users(path: &str) -> bool {
    let low = path.to_lowercase();
    let mut parts: Vec<&str> = low.split('\\').collect();
    let (_, ext) = split_ext(parts.pop().unwrap_or(""));
    if parts.iter().skip(1).any(|p| is_program_folder(p)) || !parts.is_empty() && is_top_program(&parts.join("\\")) {
        return false;
    }
    match Category::of(&ext, u64::MAX) {
        Category::Data | Category::Other => is_partial(&ext) || LOOSE.contains(&ext.as_str()),
        _ => true,
    }
}

/// Is a second copy of this file surely one too many?
pub fn is_copy_waste(path: &str, home: &str) -> bool {
    if !is_users(path) {
        return false;
    }
    let (low, home) = (path.to_lowercase(), home.trim_end_matches('\\').to_lowercase());
    let inside = low.starts_with(&format!(r"{home}\"));
    // On the system drive only the user's own folder counts.
    if !inside && low.chars().next() == home.chars().next() {
        return false;
    }
    let (_, ext) = split_ext(low.rsplit('\\').next().unwrap_or(""));
    match Category::of(&ext, u64::MAX) {
        // A program elsewhere may well need its own copy.
        Category::Software => inside || matches!(ext.as_str(), "iso" | "img" | "dmg" | "apk"),
        Category::Data | Category::Other => false,
        _ => true,
    }
}

/// How much a place looks like somewhere a file merely passed through; the lowest stays.
fn passing(path: &str) -> (u32, bool, usize, usize) {
    let low = path.to_lowercase();
    let mut n = 0;
    for (word, cost) in [(r"\temp\", 6), (r"\downloads\", 4), (r"\telegram desktop\", 2), (r"\zalo received files\", 2), (r"\desktop\", 1)]
    {
        if low.contains(word) {
            n += cost;
        }
    }
    let name = path.rsplit('\\').next().unwrap_or(path);
    (n, strip_copy_mark(split_ext(name).0).1, name.chars().count(), path.len())
}

/// Index of the copy that stays: filed away rather than just downloaded, with the cleaner name.
pub fn keeper(paths: &[&str]) -> usize {
    (0..paths.len()).min_by_key(|&i| (passing(paths[i]), paths[i])).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    const HOME: &str = r"C:\Users\Minh";

    #[test]
    fn scope_excludes_virtual_and_synced_files() {
        let drives = ['C', 'D'];
        for path in [
            r"G:\My Drive\clip.mp4",
            r"H:\file.zip",
            r"D:\iCloudDrive\a.mp4",
            r"C:\Users\An\OneDrive - Org\b.zip",
            r"D:\Google Drive\a.mp4",
        ] {
            assert!(!in_scope(path, &drives, None), "{path}");
        }
        assert!(in_scope(r"D:\Video\clip.mp4", &drives, None));
        assert!(!in_scope(r"D:\Video\clip.mp4", &drives, Some('C')));
        assert!(in_scope(r"D:\Video\clip.mp4", &drives, Some('D')));
    }

    #[test]
    fn parts_of_programs_are_never_offered() {
        let yes = [
            r"C:\Users\Minh\Downloads\phim.mkv",
            r"C:\Users\Minh\Downloads\ubuntu.iso.crdownload",
            r"C:\Users\Minh\Documents\Zalo Received Files\hop dong.pdf",
            r"D:\Phim\phim.mkv",
            r"D:\May ao\ubuntu.vmdk",
            r"D:\Sao luu\may cu.tib",
            r"C:\Phan mem\Office.iso",
            r"D:\Du an\nha pho.psd",
        ];
        let no = [
            r"C:\pagefile.sys",
            r"C:\Recovery\WindowsRE\Winre.wim",
            r"C:\Julia\lib\julia\sys.dll",
            r"C:\ghcup\lib\libHSghc-9.14.2.a",
            r"C:\ProgramData\Microsoft\VisualStudio\Packages\x\payload.vsix",
            r"C:\Users\Minh\AppData\Local\CapCut\cache\a.mp4",
            r"C:\Users\Minh\.rustup\toolchains\stable\bin\rustc_driver.dll",
            r"C:\$WINDOWS.~BT\Sources\install.esd",
            r"C:\Program Files\Adobe\a.pdf",
            r"D:\SteamLibrary\steamapps\common\x\intro.mp4",
            r"D:\Foo\data\pak01.vpk",
            r"D:\Code\web\node_modules\x\demo.mp4",
            r"D:\Code\.git\lfs\a.zip",
        ];
        for p in yes {
            assert!(is_users(p), "{p}");
        }
        for p in no {
            assert!(!is_users(p), "{p}");
        }
    }

    #[test]
    fn everything_belongs_to_someone() {
        assert_eq!(owner(r"C:\Users\Minh\Downloads"), Owner::User);
        assert_eq!(owner(r"D:\Phim"), Owner::User);
        assert_eq!(owner(r"C:\Program Files\Adobe"), Owner::App);
        assert_eq!(owner(r"C:\Users\Minh\AppData\Local\CapCut"), Owner::App);
        assert_eq!(owner(r"C:\Users\Minh\.vscode"), Owner::App);
        assert_eq!(owner(r"C:\Intel"), Owner::App);
        assert_eq!(owner(r"D:\xampp\mysql"), Owner::App);
        assert_eq!(owner(r"D:\Sao luu\Dell"), Owner::User);
        assert!(!is_users(r"C:\Drivers\audio.zip") && is_users(r"D:\Sao luu\Dell\may cu.zip"));
        assert_eq!(owner(r"C:\Users\Minh\AppData\Local\Google\Chrome\User Data"), Owner::App);
        assert_eq!(owner(r"C:\Users\Minh\AppData\Local\Temp"), Owner::Cache);
        assert_eq!(owner(r"C:\hiberfil.sys"), Owner::Windows);
        assert_eq!(owner(r"C:\Windows\Fonts"), Owner::Windows);
        assert_eq!(owner(r"C:\"), Owner::User);
    }

    #[test]
    fn copies_count_only_where_they_are_surely_waste() {
        for p in [r"C:\Users\Minh\Downloads\ChromeSetup.exe", r"D:\Phim\phim.mkv", r"D:\Bo cai\Win11.iso"] {
            assert!(is_copy_waste(p, HOME), "{p}");
        }
        for p in [r"C:\Setup\driver.exe", r"C:\Other\phim.mkv", r"D:\Foo\foo.exe", r"D:\May ao\disk.vmdk", r"D:\Games\a.mp4"] {
            assert!(!is_copy_waste(p, HOME), "{p}");
        }
    }

    #[test]
    fn the_copy_that_was_filed_away_stays() {
        let v = [r"C:\Users\Minh\Downloads\phim.mkv", r"D:\Phim\phim.mkv", r"C:\Users\Minh\Desktop\phim.mkv"];
        assert_eq!(keeper(&v), 1);
        assert_eq!(keeper(&[r"C:\Users\Minh\Downloads\bao cao (1).zip", r"C:\Users\Minh\Downloads\bao cao.zip"]), 1);
        assert_eq!(keeper(&[r"D:\A\x - Copy.iso", r"D:\A\x.iso", r"D:\A\x (2).iso"]), 1);
        assert_eq!(keeper(&[r"D:\b\same.iso", r"D:\a\same.iso"]), 1);
    }
}
