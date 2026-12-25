//! Messages from background work to the window.

use super::Page;
use crate::core::apps::{Group, Hog};
use crate::core::dock;
use crate::core::growth::Growth;
use crate::core::journal::Record;
use crate::sys::battery::{Battery, Mode, Ssd};
use crate::sys::disk::Drive;
use crate::sys::icons::Pixels;
use crate::sys::installed::App as Program;
use crate::sys::junk::Tally;
use crate::sys::memory::Memory;
use crate::sys::organizer::{Job, Outcome};
use crate::sys::sensors::Reading;
use crate::sys::startup;
use crate::sys::twins::Spare;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_MAIL: u32 = WM_APP + 1;
pub const WM_TRAY: u32 = WM_APP + 2;
pub const WM_SHOW: u32 = WM_APP + 3;

/// Something the user may want to start again after we closed it.
#[derive(Clone, Debug, PartialEq)]
pub struct Closed {
    pub name: String,
    /// Path, or a `shell:` address for Store apps.
    pub target: String,
}

#[derive(Clone, Debug, Default)]
pub struct Live {
    pub memory: Memory,
    pub cpu: f32,
    pub battery: Option<Battery>,
    pub drives: Vec<Drive>,
    /// Only present when processes were listed this time.
    pub groups: Option<Arc<Vec<Group>>>,
    /// Name, key and bytes gained.
    pub leak: Option<(String, String, u64)>,
    /// A background app that has kept the processor busy for a long time.
    pub hog: Option<Hog>,
    /// Percent of the last week's use spent short of memory.
    pub short: Option<u8>,
    /// Handed back automatically today.
    pub freed_today: u64,
    /// Keys of apps currently on low power.
    pub eco: Arc<Vec<String>>,
}

#[derive(Clone, Debug, Default)]
pub struct Power {
    pub battery: Option<Battery>,
    pub mode: Option<Mode>,
    pub ssd: Option<Ssd>,
    pub uptime: i64,
}

pub enum Msg {
    Live(Box<Live>),
    /// What the sensors say, once a second while their page is open.
    Vitals(Box<Reading>),
    Optimized {
        freed: u64,
        trimmed: usize,
        closed: Vec<Closed>,
    },
    Closed {
        done: Vec<Closed>,
        failed: usize,
        freed: u64,
    },
    Junk(&'static str, Tally),
    Cleaned {
        bytes: u64,
        declined: bool,
    },
    Growth(Box<Growth>),
    /// Second copies of large files.
    Spares(Arc<std::sync::atomic::AtomicBool>, Vec<Spare>),
    ScanEnded,
    Mess(String, usize),
    Analysed(String, Option<Box<Job>>),
    Sorted(Outcome),
    /// Done by the weekly schedule: folder and number of files.
    AutoSorted(String, usize),
    Undone(usize, usize),
    History(Vec<Record>),
    Installed(Vec<Program>),
    Startup(Vec<startup::Entry>),
    StartupFailed(String),
    Power(Power),
    Icon(String, Option<Pixels>),
    Folder(String),
    Trashed(Vec<(String, u64, bool)>),
    /// Where the Dock's program is, what it is doing, and how many changes had been made when
    /// it was asked.
    Dock(Option<String>, Option<dock::State>, u64),
    DockRefused(dock::Outcome),
    /// Something happened while nobody was looking.
    Notice(Notice),
}

/// A word in the notification area and where a click on it leads.
#[derive(Clone, Debug)]
pub struct Notice {
    pub title: String,
    pub text: String,
    pub page: Page,
    pub tab: Option<usize>,
    /// Drive to show on the map.
    pub drive: Option<char>,
}

impl Notice {
    pub fn new(title: String, text: String, page: Page) -> Notice {
        Notice { title, text, page, tab: None, drive: None }
    }
    pub fn at(self, tab: usize) -> Notice {
        Notice { tab: Some(tab), ..self }
    }
}

static WINDOW: AtomicIsize = AtomicIsize::new(0);

pub fn set_window(h: HWND) {
    WINDOW.store(h.0 as isize, Ordering::Release);
}
pub fn window() -> Option<HWND> {
    let h = WINDOW.load(Ordering::Acquire);
    (h != 0).then_some(HWND(h as *mut _))
}

#[derive(Clone)]
pub struct Mail(Sender<Msg>);

impl Mail {
    pub fn new(tx: Sender<Msg>) -> Mail {
        Mail(tx)
    }
    pub fn send(&self, m: Msg) {
        if self.0.send(m).is_ok() {
            if let Some(h) = window() {
                // SAFETY: posting to our own window; a stale handle only fails.
                unsafe {
                    let _ = PostMessageW(Some(h), WM_MAIL, WPARAM(0), LPARAM(0));
                }
            }
        }
    }
}
