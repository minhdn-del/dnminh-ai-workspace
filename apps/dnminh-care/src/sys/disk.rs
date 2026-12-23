//! Walks the disks and adds up what takes space.

use super::files::{allocated, each};
use super::now;
use crate::core::growth::{Size, Snapshot, DIR_MIN, FILE_MIN};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN, THREAD_MODE_BACKGROUND_END,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drive {
    pub letter: char,
    pub total: u64,
    pub free: u64,
}

/// Built-in drives only; USB sticks and network shares come and go.
pub fn drives() -> Vec<Drive> {
    // SAFETY: valid pointers.
    unsafe {
        let mask = GetLogicalDrives();
        (0..26u8)
            .filter(|i| mask & (1 << i) != 0)
            .filter_map(|i| {
                let letter = (b'A' + i) as char;
                let root = super::W::new(&format!(r"{letter}:\"));
                if GetDriveTypeW(root.p()) != 3 {
                    return None;
                }
                let (mut free, mut total) = (0, 0);
                GetDiskFreeSpaceExW(root.p(), Some(&mut free), Some(&mut total), None).ok()?;
                (total > 0).then_some(Drive { letter, total, free })
            })
            .collect()
    }
}

/// Shared with the interface while a scan runs.
#[derive(Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    pub cancel: AtomicBool,
}

struct Walk<'a> {
    now: i64,
    progress: &'a Progress,
}

/// Parts of the Windows folder that grow; the rest is hard-linked and misleading.
const WINDOWS_PARTS: &[&str] = &["softwaredistribution", "temp", "logs", "installer", "livekernelreports", "minidump"];

impl Walk<'_> {
    fn add(total: &mut Size, s: &Size) {
        total.bytes += s.bytes;
        for k in 0..3 {
            total.fresh[k] += s.fresh[k];
        }
        total.written = total.written.max(s.written);
    }

    /// Sizes the files of one folder and returns its subfolders.
    fn files(&self, dir: &str, total: &mut Size, out: &mut HashMap<String, Size>) -> Vec<String> {
        let mut subs = Vec::new();
        let windows_root = dir.len() > 3 && dir[1..].eq_ignore_ascii_case(r":\windows");
        let (mut n, mut b) = (0u64, 0u64);
        let base = dir.trim_end_matches('\\');
        each(dir, |i| {
            if i.is_link() {
                return;
            }
            if i.is_dir() {
                let skip = i.attrs & super::files::RECALL_ON_OPEN != 0
                    || windows_root && !WINDOWS_PARTS.contains(&i.name.to_lowercase().as_str());
                if !skip {
                    subs.push(format!(r"{base}\{}", i.name));
                }
                return;
            }
            if i.is_online() {
                return;
            }
            let mut bytes = i.size;
            let mut path = None;
            if bytes >= FILE_MIN {
                let p = format!(r"{base}\{}", i.name);
                if i.attrs & (FILE_ATTRIBUTE_SPARSE_FILE.0 | FILE_ATTRIBUTE_COMPRESSED.0) != 0 {
                    bytes = allocated(&p).unwrap_or(bytes);
                }
                path = Some(p);
            }
            let age = self.now - i.created;
            let s = Size {
                bytes,
                fresh: [1, 7, 30].map(|d| if age < d * 86_400 { bytes } else { 0 }),
                is_dir: false,
                written: (i.modified.max(0) / 3600) as u32,
            };
            Self::add(total, &s);
            n += 1;
            b += bytes;
            if let Some(p) = path.filter(|_| bytes >= FILE_MIN) {
                out.insert(p, s);
            }
        });
        self.progress.files.fetch_add(n, Ordering::Relaxed);
        self.progress.bytes.fetch_add(b, Ordering::Relaxed);
        subs
    }

    fn tree(&self, dir: &str, out: &mut HashMap<String, Size>, depth: u32) -> Size {
        let mut total = Size { is_dir: true, ..Default::default() };
        if depth > 120 || self.progress.cancel.load(Ordering::Relaxed) {
            return total;
        }
        for sub in self.files(dir, &mut total, out) {
            let s = self.tree(&sub, out, depth + 1);
            Self::add(&mut total, &s);
        }
        keep(dir, total, out);
        total
    }
}

fn keep(dir: &str, s: Size, out: &mut HashMap<String, Size>) {
    if s.bytes >= DIR_MIN {
        out.insert(dir.to_owned(), s);
    }
}

/// Measures all built-in drives. `quiet` keeps the machine responsive and the disk mostly idle.
pub fn scan(progress: &Progress, quiet: bool) -> Option<Snapshot> {
    let list = drives();
    let roots = list.iter().map(|d| format!(r"{}:\", d.letter)).collect();
    let items = measure(roots, progress, quiet)?;
    Some(Snapshot {
        hour: (now() / 3600) as u32,
        items,
        drives: list.iter().map(|d| (d.letter, (d.free, d.total))).collect::<BTreeMap<_, _>>(),
    })
}

/// Sizes of everything large under the given folders; None when cancelled.
pub fn measure(roots: Vec<String>, progress: &Progress, quiet: bool) -> Option<HashMap<String, Size>> {
    struct Node {
        path: String,
        parent: Option<usize>,
        own: Size,
    }
    let walk = Walk { now: now(), progress };
    let mut out = HashMap::new();
    let mut nodes: Vec<Node> = Vec::new();
    // Open folders level by level until there is enough to share between threads.
    let mut open: Vec<(String, Option<usize>)> = roots.into_iter().map(|r| (r, None)).collect();
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    let threads = if quiet { 1 } else { (cores / 2).clamp(2, 6) };
    for _ in 0..5 {
        if open.len() >= threads * 24 || open.is_empty() {
            break;
        }
        let mut next = Vec::new();
        for (path, parent) in open {
            let mut own = Size { is_dir: true, ..Default::default() };
            let subs = walk.files(&path, &mut own, &mut out);
            let me = nodes.len();
            nodes.push(Node { path, parent, own });
            next.extend(subs.into_iter().map(|s| (s, Some(me))));
        }
        open = next;
    }

    let turn = AtomicUsize::new(0);
    let merged = Mutex::new((&mut out, vec![Size::default(); nodes.len()]));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                // SAFETY: pseudo handle to this thread.
                unsafe {
                    if quiet {
                        let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
                    }
                }
                loop {
                    let Some((path, parent)) = open.get(turn.fetch_add(1, Ordering::Relaxed)) else { break };
                    let mut part = HashMap::new();
                    let total = walk.tree(path, &mut part, 0);
                    let mut m = merged.lock().unwrap_or_else(|e| e.into_inner());
                    m.0.extend(part);
                    if let Some(p) = parent {
                        Walk::add(&mut m.1[*p], &total);
                    }
                }
                // SAFETY: as above.
                unsafe {
                    if quiet {
                        let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END);
                    }
                }
            });
        }
    });
    let (_, mut below) = merged.into_inner().unwrap_or_else(|e| e.into_inner());
    if progress.cancel.load(Ordering::Relaxed) {
        return None;
    }
    // Children were created after their parents, so walk backwards.
    for i in (0..nodes.len()).rev() {
        let mut total = nodes[i].own;
        let b = below[i];
        Walk::add(&mut total, &b);
        keep(&nodes[i].path, total, &mut out);
        if let Some(p) = nodes[i].parent {
            Walk::add(&mut below[p], &total);
        }
    }
    Some(out)
}

/// Total bytes under one folder, without following links.
pub fn size_of_dir(dir: &str) -> u64 {
    let p = Progress::default();
    let w = Walk { now: now(), progress: &p };
    w.tree(dir, &mut HashMap::new(), 0).bytes
}
