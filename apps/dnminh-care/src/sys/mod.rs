//! Everything that talks to Windows.

pub mod audio;
pub mod battery;
pub mod browsers;
pub mod desktop;
pub mod disk;
pub mod dock;
pub mod elevate;
pub mod files;
pub mod folder_icon;
pub mod icons;
pub mod in_use;
pub mod installed;
pub mod junk;
pub mod memory;
pub mod mft;
pub mod organizer;
pub mod process;
pub mod recycle;
pub mod reg;
pub mod sensors;
pub mod startup;
pub mod twins;
pub mod usage;

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};

/// NUL-terminated UTF-16.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Reads UTF-16 up to the first NUL.
pub fn from_wide(b: &[u16]) -> String {
    let n = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    String::from_utf16_lossy(&b[..n])
}

/// Copies and frees a string that the shell allocated.
pub fn take_pwstr(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: the shell returns a valid NUL-terminated string owned by the caller.
    unsafe {
        let s = p.to_string().unwrap_or_default();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

/// A wide string that lives long enough for one call.
pub struct W(Vec<u16>);
impl W {
    pub fn new(s: &str) -> W {
        W(wide(s))
    }
    pub fn p(&self) -> PCWSTR {
        PCWSTR(self.0.as_ptr())
    }
}

/// Closes the handle when dropped.
pub struct Handle(pub HANDLE);
impl Handle {
    pub fn ok(h: windows::core::Result<HANDLE>) -> Option<Handle> {
        h.ok().filter(|h| !h.is_invalid()).map(Handle)
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: we own the handle.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
// SAFETY: kernel handles may be used from any thread.
unsafe impl Send for Handle {}

/// Keeps COM ready on the current thread.
pub struct Com(bool);
impl Com {
    pub fn new() -> Com {
        // SAFETY: balanced by CoUninitialize in Drop when it succeeded.
        Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok())
    }
}
impl Default for Com {
    fn default() -> Self {
        Com::new()
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: paired with the successful CoInitializeEx above.
            unsafe { CoUninitialize() }
        }
    }
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// 100 ns ticks since 1601 to Unix seconds; 0 stays 0.
pub fn ticks_to_unix(t: u64) -> i64 {
    if t == 0 {
        0
    } else {
        (t / 10_000_000) as i64 - 11_644_473_600
    }
}

pub fn ft_to_unix(f: FILETIME) -> i64 {
    ticks_to_unix(((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64)
}

/// Seconds the local clock is ahead of UTC right now.
pub fn tz_seconds() -> i32 {
    use windows::Win32::Storage::FileSystem::FileTimeToLocalFileTime;
    let t = (now() as u64 + 11_644_473_600) * 10_000_000;
    let utc = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    let mut local = FILETIME::default();
    // SAFETY: both pointers are valid for the call.
    if unsafe { FileTimeToLocalFileTime(&utc, &mut local) }.is_err() {
        return 0;
    }
    (ft_to_unix(local) - ft_to_unix(utc)) as i32
}

pub fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

/// Lowercase Windows folder, e.g. `c:\windows`.
pub fn windir() -> String {
    let w = env("SystemRoot");
    if w.is_empty() {
        r"c:\windows".into()
    } else {
        w.to_lowercase()
    }
}

/// Where the app keeps its own files. `DNMINH_CARE_DATA` names another parent folder, so that
/// tests on a computer where the app is installed leave its real settings and history alone.
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("DNMINH_CARE_DATA")
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var_os("LOCALAPPDATA"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    // Made-up data never mixes with what the installed app remembers.
    base.join(if cfg!(feature = "demo") { "DNMINH Care Demo" } else { "DNMINH Care" })
}

/// Adds the prefix that lifts the 260 character limit.
pub fn long(path: &str) -> String {
    if path.starts_with(r"\\") || path.len() < 2 || path.as_bytes()[1] != b':' {
        path.to_owned()
    } else {
        format!(r"\\?\{path}")
    }
}
