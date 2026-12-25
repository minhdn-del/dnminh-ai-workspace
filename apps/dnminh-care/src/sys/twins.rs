//! Finds large files that exist more than once, byte for byte.

use super::{data_dir, files, long};
use crate::core::{personal, store};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_OFFLINE, FILE_FLAG_SEQUENTIAL_SCAN,
};
use xxhash_rust::xxh3::Xxh3;

/// A copy that can go, and the one that stays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spare {
    pub path: String,
    pub bytes: u64,
    pub kept: String,
}

/// What a file held when it was last read, so nothing is read twice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Seen {
    size: u64,
    written: u64,
    /// Checksum of three small samples.
    part: u64,
    /// Checksum of everything, once it was needed.
    whole: Option<u64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Known(HashMap<String, Seen>);

impl Known {
    pub fn load() -> Known {
        store::load_json(&data_dir().join("twins.json"))
    }
    pub fn save(&self) {
        let _ = store::save_json(&data_dir().join("twins.json"), self);
    }

    /// Is the copy that stays still there, and neither of the two touched since they were compared?
    pub fn holds(&self, s: &Spare) -> bool {
        let same = |p: &str| matches!((self.0.get(p), look(p)), (Some(k), Some(now)) if (k.size, k.written) == now);
        let digest = |p: &str| self.0.get(p).and_then(|k| k.whole);
        s.path != s.kept && same(&s.path) && same(&s.kept) && digest(&s.path).is_some() && digest(&s.path) == digest(&s.kept)
    }
}

/// Size and time of the last change; None for folders, links and files that live in the cloud.
fn look(path: &str) -> Option<(u64, u64)> {
    let m = std::fs::symlink_metadata(long(path)).ok()?;
    let away = windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT.0
        | files::RECALL_ON_OPEN
        | files::RECALL_ON_DATA
        | FILE_ATTRIBUTE_OFFLINE.0;
    (m.is_file() && m.file_attributes() & away == 0).then(|| (m.file_size(), m.last_write_time()))
}

/// Tells apart two files from one file with two names.
fn identity(path: &str) -> Option<(u32, u32, u32)> {
    let f = std::fs::OpenOptions::new().access_mode(0).open(long(path)).ok()?;
    let mut i = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the file is open; the struct matches the call.
    unsafe { GetFileInformationByHandle(HANDLE(f.as_raw_handle()), &mut i) }.ok()?;
    Some((i.dwVolumeSerialNumber, i.nFileIndexHigh, i.nFileIndexLow))
}

/// Recheck bytes before recycling. This also catches replaced files with copied timestamps.
pub fn identical(a: &str, b: &str, size: u64) -> bool {
    use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;
    let open = |p: &str| {
        std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ.0).custom_flags(FILE_FLAG_SEQUENTIAL_SCAN.0).open(long(p))
    };
    if a.eq_ignore_ascii_case(b) || size == 0 || [a, b].iter().any(|p| look(p).is_none_or(|x| x.0 != size)) {
        return false;
    }
    let (Ok(mut left), Ok(mut right)) = (open(a), open(b)) else { return false };
    let mut x = vec![0; size.min(1 << 20) as usize];
    let mut y = vec![0; x.len()];
    let mut remaining = size;
    while remaining > 0 {
        let n = remaining.min(x.len() as u64) as usize;
        if left.read_exact(&mut x[..n]).is_err() || right.read_exact(&mut y[..n]).is_err() || x[..n] != y[..n] {
            return false;
        }
        remaining -= n as u64;
    }
    left.metadata().is_ok_and(|m| m.len() == size) && right.metadata().is_ok_and(|m| m.len() == size)
}

/// Checksum of a file, or of three samples from it. None when it changed or could not be read.
pub fn hash(path: &str, size: u64, whole: bool, cancel: &AtomicBool) -> Option<u64> {
    const PART: u64 = 64 * 1024;
    let mut f: File =
        std::fs::OpenOptions::new().read(true).custom_flags(if whole { FILE_FLAG_SEQUENTIAL_SCAN.0 } else { 0 }).open(long(path)).ok()?;
    let mut h = Xxh3::new();
    let mut b = vec![0u8; if whole { 1 << 20 } else { PART as usize }];
    if whole {
        let mut n = 0u64;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let r = f.read(&mut b).ok()?;
            if r == 0 {
                break;
            }
            h.update(&b[..r]);
            n += r as u64;
        }
        // Changed while we were reading.
        return (n == size).then(|| h.digest());
    }
    for from in [0, size / 2, size.saturating_sub(PART)] {
        f.seek(SeekFrom::Start(from)).ok()?;
        let mut n = 0;
        while n < b.len() {
            match f.read(&mut b[n..]).ok()? {
                0 => break,
                r => n += r,
            }
        }
        h.update(&b[..n]);
    }
    Some(h.digest())
}

/// Spare copies among these files, largest first. Only files of exactly the same size are read;
/// with `read` off, only what is already known counts.
pub fn find(paths: &[String], known: &mut Known, read: bool, cancel: &AtomicBool) -> Vec<Spare> {
    find_in(paths, known, read, cancel, None)
}

pub fn find_in(paths: &[String], known: &mut Known, read: bool, cancel: &AtomicBool, selected: Option<char>) -> Vec<Spare> {
    let mut by_size: HashMap<u64, Vec<(&str, u64)>> = HashMap::new();
    for p in paths {
        if cancel.load(Ordering::Relaxed) {
            return vec![];
        }
        if selected.is_some_and(|d| !p.starts_with(d)) {
            continue;
        }
        if let Some((size, written)) = look(p).filter(|x| x.0 > 0) {
            by_size.entry(size).or_default().push((p, written));
        }
    }
    let mut out = Vec::new();
    let mut met = HashSet::new();
    for (size, list) in by_size.into_iter().filter(|x| x.1.len() > 1) {
        if cancel.load(Ordering::Relaxed) {
            return vec![];
        }
        let mut alike: HashMap<u64, Vec<&str>> = HashMap::new();
        for (p, written) in list {
            let old = known.0.get(p).filter(|k| (k.size, k.written) == (size, written)).copied();
            let Some(s) = old.or_else(|| {
                let part = read.then(|| hash(p, size, false, cancel)).flatten()?;
                Some(Seen { size, written, part, whole: None })
            }) else {
                continue;
            };
            known.0.insert(p.to_owned(), s);
            met.insert(p);
            alike.entry(s.part).or_default().push(p);
        }
        for mut v in alike.into_values().filter(|v| v.len() > 1) {
            let mut ids = HashSet::new();
            v.retain(|p| identity(p).is_some_and(|i| ids.insert(i)));
            let mut same: HashMap<u64, Vec<&str>> = HashMap::new();
            for p in v.iter().copied().filter(|_| v.len() > 1) {
                let Some(s) = known.0.get_mut(p) else { continue };
                if s.whole.is_none() && read {
                    s.whole = hash(p, size, true, cancel);
                }
                if let Some(w) = s.whole {
                    same.entry(w).or_default().push(p);
                }
            }
            for v in same.into_values().filter(|v| v.len() > 1) {
                let kept = personal::keeper(&v);
                let spare = |p: &&str| Spare { path: (*p).to_owned(), bytes: size, kept: v[kept].to_owned() };
                out.extend(v.iter().enumerate().filter(|x| x.0 != kept).map(|x| spare(x.1)));
            }
        }
    }
    if read && !cancel.load(Ordering::Relaxed) {
        known.0.retain(|p, _| selected.is_some_and(|d| !p.starts_with(d)) || met.contains(p.as_str()));
    }
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    out
}
