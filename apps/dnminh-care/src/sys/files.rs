//! Known folders, file facts, and opening things in Explorer.

use super::{from_wide, ft_to_unix, long, take_pwstr, Handle, W};
use std::path::Path;
use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SHARING_VIOLATION, HWND};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

fn known(id: &GUID) -> Option<String> {
    // SAFETY: the returned string is freed by take_pwstr.
    let s = take_pwstr(unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }.ok()?);
    (!s.is_empty()).then_some(s)
}

pub fn known_by_guid(guid: &str) -> Option<String> {
    let hex: String = guid.chars().filter(char::is_ascii_hexdigit).collect();
    let v = u128::from_str_radix(&hex, 16).ok().filter(|_| hex.len() == 32)?;
    known(&GUID::from_u128(v))
}

pub fn downloads() -> Option<String> {
    known(&FOLDERID_Downloads)
}
pub fn desktop() -> Option<String> {
    known(&FOLDERID_Desktop)
}
pub fn documents() -> Option<String> {
    known(&FOLDERID_Documents)
}
/// Folders where chat apps put received files.
pub fn chat_folders() -> Vec<String> {
    let mut v = Vec::new();
    for (base, names) in
        [(documents(), &["Zalo Received Files", "ViberDownloads"][..]), (downloads(), &["Zalo Received Files", "Telegram Desktop"][..])]
    {
        let Some(base) = base else { continue };
        v.extend(names.iter().map(|n| format!(r"{base}\{n}")).filter(|p| exists(p)));
    }
    v
}
/// Name of the chat app behind such a folder.
pub fn chat_of(path: &str) -> Option<&'static str> {
    match path.trim_end_matches('\\').rsplit('\\').next()?.to_lowercase().as_str() {
        "zalo received files" => Some("Zalo"),
        "telegram desktop" => Some("Telegram"),
        "viberdownloads" => Some("Viber"),
        _ => None,
    }
}
pub fn home() -> String {
    known(&FOLDERID_Profile).unwrap_or_else(|| super::env("USERPROFILE"))
}
pub fn local() -> String {
    known(&FOLDERID_LocalAppData).unwrap_or_else(|| super::env("LOCALAPPDATA"))
}
pub fn roaming() -> String {
    known(&FOLDERID_RoamingAppData).unwrap_or_else(|| super::env("APPDATA"))
}
pub fn local_low() -> String {
    known(&FOLDERID_LocalAppDataLow).unwrap_or_default()
}
pub fn program_data() -> String {
    known(&FOLDERID_ProgramData).unwrap_or_else(|| super::env("ProgramData"))
}
/// Where programs of this user live, without administrator rights.
pub fn user_programs() -> String {
    known(&FOLDERID_UserProgramFiles).unwrap_or_else(|| format!(r"{}\Programs", local()))
}
pub fn start_menu() -> Option<String> {
    known(&FOLDERID_Programs)
}
pub fn startup_user() -> Option<String> {
    known(&FOLDERID_Startup)
}
pub fn startup_common() -> Option<String> {
    known(&FOLDERID_CommonStartup)
}

/// One directory entry.
#[derive(Clone, Debug)]
pub struct Item {
    pub name: String,
    pub attrs: u32,
    /// Reparse tag when the entry is a link or cloud file, else 0.
    pub tag: u32,
    pub size: u64,
    pub created: i64,
    pub modified: i64,
    pub accessed: i64,
}

pub const RECALL_ON_OPEN: u32 = 0x0004_0000;
pub const RECALL_ON_DATA: u32 = 0x0040_0000;

impl Item {
    pub fn is_dir(&self) -> bool {
        self.attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0
    }
    pub fn is_hidden(&self) -> bool {
        self.attrs & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0) != 0
    }
    /// Junctions, symlinks and mount points lead elsewhere; never follow them.
    pub fn is_link(&self) -> bool {
        self.attrs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 && self.tag & 0x2000_0000 != 0
    }
    /// Content lives online only; touching it would start a download.
    pub fn is_online(&self) -> bool {
        self.attrs & (RECALL_ON_DATA | RECALL_ON_OPEN | FILE_ATTRIBUTE_OFFLINE.0) != 0
    }
}

/// Calls `f` for each entry of a folder. Returns false when the folder cannot be read.
pub fn each(dir: &str, mut f: impl FnMut(Item)) -> bool {
    let mut d = WIN32_FIND_DATAW::default();
    let pattern = W::new(&format!(r"{}\*", long(dir).trim_end_matches('\\')));
    // SAFETY: the find handle is closed on every path below.
    unsafe {
        let Ok(h) = FindFirstFileExW(
            pattern.p(),
            FindExInfoBasic,
            &mut d as *mut _ as *mut _,
            FindExSearchNameMatch,
            None,
            FIND_FIRST_EX_LARGE_FETCH,
        ) else {
            return false;
        };
        loop {
            let c = &d.cFileName;
            let dots = c[0] == b'.' as u16 && (c[1] == 0 || c[1] == b'.' as u16 && c[2] == 0);
            if !dots {
                f(Item {
                    name: from_wide(c),
                    attrs: d.dwFileAttributes,
                    tag: if d.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 { d.dwReserved0 } else { 0 },
                    size: ((d.nFileSizeHigh as u64) << 32) | d.nFileSizeLow as u64,
                    created: ft_to_unix(d.ftCreationTime),
                    modified: ft_to_unix(d.ftLastWriteTime),
                    accessed: ft_to_unix(d.ftLastAccessTime),
                });
            }
            if FindNextFileW(h, &mut d).is_err() {
                break;
            }
        }
        let _ = FindClose(h);
    }
    true
}

/// May this folder be listed? None when it is not there any more.
pub fn listable(dir: &str) -> Option<bool> {
    let mut d = WIN32_FIND_DATAW::default();
    let pattern = W::new(&format!(r"{}\*", long(dir).trim_end_matches('\\')));
    // SAFETY: the find handle is closed at once.
    match unsafe {
        FindFirstFileExW(pattern.p(), FindExInfoBasic, &mut d as *mut _ as *mut _, FindExSearchNameMatch, None, FIND_FIRST_EX_FLAGS(0))
    } {
        Ok(h) => {
            // SAFETY: the handle came from the call above.
            let _ = unsafe { FindClose(h) };
            Some(true)
        }
        // An empty drive has nothing to find; a folder that is gone has no answer.
        Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Some(true),
        Err(e) if e.code() == ERROR_PATH_NOT_FOUND.to_hresult() => None,
        Err(_) => Some(false),
    }
}

pub fn list(dir: &str) -> Vec<Item> {
    let mut v = Vec::new();
    each(dir, |i| v.push(i));
    v
}

pub fn exists(path: &str) -> bool {
    // SAFETY: valid string pointer.
    unsafe { GetFileAttributesW(W::new(&long(path)).p()) != INVALID_FILE_ATTRIBUTES }
}

/// Bytes a file really occupies, for sparse and compressed files.
pub fn allocated(path: &str) -> Option<u64> {
    let mut high = 0u32;
    // SAFETY: valid pointers.
    let low = unsafe { GetCompressedFileSizeW(W::new(&long(path)).p(), Some(&mut high)) };
    // SAFETY: reads the thread's last error.
    if low == u32::MAX && unsafe { windows::Win32::Foundation::GetLastError() }.is_err() {
        return None;
    }
    Some(((high as u64) << 32) | low as u64)
}

/// Can the file be renamed right now, or does another program hold it?
pub fn is_locked(path: &str) -> bool {
    // SAFETY: handle is closed by the guard.
    let r = unsafe {
        CreateFileW(
            W::new(&long(path)).p(),
            DELETE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
    };
    match r {
        Ok(h) => {
            drop(Handle(h));
            false
        }
        Err(e) => e.code() == ERROR_SHARING_VIOLATION.to_hresult(),
    }
}

/// Renames within one drive. Never overwrites and never copies.
pub fn rename(from: &str, to: &str) -> windows::core::Result<()> {
    // SAFETY: valid string pointers.
    unsafe { MoveFileExW(W::new(&long(from)).p(), W::new(&long(to)).p(), MOVE_FILE_FLAGS(0)) }
}

/// The page a download was started from and the server that sent it, read from the mark
/// browsers leave on files. The second is empty when it is the same site or unknown.
pub fn origins(path: &str) -> (String, String) {
    let Ok(b) = std::fs::read(format!("{}:Zone.Identifier", long(path))) else { return Default::default() };
    parse_origins(&String::from_utf8_lossy(&b[..b.len().min(8192)]))
}

pub fn parse_origins(text: &str) -> (String, String) {
    let host = |key: &str| {
        text.lines().find_map(|l| l.trim().strip_prefix(key)).and_then(|u| {
            let rest = u.split_once("://")?.1;
            let h = rest.split(['/', '?', '#']).next()?.rsplit('@').next()?.split(':').next()?;
            let h = h.trim().trim_matches('\0').trim_start_matches("www.").to_lowercase();
            (h.contains('.') && h.len() <= 80).then_some(h)
        })
    };
    // The page is more telling than the server that hosts the bytes; both may name the work.
    match (host("ReferrerUrl="), host("HostUrl=")) {
        (Some(page), Some(server)) if page != server => (page, server),
        (Some(page), _) => (page, String::new()),
        (None, server) => (server.unwrap_or_default(), String::new()),
    }
}

/// Site a download came from.
pub fn parse_origin(text: &str) -> String {
    parse_origins(text).0
}

#[derive(Default, Clone, Debug)]
pub struct Version {
    pub description: String,
    pub company: String,
    pub product: String,
}

pub fn version(path: &str) -> Version {
    let mut v = Version::default();
    let w = W::new(path);
    // SAFETY: buffer has the size Windows asked for; pointers returned point into it.
    unsafe {
        let n = GetFileVersionInfoSizeW(w.p(), None);
        if n == 0 || n > 4 << 20 {
            return v;
        }
        let mut b = vec![0u8; n as usize];
        if GetFileVersionInfoW(w.p(), None, n, b.as_mut_ptr() as *mut _).is_err() {
            return v;
        }
        let query = |key: &str| -> Option<(*const u16, usize)> {
            let (mut p, mut len) = (std::ptr::null_mut(), 0u32);
            VerQueryValueW(b.as_ptr() as *const _, W::new(key).p(), &mut p, &mut len)
                .as_bool()
                .then_some((p as *const u16, len as usize))
                .filter(|x| !x.0.is_null() && x.1 > 0)
        };
        let mut langs: Vec<(u16, u16)> = Vec::new();
        if let Some((p, len)) = query(r"\VarFileInfo\Translation") {
            // Length is in bytes here: pairs of language and code page.
            for k in 0..(len / 4).min(8) {
                langs.push((p.add(k * 2).read_unaligned(), p.add(k * 2 + 1).read_unaligned()));
            }
        }
        langs.extend([(0x0409, 0x04B0), (0x0409, 0x04E4), (0, 0x04B0)]);
        let text = |name: &str| -> String {
            langs
                .iter()
                .find_map(|(l, c)| {
                    let (p, len) = query(&format!(r"\StringFileInfo\{l:04x}{c:04x}\{name}"))?;
                    let s = from_wide(std::slice::from_raw_parts(p, len)).trim().to_owned();
                    (!s.is_empty()).then_some(s)
                })
                .unwrap_or_default()
        };
        v.description = text("FileDescription");
        v.company = text("CompanyName");
        v.product = text("ProductName");
    }
    v
}

/// Opens a folder, file, link or settings page.
pub fn open(target: &str) -> bool {
    // SAFETY: valid string pointers.
    let r = unsafe { ShellExecuteW(None, windows::core::w!("open"), W::new(target).p(), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    r.0 as isize > 32
}

/// Shows a file selected in its folder.
pub fn reveal(path: &str) {
    let p = Path::new(path);
    if p.is_dir() {
        open(path);
        return;
    }
    let near = |from: &Path| from.ancestors().skip(1).find(|d| d.is_dir()).and_then(Path::to_str).is_some_and(open);
    if !p.exists() {
        // Gone since it was listed: the nearest folder that is still there.
        near(p);
        return;
    }
    // SAFETY: the item list is freed after use; the strings outlive the calls.
    unsafe {
        let mut id = std::ptr::null_mut();
        if SHParseDisplayName(W::new(path).p(), None, &mut id, 0, None).is_ok() {
            let shown = SHOpenFolderAndSelectItems(id, None, 0).is_ok();
            windows::Win32::System::Com::CoTaskMemFree(Some(id as *const _));
            if shown {
                return;
            }
        }
        // Explorer can do the same when asked by name; failing that, the folder alone.
        let ask = W::new(&format!("/select,\"{path}\""));
        let r = ShellExecuteW(None, windows::core::w!("open"), windows::core::w!("explorer.exe"), ask.p(), PCWSTR::null(), SW_SHOWNORMAL);
        if r.0 as isize <= 32 {
            near(p);
        }
    }
}

/// Lets the user choose a folder.
pub fn pick_folder(owner: HWND) -> Option<String> {
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    // SAFETY: COM is initialised on the UI thread.
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST).ok()?;
        d.Show(Some(owner)).ok()?;
        let s = take_pwstr(d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?);
        (!s.is_empty()).then_some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_prefers_the_page() {
        let t = "[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=https://www.figma.com/file/1\r\nHostUrl=https://s3.amazonaws.com/x?y\r\n";
        assert_eq!(parse_origin(t), "figma.com");
        assert_eq!(parse_origin("[ZoneTransfer]\nZoneId=3\nHostUrl=https://user:pw@Drive.Google.com:443/a"), "drive.google.com");
        assert_eq!(parse_origin("[ZoneTransfer]\nZoneId=3\nHostUrl=about:internet"), "");
        assert_eq!(parse_origin(""), "");
        // Both are kept when they differ: one may be a site the rules know.
        assert_eq!(parse_origins(t), ("figma.com".to_owned(), "s3.amazonaws.com".to_owned()));
        let github =
            "[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=https://github.com/a/b\r\nHostUrl=https://codeload.github.com/a/b/zip/main\r\n";
        assert_eq!(parse_origins(github), ("github.com".to_owned(), "codeload.github.com".to_owned()));
        assert_eq!(
            parse_origins("HostUrl=https://chatgpt.com/x\nReferrerUrl=https://chatgpt.com/"),
            ("chatgpt.com".to_owned(), String::new())
        );
    }
}
