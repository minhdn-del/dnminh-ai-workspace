//! Walks the disks and adds up what takes space.

use super::files::{allocated, each};
use super::{now, Handle, W};
use crate::core::growth::{Size, Snapshot, DIR_MIN, FILE_MIN};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN, THREAD_MODE_BACKGROUND_END, THREAD_PRIORITY_BELOW_NORMAL,
};
use windows::Win32::System::IO::DeviceIoControl;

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
                if GetDriveTypeW(root.p()) != 3 || !is_local_volume(letter) {
                    return None;
                }
                let (mut free, mut total) = (0, 0);
                GetDiskFreeSpaceExW(root.p(), Some(&mut free), Some(&mut total), None).ok()?;
                (total > 0).then_some(Drive { letter, total, free })
            })
            .collect()
    }
}

/// DriveFS and other projected drives also report DRIVE_FIXED. Accept only Windows
/// disk volume devices, excluding redirects, SUBST aliases and user-mode filesystems.
fn is_local_volume(letter: char) -> bool {
    let mut b = [0u16; 512];
    // SAFETY: the buffer carries its length.
    let n = unsafe { QueryDosDeviceW(W::new(&format!("{letter}:")).p(), Some(&mut b)) } as usize;
    if n == 0 {
        return false;
    }
    let target = super::from_wide(&b).to_ascii_lowercase();
    target.strip_prefix(r"\device\harddiskvolume").is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
}

/// Without a moving head, many small reads at once cost no more than one.
fn is_solid(letter: char) -> bool {
    let ask =
        STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceSeekPenaltyProperty, QueryType: PropertyStandardQuery, ..Default::default() };
    let mut a = DEVICE_SEEK_PENALTY_DESCRIPTOR::default();
    let mut n = 0;
    // SAFETY: plain structs with their sizes; asking needs no rights on the drive.
    unsafe {
        let name = W::new(&format!(r"\\.\{letter}:"));
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
        let Some(h) = Handle::ok(CreateFileW(name.p(), 0, share, None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None)) else { return false };
        let done = DeviceIoControl(
            h.0,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(&ask as *const _ as *const _),
            size_of_val(&ask) as u32,
            Some(&mut a as *mut _ as *mut _),
            size_of_val(&a) as u32,
            Some(&mut n),
            None,
        );
        done.is_ok() && n as usize >= size_of_val(&a) && !a.IncursSeekPenalty
    }
}

/// Shared with the interface while a scan runs.
#[derive(Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    pub cancel: AtomicBool,
    /// Nobody is waiting for the result: one thread, and everyone else goes first.
    pub quiet: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A folder that was handed out as a piece of work, and what was found in it so far.
struct Node {
    path: String,
    parent: Option<usize>,
    own: Size,
}

/// A folder being walked right now.
struct Frame {
    path: String,
    total: Size,
    subs: Vec<String>,
    /// Set once part of it went to another thread; the pieces are added up at the end.
    node: Option<usize>,
}

/// Threads walk whole branches on their own, and cut off a piece whenever another one runs dry.
struct Walk<'a> {
    now: i64,
    progress: &'a Progress,
    nodes: Mutex<Vec<Node>>,
    queue: Mutex<Vec<usize>>,
    bell: Condvar,
    /// Threads waiting for work.
    idle: AtomicUsize,
    /// Pieces not finished yet.
    open: AtomicUsize,
}

use crate::core::mft::WINDOWS_PARTS;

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
        let windows_root = dir.get(1..).is_some_and(|d| d.eq_ignore_ascii_case(r":\windows"));
        let (mut n, mut b) = (0u64, 0u64);
        let base = dir.trim_end_matches('\\');
        each(dir, |i| {
            if i.is_link() || i.tag & 0xffff_0fff == 0x9000_001a {
                return;
            }
            if i.is_dir() {
                let skip = crate::core::personal::sync_folder(&i.name)
                    || i.attrs & super::files::RECALL_ON_OPEN != 0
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

    fn frame(&self, path: String, node: Option<usize>, out: &mut HashMap<String, Size>) -> Frame {
        let mut total = Size { is_dir: true, ..Default::default() };
        let subs = self.files(&path, &mut total, out);
        Frame { path, total, subs, node }
    }

    fn branch(&self, node: usize, out: &mut HashMap<String, Size>, calm: &mut bool) {
        let path = lock(&self.nodes)[node].path.clone();
        let mut stack = vec![self.frame(path, Some(node), out)];
        while let Some(top) = stack.last_mut() {
            if self.progress.cancel.load(Ordering::Relaxed) {
                return;
            }
            if let Some(sub) = top.subs.pop() {
                if stack.len() < 120 {
                    self.manner(calm);
                    let f = self.frame(sub, None, out);
                    stack.push(f);
                }
                if self.idle.load(Ordering::Relaxed) > 0 {
                    self.share(&mut stack);
                }
                continue;
            }
            let Some(f) = stack.pop() else { return };
            match (f.node, stack.last_mut()) {
                (Some(n), _) => lock(&self.nodes)[n].own = f.total,
                (None, up) => {
                    keep(&f.path, f.total, out);
                    if let Some(up) = up {
                        Self::add(&mut up.total, &f.total);
                    }
                }
            }
        }
    }

    /// Hands half of the outermost waiting folders to the others.
    fn share(&self, stack: &mut [Frame]) {
        let Some(at) = stack.iter().position(|f| !f.subs.is_empty()) else { return };
        let mut nodes = lock(&self.nodes);
        // Everything above them can only be added up once they are done.
        let mut parent = None;
        for f in &mut stack[..=at] {
            parent = Some(*f.node.get_or_insert_with(|| {
                nodes.push(Node { path: f.path.clone(), parent, own: Size::default() });
                nodes.len() - 1
            }));
        }
        let subs = &mut stack[at].subs;
        let first = nodes.len();
        nodes.extend(subs.drain(..subs.len().div_ceil(2)).map(|path| Node { path, parent, own: Size::default() }));
        let new = first..nodes.len();
        drop(nodes);
        self.open.fetch_add(new.len(), Ordering::AcqRel);
        lock(&self.queue).extend(new);
        self.bell.notify_all();
    }

    /// Follows a change of mind about being quiet.
    fn manner(&self, calm: &mut bool) {
        let quiet = self.progress.quiet.load(Ordering::Relaxed);
        if quiet != *calm {
            *calm = quiet;
            // SAFETY: pseudo handle to this thread.
            unsafe {
                let _ =
                    SetThreadPriority(GetCurrentThread(), if quiet { THREAD_MODE_BACKGROUND_BEGIN } else { THREAD_MODE_BACKGROUND_END });
            }
        }
    }

    fn work(&self, first: bool, out: &mut HashMap<String, Size>) {
        // SAFETY: pseudo handle to this thread.
        unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        }
        let mut calm = false;
        loop {
            self.manner(&mut calm);
            let mut q = lock(&self.queue);
            if self.open.load(Ordering::Acquire) == 0 || self.progress.cancel.load(Ordering::Relaxed) {
                break;
            }
            let may = first || !self.progress.quiet.load(Ordering::Relaxed);
            if let Some(n) = may.then(|| q.pop()).flatten() {
                drop(q);
                self.branch(n, out, &mut calm);
                if self.open.fetch_sub(1, Ordering::AcqRel) == 1 {
                    self.bell.notify_all();
                }
            } else {
                // Asking for work is part of waiting for it, except while standing aside.
                self.idle.fetch_add(may as usize, Ordering::Relaxed);
                drop(self.bell.wait_timeout(q, Duration::from_millis(60)));
                self.idle.fetch_sub(may as usize, Ordering::Relaxed);
            }
        }
    }
}

fn keep(dir: &str, s: Size, out: &mut HashMap<String, Size>) {
    if s.bytes >= DIR_MIN {
        out.insert(dir.to_owned(), s);
    }
}

/// How many threads read a drive at once.
fn hands(solid: bool) -> usize {
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    if solid {
        cores.clamp(4, 8)
    } else {
        2
    }
}

/// Walks the folders of these drives. None when cancelled.
fn walk(letters: &[char], progress: &Progress) -> Option<HashMap<String, Size>> {
    let (solid, slow): (Vec<char>, Vec<char>) = letters.iter().partition(|l| is_solid(**l));
    let read = |letters: &[char], solid| {
        let roots = letters.iter().map(|l| format!(r"{l}:\")).collect();
        measure(roots, progress, hands(solid)).map(|m| m.0)
    };
    let (a, b) = std::thread::scope(|s| {
        let other = s.spawn(|| read(&slow, false));
        (read(&solid, true), other.join().ok().flatten())
    });
    let mut items = a?;
    items.extend(b?);
    Some(items)
}

fn snapshot(list: &[Drive], items: HashMap<String, Size>) -> Snapshot {
    Snapshot { hour: (now() / 3600) as u32, items, drives: list.iter().map(|d| (d.letter, (d.free, d.total))).collect::<BTreeMap<_, _>>() }
}

/// Measures all built-in drives.
pub fn scan(progress: &Progress) -> Option<Snapshot> {
    let list = drives();
    let letters: Vec<char> = list.iter().map(|d| d.letter).collect();
    Some(snapshot(&list, walk(&letters, progress)?))
}

/// Measures all built-in drives, and reads those with NTFS from their file tables instead of
/// walking their folders. That takes administrator rights, so Windows asks the user unless the
/// app has them. None when the user said no, or cancelled.
pub fn scan_fast(progress: &Progress) -> Option<Snapshot> {
    use super::{elevate, mft};
    let list = drives();
    let (tables, mut rest): (Vec<char>, Vec<char>) = list.iter().map(|d| d.letter).partition(|l| mft::is_ntfs(*l));
    let mut items = HashMap::new();
    let cancelled = || progress.cancel.load(Ordering::Relaxed);
    if tables.is_empty() {
    } else if elevate::is_admin() {
        let (mut files, mut bytes) = (0, 0);
        for l in tables {
            let mut seen = (0, 0);
            let found = mft::read(l, &mut |f, b| {
                seen = (f, b);
                progress.files.store(files + f, Ordering::Relaxed);
                progress.bytes.store(bytes + b, Ordering::Relaxed);
                !cancelled()
            });
            match found {
                Some(found) => {
                    items.extend(found);
                    files += seen.0;
                    bytes += seen.1;
                }
                None if cancelled() => return None,
                None => rest.push(l),
            }
            progress.files.store(files, Ordering::Relaxed);
            progress.bytes.store(bytes, Ordering::Relaxed);
        }
    } else {
        match mft::ask(&tables, progress) {
            Ok(a) => {
                items = a.items;
                rest.extend(a.walk);
            }
            Err(mft::Failure::Broken) => {
                // Whatever went wrong there, walking the folders still works.
                progress.files.store(0, Ordering::Relaxed);
                progress.bytes.store(0, Ordering::Relaxed);
                rest.extend(tables);
            }
            Err(_) => return None,
        }
    }
    items.extend(walk(&rest, progress)?);
    Some(snapshot(&list, items))
}

/// Sizes of everything large under the given folders, and the total of each of them.
/// None when cancelled.
pub fn measure(roots: Vec<String>, progress: &Progress, threads: usize) -> Option<(HashMap<String, Size>, Vec<u64>)> {
    let n = roots.len();
    let walk = Walk {
        now: now(),
        progress,
        nodes: Mutex::new(roots.into_iter().map(|path| Node { path, parent: None, own: Size::default() }).collect()),
        queue: Mutex::new((0..n).rev().collect()),
        bell: Condvar::new(),
        idle: AtomicUsize::new(0),
        open: AtomicUsize::new(n),
    };
    let mut out = HashMap::new();
    if n > 0 {
        std::thread::scope(|s| {
            let v: Vec<_> = (0..threads.max(1))
                .map(|i| {
                    let walk = &walk;
                    s.spawn(move || {
                        let mut part = HashMap::new();
                        walk.work(i == 0, &mut part);
                        part
                    })
                })
                .collect();
            for t in v {
                out.extend(t.join().unwrap_or_default());
            }
        });
    }
    if progress.cancel.load(Ordering::Relaxed) {
        return None;
    }
    // Pieces come after the folder they were cut from, so walk backwards.
    let nodes = walk.nodes.into_inner().unwrap_or_else(|e| e.into_inner());
    let mut total: Vec<Size> = nodes.iter().map(|x| Size { is_dir: true, ..x.own }).collect();
    for i in (0..nodes.len()).rev() {
        let t = total[i];
        keep(&nodes[i].path, t, &mut out);
        if let Some(p) = nodes[i].parent {
            Walk::add(&mut total[p], &t);
        }
    }
    Some((out, total[..n].iter().map(|t| t.bytes).collect()))
}

/// Total bytes under each folder, without following links.
pub fn sizes_of(dirs: Vec<String>) -> Vec<u64> {
    let drive = dirs.first().and_then(|d| d.chars().next()).unwrap_or('C');
    measure(dirs, &Progress::default(), hands(is_solid(drive))).map(|m| m.1).unwrap_or_default()
}
