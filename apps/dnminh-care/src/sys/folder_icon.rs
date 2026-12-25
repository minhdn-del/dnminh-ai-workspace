//! Gives a folder its coloured icon the way Explorer expects it, and takes it away again.
//!
//! The icon lies hidden inside the folder itself, with a `desktop.ini` that points at it by its
//! bare name. The folder keeps its colour when it is moved, and when this app is gone.

use super::{files, long, W};
use windows::Win32::Storage::FileSystem::{
    GetFileAttributesW, SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_SYSTEM,
    FILE_FLAGS_AND_ATTRIBUTES, INVALID_FILE_ATTRIBUTES,
};
use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_UPDATEDIR, SHCNE_UPDATEITEM, SHCNF_PATHW};

pub const ICON: &str = ".care-folder.ico";
const INI: &str = "desktop.ini";
/// Section that marks a `desktop.ini` as written by this app.
const OURS: &str = "[DNMINH Care]";

fn at(dir: &str, name: &str) -> String {
    format!(r"{}\{name}", dir.trim_end_matches('\\'))
}

fn attributes(path: &str, change: impl Fn(u32) -> u32) -> bool {
    let w = W::new(&long(path));
    // SAFETY: valid string pointer for both calls.
    unsafe {
        let now = GetFileAttributesW(w.p());
        now != INVALID_FILE_ATTRIBUTES && SetFileAttributesW(w.p(), FILE_FLAGS_AND_ATTRIBUTES(change(now))).is_ok()
    }
}

fn tell_explorer(dir: &str) {
    let w = W::new(dir);
    // SAFETY: the string outlives both calls.
    unsafe {
        SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(w.p().0 as *const _), None);
        SHChangeNotify(SHCNE_UPDATEDIR, SHCNF_PATHW, Some(w.p().0 as *const _), None);
    }
}

/// Files that say how a folder looks, not what it holds.
pub fn is_mark(name: &str) -> bool {
    name.eq_ignore_ascii_case(INI) || name.eq_ignore_ascii_case(ICON) || name.eq_ignore_ascii_case("thumbs.db")
}

/// Does the folder hold nothing but such files, or nothing at all?
pub fn is_bare(dir: &str) -> bool {
    let mut bare = true;
    files::each(dir, |i| bare &= !i.is_dir() && is_mark(&i.name)) && bare
}

/// Was the folder's look set by this app?
pub fn is_ours(dir: &str) -> bool {
    std::fs::read(long(&at(dir, INI))).is_ok_and(|b| b.len() < 4096 && String::from_utf8_lossy(&b).contains(OURS))
}

/// Gives the folder this icon. A folder that already has a look of its own keeps it.
pub fn set(dir: &str, ico: &[u8]) -> bool {
    let (ini, icon) = (at(dir, INI), at(dir, ICON));
    if files::exists(&ini) || files::exists(&icon) {
        return false;
    }
    let text = format!("[.ShellClassInfo]\r\nIconResource={ICON},0\r\n{OURS}\r\nIcon=1\r\n");
    let hide = |p: &str| attributes(p, |a| a | FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0);
    let done = std::fs::write(long(&icon), ico).is_ok() && hide(&icon) && std::fs::write(long(&ini), text).is_ok() && hide(&ini)
        // Explorer only reads desktop.ini in folders marked this way.
        && attributes(dir, |a| a | FILE_ATTRIBUTE_READONLY.0);
    if !done {
        let _ = std::fs::remove_file(long(&ini));
        let _ = std::fs::remove_file(long(&icon));
        return false;
    }
    tell_explorer(dir);
    true
}

/// Takes the icon away again, if this app put it there.
pub fn clear(dir: &str) -> bool {
    if !is_ours(dir) {
        return false;
    }
    let gone = [INI, ICON].iter().all(|n| {
        let p = at(dir, n);
        !files::exists(&p) || (attributes(&p, |a| a & !FILE_ATTRIBUTE_READONLY.0) && std::fs::remove_file(long(&p)).is_ok())
    });
    attributes(dir, |a| a & !FILE_ATTRIBUTE_READONLY.0);
    tell_explorer(dir);
    gone
}
