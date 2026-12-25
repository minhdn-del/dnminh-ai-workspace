//! The Recycle Bin: send, count, empty and bring back.

use super::files::{self, each, exists};
use super::reg::{Key, HKCU};
use super::{from_wide, ticks_to_unix, Handle, W};
use windows::core::PWSTR;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetVolumeNameForVolumeMountPointW};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::*;

const DRIVE_FIXED: u32 = 3;

/// Largest item the bin of this drive accepts; 0 when deletes would be permanent.
fn room(drive: char) -> u64 {
    let root = format!(r"{drive}:\");
    // SAFETY: valid pointers and buffer lengths.
    unsafe {
        if GetDriveTypeW(W::new(&root).p()) != DRIVE_FIXED {
            return 0;
        }
        let mut total = 0u64;
        let _ = GetDiskFreeSpaceExW(W::new(&root).p(), None, Some(&mut total), None);
        // Windows starts out with roughly 5% of the drive.
        let usual = total / 20;
        let base = r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket";
        if Key::read(HKCU, base).and_then(|k| k.dword("NukeOnDelete")) == Some(1) {
            return 0;
        }
        let mut b = [0u16; 64];
        if GetVolumeNameForVolumeMountPointW(W::new(&root).p(), &mut b).is_err() {
            return usual;
        }
        let v = from_wide(&b);
        let Some(guid) = v.find('{').and_then(|a| v.find('}').map(|z| &v[a..=z])) else { return usual };
        match Key::read(HKCU, &format!(r"{base}\Volume\{guid}")) {
            Some(k) if k.dword("NukeOnDelete") == Some(1) => 0,
            Some(k) => k.dword("MaxCapacity").map_or(usual, |mb| mb as u64 * 1024 * 1024),
            None => usual,
        }
    }
}

/// Checks once per drive whether an item would really land in the bin.
#[derive(Default)]
pub struct Room(Vec<(char, u64)>);
impl Room {
    pub fn fits(&mut self, path: &str, size: u64) -> bool {
        let Some(d) = path.chars().next().filter(|c| c.is_ascii_alphabetic() && path[1..].starts_with(":\\")) else {
            return false;
        };
        let d = d.to_ascii_uppercase();
        let r = match self.0.iter().find(|x| x.0 == d) {
            Some(x) => x.1,
            None => {
                let r = room(d);
                self.0.push((d, r));
                r
            }
        };
        size < r
    }
}

/// Sends items to the bin and returns the ones that are really gone from their place.
/// Items that would be deleted for good instead are left untouched.
pub fn send(items: &[(String, u64)]) -> Vec<bool> {
    let mut room = Room::default();
    let mut ok = vec![false; items.len()];
    // SAFETY: COM is initialised by the calling thread.
    let mut run = || -> windows::core::Result<()> {
        unsafe {
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            op.SetOperationFlags(FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOFX_RECYCLEONDELETE)?;
            let mut any = false;
            for (p, size) in items {
                if !room.fits(p, *size) {
                    continue;
                }
                if let Ok(i) = SHCreateItemFromParsingName::<_, _, IShellItem>(W::new(p).p(), None) {
                    any |= op.DeleteItem(&i, None).is_ok();
                }
            }
            if any {
                op.PerformOperations()
            } else {
                Ok(())
            }
        }
    };
    let _ = run();
    for (k, (p, size)) in items.iter().enumerate() {
        ok[k] = room.fits(p, *size) && !exists(p);
    }
    ok
}

/// (items, bytes)
pub fn info() -> (u64, u64) {
    let mut q = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    // SAFETY: struct carries its size; a null path means all drives.
    match unsafe { SHQueryRecycleBinW(None, &mut q) } {
        Ok(()) => (q.i64NumItems.max(0) as u64, q.i64Size.max(0) as u64),
        Err(_) => (0, 0),
    }
}

pub fn empty() -> bool {
    const QUIET: u32 = 1 | 2 | 4; // no confirmation, progress or sound
                                  // SAFETY: null path means all drives.
    unsafe { SHEmptyRecycleBinW(None, None, QUIET) }.is_ok()
}

fn user_sid() -> Option<String> {
    // SAFETY: buffer is sized by Windows and aligned for the struct.
    unsafe {
        let mut t = Default::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).ok()?;
        let t = Handle(t);
        let mut n = 0;
        let _ = GetTokenInformation(t.0, TokenUser, None, 0, &mut n);
        let mut b = vec![0u64; (n as usize).div_ceil(8)];
        GetTokenInformation(t.0, TokenUser, Some(b.as_mut_ptr() as *mut _), n, &mut n).ok()?;
        let mut s = PWSTR::null();
        ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut s).ok()?;
        let out = s.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(s.0 as *mut _)));
        out
    }
}

/// Original path and deletion time stored in a bin index file.
pub fn parse_index(b: &[u8]) -> Option<(String, i64)> {
    let u64at = |i: usize| Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?));
    let when = ticks_to_unix(u64at(16)?);
    let text = match u64at(0)? {
        1 => b.get(24..)?,
        2 => {
            let n = u32::from_le_bytes(b.get(24..28)?.try_into().ok()?) as usize;
            b.get(28..28 + n.checked_mul(2)?)?
        }
        _ => return None,
    };
    let w: Vec<u16> = text.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let p = from_wide(&w);
    (!p.is_empty()).then_some((p, when))
}

/// Puts items back where they were. Returns which ones succeeded.
pub fn restore(paths: &[String]) -> Vec<bool> {
    let mut done = vec![false; paths.len()];
    let Some(sid) = user_sid() else { return done };
    let mut drives: Vec<char> = paths.iter().filter_map(|p| p.chars().next()).map(|c| c.to_ascii_uppercase()).collect();
    drives.sort_unstable();
    drives.dedup();
    for d in drives {
        let bin = format!(r"{d}:\$Recycle.Bin\{sid}");
        let mut index: Vec<(String, i64, String)> = Vec::new();
        each(&bin, |i| {
            if i.name.starts_with("$I") && i.size < 70_000 {
                if let Some((p, t)) = std::fs::read(format!(r"{bin}\{}", i.name)).ok().and_then(|b| parse_index(&b)) {
                    index.push((p, t, i.name[2..].to_owned()));
                }
            }
        });
        // Newest first, so a path deleted twice brings back the latest one.
        index.sort_by_key(|x| std::cmp::Reverse(x.1));
        for (k, want) in paths.iter().enumerate() {
            if done[k] || !want.to_ascii_uppercase().starts_with(d) || exists(want) {
                continue;
            }
            let Some(at) = index.iter().position(|x| x.0.eq_ignore_ascii_case(want)) else { continue };
            let (_, _, id) = index.remove(at);
            if let Some(dir) = std::path::Path::new(want).parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if files::rename(&format!(r"{bin}\$R{id}"), want).is_ok() {
                let _ = std::fs::remove_file(format!(r"{bin}\$I{id}"));
                done[k] = true;
            }
        }
    }
    if done.contains(&true) {
        // SAFETY: tells Explorer to refresh; no pointers.
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_index_versions() {
        let path: Vec<u8> = "D:\\Tải về\\a.zip\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        let when = (1_700_000_000u64 + 11_644_473_600) * 10_000_000;
        let mut v2 = Vec::new();
        v2.extend(2u64.to_le_bytes());
        v2.extend(5u64.to_le_bytes());
        v2.extend(when.to_le_bytes());
        v2.extend(((path.len() / 2) as u32).to_le_bytes());
        v2.extend(&path);
        assert_eq!(parse_index(&v2), Some((r"D:\Tải về\a.zip".into(), 1_700_000_000)));
        let mut v1 = v2[..24].to_vec();
        v1[0] = 1;
        v1.extend(&path);
        v1.resize(24 + 520, 0);
        assert_eq!(parse_index(&v1).unwrap().0, r"D:\Tải về\a.zip");
        assert_eq!(parse_index(&v2[..20]), None);
        v2[24] = 0xFF; // claims a longer path than the file holds
        assert_eq!(parse_index(&v2), None);
    }
}
