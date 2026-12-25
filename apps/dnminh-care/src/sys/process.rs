//! One cheap system call lists every process; details are resolved once and remembered.

use super::{audio, desktop, files, from_wide, Handle, W};
use crate::core::apps::{self, Group, Proc};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;
use windows::core::PWSTR;
use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
use windows::Win32::Foundation::{ERROR_INVALID_PARAMETER, ERROR_SUCCESS, STATUS_INFO_LENGTH_MISMATCH, STILL_ACTIVE, UNICODE_STRING};
use windows::Win32::Storage::Packaging::Appx::{GetApplicationUserModelId, GetPackageFamilyName};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::*;

/// Layout of SYSTEM_PROCESS_INFORMATION as Windows has filled it since Vista.
#[repr(C)]
struct Row {
    next: u32,
    threads: u32,
    private_ws: i64,
    _hard_faults: u32,
    _threads_high: u32,
    _cycles: u64,
    created: i64,
    user: i64,
    kernel: i64,
    name: UNICODE_STRING,
    _priority: i32,
    pid: usize,
    ppid: usize,
    _handles: u32,
    session: u32,
    _key: usize,
    _peak_virtual: usize,
    _virtual: usize,
    _faults: u32,
    _peak_ws: usize,
    ws: usize,
    _quota: [usize; 4],
    _pagefile: usize,
    _peak_pagefile: usize,
    _private: usize,
    _ops: [i64; 3],
    read: i64,
    write: i64,
    _other: i64,
}

#[repr(C)]
struct ThreadRow {
    _times: [i64; 3],
    _wait: u32,
    _start: usize,
    _ids: [usize; 2],
    _prio: [i32; 2],
    _switches: u32,
    state: u32,
    reason: u32,
}
const WAITING: u32 = 5;
const SUSPENDED: u32 = 5;

struct Raw {
    pid: u32,
    ppid: u32,
    session: u32,
    created: u64,
    time: u64,
    io: u64,
    memory: u64,
    suspended: bool,
    name: String,
}

fn raw_list() -> Vec<Raw> {
    let mut size = 512 * 1024usize;
    // u64 elements keep the buffer aligned for the structs inside.
    let mut buf: Vec<u64>;
    loop {
        buf = vec![0; size / 8];
        let mut need = 0u32;
        // SAFETY: buffer length is passed along.
        let st = unsafe { NtQuerySystemInformation(SystemProcessInformation, buf.as_mut_ptr() as *mut _, size as u32, &mut need) };
        if st == STATUS_INFO_LENGTH_MISMATCH && size < 64 << 20 {
            size = (need as usize + 128 * 1024).max(size * 2);
            continue;
        }
        if st.is_err() {
            return vec![];
        }
        break;
    }
    let base = buf.as_ptr() as *const u8;
    let end = buf.len() * 8;
    let mut out = Vec::with_capacity(300);
    let mut at = 0usize;
    while at + size_of::<Row>() <= end {
        // SAFETY: offsets come from Windows and are checked against the buffer. Rows are copied out
        // because nothing promises their alignment.
        let (r, asleep) = unsafe {
            let p = base.add(at);
            let r = std::ptr::read_unaligned(p as *const Row);
            let n = r.threads as usize;
            let t = p.add(size_of::<Row>()) as *const ThreadRow;
            let fits = n > 0 && at + size_of::<Row>() + n * size_of::<ThreadRow>() <= end;
            let frozen = |k: usize| {
                let t = std::ptr::read_unaligned(t.add(k));
                t.state == WAITING && t.reason == SUSPENDED
            };
            (r, fits && (0..n).all(frozen))
        };
        let name = if r.name.Buffer.is_null() {
            String::new()
        } else {
            // SAFETY: the string points into our buffer.
            unsafe { String::from_utf16_lossy(std::slice::from_raw_parts(r.name.Buffer.0, r.name.Length as usize / 2)) }
        };
        out.push(Raw {
            pid: r.pid as u32,
            ppid: r.ppid as u32,
            session: r.session,
            created: r.created as u64,
            time: (r.user + r.kernel) as u64,
            io: (r.read + r.write) as u64,
            memory: if r.private_ws > 0 { r.private_ws as u64 } else { r.ws as u64 },
            suspended: asleep,
            name,
        });
        if r.next == 0 {
            break;
        }
        at += r.next as usize;
    }
    out
}

/// What we know about a program file.
#[derive(Default)]
struct Exe {
    description: String,
    company: String,
}

struct Detail {
    path: String,
    package: String,
    exe: Rc<Exe>,
}

struct Last {
    time: u64,
    io: u64,
    detail: Rc<Detail>,
}

/// Lists processes and turns counters into rates.
pub struct Sampler {
    last: HashMap<(u32, u64), Last>,
    exes: HashMap<String, Rc<Exe>>,
    at: Option<Instant>,
    cpus: f64,
    pub session: u32,
    windir: String,
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}

impl Sampler {
    pub fn new() -> Sampler {
        let mut session = 1;
        // SAFETY: valid out pointer.
        unsafe {
            let _ = ProcessIdToSessionId(GetCurrentProcessId(), &mut session);
        }
        Sampler {
            last: HashMap::new(),
            exes: HashMap::new(),
            at: None,
            cpus: std::thread::available_parallelism().map_or(4.0, |n| n.get() as f64),
            session,
            windir: super::windir(),
        }
    }

    pub fn processes(&mut self) -> Vec<Proc> {
        let raw = raw_list();
        let secs = self.at.map_or(0.0, |t| t.elapsed().as_secs_f64());
        self.at = Some(Instant::now());
        let windows = desktop::windows();
        let front = desktop::foreground_pid();
        let sound = audio::active();

        let mut next = HashMap::with_capacity(raw.len());
        let mut out = Vec::with_capacity(raw.len());
        for r in raw {
            if r.pid == 0 {
                continue;
            }
            let id = (r.pid, r.created);
            let before = self.last.remove(&id);
            let (cpu, io) = match &before {
                Some(b) if secs > 0.05 => {
                    (r.time.saturating_sub(b.time) as f64 / 1e7 / secs / self.cpus * 100.0, r.io.saturating_sub(b.io) as f64 / secs)
                }
                _ => (0.0, 0.0),
            };
            let detail = match before {
                Some(b) => b.detail,
                None => match self.detail(r.pid) {
                    Some(d) => Rc::new(d),
                    None => continue,
                },
            };
            let w = windows.get(&r.pid);
            out.push(Proc {
                pid: r.pid,
                ppid: r.ppid,
                session: r.session,
                name: if r.name.is_empty() { "System".into() } else { r.name },
                path: detail.path.clone(),
                description: detail.exe.description.clone(),
                company: detail.exe.company.clone(),
                package: detail.package.clone(),
                created: r.created,
                memory: r.memory,
                cpu: cpu as f32,
                io: io as u64,
                foreground: Some(r.pid) == front,
                window: w.is_some(),
                minimized: w.is_some_and(|w| w.minimized),
                audio: sound.playing.contains(&r.pid),
                microphone: sound.recording.contains(&r.pid),
                suspended: r.suspended,
            });
            next.insert(id, Last { time: r.time, io: r.io, detail });
        }
        self.last = next;
        // Forget programs that are no longer running.
        self.exes.retain(|_, e| Rc::strong_count(e) > 1);
        out
    }

    /// When the desktop of this session came up, in 100 ns ticks since 1601. Other people's
    /// desktops cannot be read without rights, so they do not count.
    pub fn shell_born(&self) -> Option<u64> {
        let shell = |l: &Last| l.detail.path.to_lowercase().ends_with("\\explorer.exe");
        self.last.iter().filter(|(_, l)| shell(l)).map(|(id, _)| id.1).min()
    }

    /// Processor milliseconds used and bytes moved so far by a process seen in the last reading.
    pub fn spent(&self, pid: u32, created: u64) -> Option<(u64, u64)> {
        self.last.get(&(pid, created)).map(|l| (l.time / 10_000, l.io))
    }

    /// None when the process has ended in the meantime.
    fn detail(&mut self, pid: u32) -> Option<Detail> {
        let (path, package, aumid) = identity(pid)?;
        let exe = if path.is_empty() {
            Rc::default()
        } else if let Some(e) = self.exes.get(&path) {
            e.clone()
        } else {
            let v = files::version(&path);
            let shown = (!aumid.is_empty()).then(|| app_name(&aumid)).flatten();
            let e = Rc::new(Exe { description: shown.unwrap_or(v.description), company: v.company });
            self.exes.insert(path.clone(), e.clone());
            e
        };
        Some(Detail { path, package, exe })
    }

    /// Processes grouped into apps.
    pub fn groups(&mut self, kept: &dyn Fn(&str) -> bool, unused: &dyn Fn(&str) -> Option<i64>) -> Vec<Group> {
        let p = self.processes();
        apps::group(
            &p,
            &apps::Context {
                windir: self.windir.clone(),
                // SAFETY: no arguments.
                own_pid: unsafe { GetCurrentProcessId() },
                session: self.session,
                kept,
                unused,
            },
        )
    }
}

/// Path and Store package family of a process; empty when Windows keeps them to itself, None
/// when the process is gone.
fn identity(pid: u32) -> Option<(String, String, String)> {
    let (mut path, mut package, mut aumid) = (String::new(), String::new(), String::new());
    // SAFETY: handle is owned; buffers carry their length.
    unsafe {
        let h = match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(h) => Handle(h),
            Err(e) if e.code() == ERROR_INVALID_PARAMETER.to_hresult() => return None,
            Err(_) => return Some((path, package, aumid)),
        };
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        if QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok() {
            path = from_wide(&b[..n as usize]);
        } else {
            let mut code = 0;
            if GetExitCodeProcess(h.0, &mut code).is_ok() && code != STILL_ACTIVE.0 as u32 {
                return None;
            }
        }
        let mut b = [0u16; 256];
        let mut n = b.len() as u32;
        if GetPackageFamilyName(h.0, &mut n, Some(PWSTR(b.as_mut_ptr()))) == ERROR_SUCCESS {
            package = from_wide(&b);
            let mut n = b.len() as u32;
            if GetApplicationUserModelId(h.0, &mut n, Some(PWSTR(b.as_mut_ptr()))) == ERROR_SUCCESS {
                aumid = from_wide(&b);
            }
        }
    }
    Some((path, package, aumid))
}

/// The key `apps::Group` uses for a process that leads its own group.
pub fn key_of(pid: u32) -> Option<String> {
    let (path, package, _) = identity(pid)?;
    let k = if package.is_empty() { path } else { package };
    (!k.is_empty()).then(|| k.to_lowercase())
}

/// Start-menu name of a Store app.
pub fn app_name(aumid: &str) -> Option<String> {
    use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY};
    let w = W::new(&format!(r"shell:AppsFolder\{aumid}"));
    // SAFETY: COM is initialised by the calling thread.
    unsafe {
        let i: IShellItem = SHCreateItemFromParsingName(w.p(), None).ok()?;
        let s = super::take_pwstr(i.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?);
        (!s.is_empty()).then_some(s)
    }
}

/// Closes a background app: asks politely first, then ends what is left.
/// Apps with visible windows are only asked, so unsaved work gets its usual prompt.
pub fn close(pids: &[(u32, u64)], force: bool) -> bool {
    desktop::ask_to_close(pids, force);
    let left = |wait: u32| -> Vec<Handle> {
        let open: Vec<Handle> = pids
            .iter()
            .filter_map(|&(p, c)| {
                super::memory::open_same(p, c, PROCESS_SYNCHRONIZE | PROCESS_TERMINATE)
                    .or_else(|| super::memory::open_same(p, c, PROCESS_SYNCHRONIZE))
            })
            .collect();
        let start = Instant::now();
        open.into_iter()
            .filter(|h| {
                let ms = wait.saturating_sub(start.elapsed().as_millis() as u32);
                // SAFETY: handle has SYNCHRONIZE.
                unsafe { WaitForSingleObject(h.0, ms).0 != 0 }
            })
            .collect()
    };
    let rest = left(if force { 2500 } else { 1500 });
    if rest.is_empty() || !force {
        return rest.is_empty();
    }
    for h in &rest {
        // SAFETY: handle has TERMINATE when Windows granted it.
        unsafe {
            let _ = TerminateProcess(h.0, 0);
        }
    }
    left(1500).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_layout_matches_windows() {
        // Offsets documented for 64-bit Windows.
        assert_eq!(std::mem::offset_of!(Row, name), 56);
        assert_eq!(std::mem::offset_of!(Row, pid), 80);
        assert_eq!(std::mem::offset_of!(Row, ws), 144);
        assert_eq!(size_of::<Row>(), 256);
        assert_eq!(size_of::<ThreadRow>(), 80);
    }
}
