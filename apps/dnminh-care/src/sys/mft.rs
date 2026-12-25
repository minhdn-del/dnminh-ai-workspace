//! Reads the file table of NTFS volumes, which Windows only lets an administrator do.
//!
//! The app asks a short-lived copy of itself for it, after Windows asked the user. That copy
//! opens the volumes for reading only. Before it answers, it takes on the identity of whoever
//! asked and tries the folders with it, so it tells nothing that walking the folders would not
//! have shown as well.

use super::disk::Progress;
use super::files::listable;
use super::{elevate, now, Handle, W};
use crate::core::growth::Size;
use crate::core::mft::{is_pipe_name, mend, table_runs, Line, Tally, PIPE};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{LocalFree, ERROR_MORE_DATA, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, WAIT_OBJECT_0};
use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{RevertToSelf, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::{
    FSCTL_GET_NTFS_VOLUME_DATA, FSCTL_GET_RETRIEVAL_POINTERS, NTFS_VOLUME_DATA_BUFFER, STARTING_VCN_INPUT_BUFFER,
};
use windows::Win32::System::Pipes::*;
use windows::Win32::System::Threading::{GetProcessId, WaitForSingleObject};
use windows::Win32::System::IO::DeviceIoControl;

const SHARE: FILE_SHARE_MODE = FILE_SHARE_MODE(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0);

/// Is this a built-in drive with the file system that has such a table?
pub fn is_ntfs(letter: char) -> bool {
    let mut name = [0u16; 32];
    let root = W::new(&format!(r"{letter}:\"));
    // SAFETY: the buffer carries its length.
    unsafe {
        GetDriveTypeW(root.p()) == 3
            && GetVolumeInformationW(root.p(), None, None, None, None, Some(&mut name)).is_ok()
            && super::from_wide(&name) == "NTFS"
    }
}

/// A volume opened for reading, and where its table lies.
struct Volume {
    h: Handle,
    /// Bytes in one cluster and in one record.
    cluster: u64,
    record: usize,
    /// Bytes of the table that are in use.
    valid: u64,
    runs: Vec<(u64, u64)>,
}

/// Memory that starts where a sector may start, as reading a volume asks for.
struct Block {
    raw: Vec<u8>,
    at: usize,
}
impl Block {
    fn new(len: usize) -> Block {
        let raw = vec![0u8; len + 4096];
        let at = raw.as_ptr().align_offset(4096);
        Block { raw, at }
    }
    fn part(&mut self, from: usize, to: usize) -> &mut [u8] {
        &mut self.raw[self.at + from..self.at + to]
    }
}

fn read_at(h: &Handle, at: u64, buf: &mut [u8]) -> bool {
    let mut n = 0;
    // SAFETY: the buffer carries its length.
    unsafe {
        SetFilePointerEx(h.0, at as i64, None, FILE_BEGIN).is_ok()
            && ReadFile(h.0, Some(buf), Some(&mut n), None).is_ok()
            && n as usize == buf.len()
    }
}

/// Where the table lies, as the file system tells it.
fn extents(letter: char) -> Option<Vec<(u64, u64)>> {
    // The answer: a count, the first cluster of the file asked about, then pairs of
    // (first cluster of the next piece within the file, where this piece lies on the volume).
    let mut buf = vec![0u64; 2 + 2 * 512];
    let (mut out, mut from) = (Vec::new(), 0i64);
    // SAFETY: plain structs with their sizes. The table is opened without the right to read it;
    // asking where it lies needs none.
    unsafe {
        let name = W::new(&format!(r"{letter}:\$MFT"));
        let h = Handle::ok(CreateFileW(name.p(), FILE_READ_ATTRIBUTES.0, SHARE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None))?;
        loop {
            let ask = STARTING_VCN_INPUT_BUFFER { StartingVcn: from };
            let mut n = 0;
            let done = DeviceIoControl(
                h.0,
                FSCTL_GET_RETRIEVAL_POINTERS,
                Some(&ask as *const _ as *const _),
                size_of_val(&ask) as u32,
                Some(buf.as_mut_ptr() as *mut _),
                (buf.len() * 8) as u32,
                Some(&mut n),
                None,
            );
            let more = match done {
                Ok(()) => false,
                Err(e) if e.code() == ERROR_MORE_DATA.to_hresult() => true,
                Err(_) => return None,
            };
            let count = (buf[0] & 0xFFFF_FFFF) as usize;
            if count == 0 || count > 512 || (n as usize) < 16 + count * 16 {
                return None;
            }
            let mut vcn = buf[1] as i64;
            for i in 0..count {
                let (next, lcn) = (buf[2 + i * 2] as i64, buf[3 + i * 2] as i64);
                // A piece without a place would be a hole; the table has none.
                if lcn < 0 || next <= vcn {
                    return None;
                }
                out.push((lcn as u64, (next - vcn) as u64));
                vcn = next;
            }
            if !more || out.len() > 1 << 20 {
                break;
            }
            from = vcn;
        }
    }
    Some(out)
}

fn open(letter: char) -> Option<Volume> {
    let mut d = NTFS_VOLUME_DATA_BUFFER::default();
    let mut n = 0;
    // SAFETY: a plain struct with its size. The volume is opened for reading and nothing else.
    let h = unsafe {
        let name = W::new(&format!(r"\\.\{letter}:"));
        let h = Handle::ok(CreateFileW(name.p(), FILE_GENERIC_READ.0, SHARE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None))?;
        DeviceIoControl(
            h.0,
            FSCTL_GET_NTFS_VOLUME_DATA,
            None,
            0,
            Some(&mut d as *mut _ as *mut _),
            size_of_val(&d) as u32,
            Some(&mut n),
            None,
        )
        .ok()?;
        h
    };
    let (cluster, record) = (d.BytesPerCluster as u64, d.BytesPerFileRecordSegment as usize);
    let sane =
        cluster.is_power_of_two() && (512..=4 << 20).contains(&cluster) && record.is_power_of_two() && (512..=65_536).contains(&record);
    if !sane || d.MftValidDataLength <= 0 || d.MftStartLcn <= 0 {
        return None;
    }
    let runs = extents(letter).or_else(|| {
        // The table's first record describes the table itself.
        let mut b = Block::new(record.max(4096));
        let first = b.part(0, record.max(4096));
        (read_at(&h, d.MftStartLcn as u64 * cluster, first) && mend(&mut first[..record])).then(|| table_runs(&first[..record])).flatten()
    })?;
    Some(Volume { h, cluster, record, valid: d.MftValidDataLength as u64, runs })
}

/// Gives every record of the table to `tally`. False when reading failed or `go_on` said stop.
fn records(v: &Volume, tally: &mut Tally, go_on: &mut dyn FnMut(&Tally) -> bool) -> bool {
    const CHUNK: usize = 4 << 20;
    // A record can lie across two pieces of the table; its first half waits at the front.
    let mut block = Block::new(v.record + CHUNK);
    let (mut held, mut number, mut left) = (0usize, 0u64, v.valid);
    for &(lcn, count) in &v.runs {
        let (mut at, mut bytes) = (lcn.saturating_mul(v.cluster), count.saturating_mul(v.cluster));
        while bytes > 0 && left > 0 {
            let n = bytes.min(CHUNK as u64) as usize;
            if !read_at(&v.h, at, block.part(held, held + n)) {
                return false;
            }
            at += n as u64;
            bytes -= n as u64;
            let fresh = (n as u64).min(left) as usize;
            left -= fresh as u64;
            let have = held + fresh;
            let whole = have / v.record * v.record;
            for r in block.part(0, whole).chunks_exact_mut(v.record) {
                if mend(r) {
                    tally.feed(number, r);
                }
                number += 1;
            }
            block.part(0, have).copy_within(whole.., 0);
            held = have - whole;
            if !go_on(tally) {
                return false;
            }
        }
    }
    true
}

/// Reads the whole table of a volume. None when that is not possible, or `go_on` said stop.
fn gather(letter: char, go_on: &mut dyn FnMut(&Tally) -> bool) -> Option<Tally> {
    let v = open(letter)?;
    let mut t = Tally::new(now(), &format!(r"{letter}:\"), v.valid / v.record as u64);
    records(&v, &mut t, go_on).then_some(t)
}

/// Everything large on a volume, as the one who runs this would find it by walking the folders.
/// Needs administrator rights. `go_on` hears how far it is: files and bytes.
pub fn read(letter: char, go_on: &mut dyn FnMut(u64, u64) -> bool) -> Option<HashMap<String, Size>> {
    let t = gather(letter, &mut |t| go_on(t.files, t.bytes))?;
    Some(t.finish(&mut |p| listable(p)))
}

// ---- the copy with administrator rights -----------------------------------------------------

struct Out {
    pipe: HANDLE,
    buf: Vec<u8>,
    ok: bool,
}
impl Out {
    fn put(&mut self, l: &Line) {
        l.write(&mut self.buf);
        if self.buf.len() >= 48 << 10 {
            self.flush();
        }
    }
    fn flush(&mut self) {
        let mut at = 0;
        while self.ok && at < self.buf.len() {
            let mut n = 0;
            // SAFETY: the buffer carries its length.
            self.ok = unsafe { WriteFile(self.pipe, Some(&self.buf[at..]), Some(&mut n), None) }.is_ok() && n > 0;
            at += n as usize;
        }
        self.buf.clear();
    }
}

/// Answers one request on a pipe of this name, then ends. This runs with administrator rights.
pub fn serve(name: &str) -> bool {
    if !is_pipe_name(name) {
        return false;
    }
    // SAFETY: the descriptor is freed once the pipe has it; the pipe is closed by its guard.
    let pipe = unsafe {
        // The system and administrators own it. Anyone logged on to this computer may read and
        // write, because each is only told what they may see themselves; nobody may open a
        // second end under the same name. The label says in so many words that a program
        // without administrator rights may write to it, which is how the app asks.
        let mut sd = PSECURITY_DESCRIPTOR::default();
        let rules = w!("D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x12019b;;;AU)S:(ML;;NW;;;ME)");
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(rules, SDDL_REVISION_1, &mut sd, None).is_err() {
            return false;
        }
        let sa = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd.0,
            bInheritHandle: false.into(),
        };
        let h = CreateNamedPipeW(
            W::new(&format!(r"\\.\pipe\{name}")).p(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            1 << 16,
            4096,
            0,
            Some(&sa),
        );
        LocalFree(Some(HLOCAL(sd.0)));
        if h.is_invalid() {
            return false;
        }
        Handle(h)
    };
    // Nobody may keep a program with these rights waiting.
    let asked = Arc::new(AtomicBool::new(false));
    let waiting = asked.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(30));
        if !waiting.load(Ordering::Relaxed) {
            std::process::exit(1);
        }
    });
    // SAFETY: the pipe is ours.
    if let Err(e) = unsafe { ConnectNamedPipe(pipe.0, None) } {
        if e.code() != ERROR_PIPE_CONNECTED.to_hresult() {
            return false;
        }
    }
    // The request: the letters of the volumes, then the end of the line.
    let mut letters = Vec::new();
    loop {
        let (mut one, mut n) = ([0u8; 1], 0);
        // SAFETY: the buffer carries its length.
        if unsafe { ReadFile(pipe.0, Some(&mut one), Some(&mut n), None) }.is_err() || n != 1 {
            return false;
        }
        match one[0] {
            b'\n' => break,
            c @ b'A'..=b'Z' if letters.len() < 26 && !letters.contains(&(c as char)) => letters.push(c as char),
            _ => return false,
        }
    }
    asked.store(true, Ordering::Relaxed);
    let mut out = Out { pipe: pipe.0, buf: Vec::with_capacity(64 << 10), ok: true };
    let (mut files, mut bytes) = (0u64, 0u64);
    for l in letters {
        let mut said = Instant::now();
        let tally = is_ntfs(l).then(|| {
            gather(l, &mut |t| {
                if said.elapsed() >= Duration::from_millis(100) {
                    said = Instant::now();
                    out.put(&Line::Progress { files: files + t.files, bytes: bytes + t.bytes });
                    out.flush();
                }
                out.ok
            })
        });
        if !out.ok {
            return false;
        }
        let found = tally.flatten().and_then(|t| {
            let seen = (t.files, t.bytes);
            // SAFETY: from here to the end of the block this thread acts as whoever asked, so
            // what they may not list is not told. If that cannot be undone, the program ends.
            unsafe {
                ImpersonateNamedPipeClient(pipe.0).ok()?;
                let found = t.finish(&mut |p| listable(p));
                if RevertToSelf().is_err() {
                    std::process::exit(1);
                }
                Some((found, seen))
            }
        });
        match found {
            Some((items, seen)) => {
                files += seen.0;
                bytes += seen.1;
                for (path, size) in items {
                    out.put(&Line::Item(path, size));
                }
            }
            None => out.put(&Line::Skipped(l)),
        }
    }
    out.put(&Line::Done);
    out.flush();
    // SAFETY: the pipe is ours; this waits until the other side has read everything.
    unsafe {
        let _ = FlushFileBuffers(pipe.0);
        let _ = DisconnectNamedPipe(pipe.0);
    }
    out.ok
}

// ---- the app's side --------------------------------------------------------------------------

#[derive(Default)]
pub struct Answer {
    pub items: HashMap<String, Size>,
    /// Volumes that could not be read this way.
    pub walk: Vec<char>,
}

#[derive(Debug, PartialEq)]
pub enum Failure {
    /// The user said no when Windows asked.
    Declined,
    Cancelled,
    Broken,
}

fn fresh_name() -> String {
    use std::hash::{BuildHasher, Hasher};
    let part = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    format!("{PIPE}{:016x}{:016x}", part(), part())
}

/// Talks to a copy that was started as `child` and serves a pipe of this name.
pub fn talk(child: &Handle, name: &str, letters: &[char], progress: &Progress) -> Result<Answer, Failure> {
    let path = format!(r"\\.\pipe\{name}");
    let started = Instant::now();
    let mut pipe = loop {
        // Reading and writing, without the right to open another end.
        if let Ok(f) = std::fs::OpenOptions::new().access_mode(FILE_GENERIC_READ.0 | FILE_WRITE_DATA.0).open(&path) {
            break f;
        }
        // SAFETY: the handle is alive.
        let gone = unsafe { WaitForSingleObject(child.0, 40) } == WAIT_OBJECT_0;
        if gone || started.elapsed() > Duration::from_secs(20) || progress.cancel.load(Ordering::Relaxed) {
            return Err(Failure::Broken);
        }
    };
    let mut server = 0;
    // SAFETY: both handles are alive. The other end has to be the copy we started.
    let ours = unsafe { GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle()), &mut server).is_ok() && server == GetProcessId(child.0) };
    let request: String = letters.iter().chain(['\n'].iter()).collect();
    if !ours || pipe.write_all(request.as_bytes()).is_err() {
        return Err(Failure::Broken);
    }
    let (mut buf, mut chunk) = (Vec::new(), vec![0u8; 64 << 10]);
    let mut a = Answer::default();
    loop {
        if progress.cancel.load(Ordering::Relaxed) {
            return Err(Failure::Cancelled);
        }
        let n = pipe.read(&mut chunk).ok().filter(|n| *n > 0).ok_or(Failure::Broken)?;
        buf.extend_from_slice(&chunk[..n]);
        let mut at = 0;
        while let Some((line, used)) = Line::read(&buf[at..]).map_err(|_| Failure::Broken)? {
            at += used;
            match line {
                Line::Item(path, size) => {
                    if !path.chars().next().is_some_and(|l| letters.contains(&l)) {
                        return Err(Failure::Broken);
                    }
                    a.items.insert(path, size);
                }
                Line::Progress { files, bytes } => {
                    progress.files.store(files, Ordering::Relaxed);
                    progress.bytes.store(bytes, Ordering::Relaxed);
                }
                Line::Skipped(l) => a.walk.push(l),
                Line::Done => return Ok(a),
            }
        }
        buf.drain(..at);
    }
}

/// Has a copy with administrator rights read these volumes, after Windows asked the user.
pub fn ask(letters: &[char], progress: &Progress) -> Result<Answer, Failure> {
    let name = fresh_name();
    let child = elevate::spawn(&["--admin", "mft", &name]).ok_or(Failure::Declined)?;
    talk(&child, &name, letters, progress)
}
