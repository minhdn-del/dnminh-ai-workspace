//! What the machine reports about itself: temperatures, processor speed, graphics load,
//! disk and network traffic.
//!
//! Everything is read the way Task Manager reads it, without a driver and without
//! administrator rights. A machine that does not publish a figure simply has none.

use super::reg::{Key, HKLM};
use super::{from_wide, Handle, W};
use crate::core::vitals;
use std::time::Instant;
use windows::core::{w, GUID, PCWSTR};
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::{DEVPKEY_Device_PowerData, DEVPROPTYPE};
use windows::Win32::Foundation::{DEVPROPKEY, LUID};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::Win32::System::Ioctl::{DISK_PERFORMANCE, IOCTL_DISK_PERFORMANCE};
use windows::Win32::System::Performance::*;
use windows::Win32::System::Power::{PowerDeviceD3, CM_POWER_DATA};
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gpu {
    pub name: String,
    /// Percent of the busiest engine, as Task Manager shows it.
    pub load: f32,
    pub celsius: Option<f32>,
    /// Memory of its own in use and in all; nothing for chips that borrow the machine's.
    pub used: u64,
    pub total: u64,
    /// Borrowed from the machine's memory.
    pub shared: u64,
    /// Turns per minute, where the driver says.
    pub fan: u32,
    /// Switched off by Windows because nobody needs it.
    pub asleep: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub cpu_celsius: Option<f32>,
    /// Speed the processor runs at right now.
    pub cpu_mhz: Option<u32>,
    pub gpus: Vec<Gpu>,
    /// Bytes read and written per second, and percent of the time the busiest disk worked.
    pub disk: Option<(u64, u64, f32)>,
    /// Bytes received and sent per second.
    pub net: Option<(u64, u64)>,
}

/// Name of the processor and the speed it is sold with, in MHz.
pub fn chip() -> (String, u32) {
    let k = Key::read(HKLM, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0");
    let name = k.as_ref().and_then(|k| k.string("ProcessorNameString")).unwrap_or_default();
    (vitals::chip_name(&name), k.and_then(|k| k.dword("~MHz")).unwrap_or(0))
}

// ---- counters Windows keeps in the kernel ------------------------------------------------

const FMT_DOUBLE_UNCAPPED: PDH_FMT = PDH_FMT(0x0200 | 0x8000);

struct Counters {
    query: PDH_HQUERY,
    /// Thermal zones, and how many tenths of a kelvin one unit of the counter is.
    zones: Option<(PDH_HCOUNTER, f64)>,
    /// Percent of the nominal speed; above 100 while boosting.
    speed: Option<PDH_HCOUNTER>,
}

impl Counters {
    fn open() -> Option<Counters> {
        let mut query = PDH_HQUERY::default();
        // SAFETY: valid out pointer; the query is closed in Drop.
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != 0 {
            return None;
        }
        let add = |path: PCWSTR| {
            let mut c = PDH_HCOUNTER::default();
            // SAFETY: the query is open and the path is a constant.
            (unsafe { PdhAddEnglishCounterW(query, path, 0, &mut c) } == 0).then_some(c)
        };
        let zones = add(w!(r"\Thermal Zone Information(*)\High Precision Temperature"))
            .map(|c| (c, 1.0))
            .or_else(|| add(w!(r"\Thermal Zone Information(*)\Temperature")).map(|c| (c, 10.0)));
        let speed = add(w!(r"\Processor Information(_Total)\% Processor Performance"));
        let c = Counters { query, zones, speed };
        if c.zones.is_none() && c.speed.is_none() {
            return None;
        }
        c.collect();
        Some(c)
    }

    fn collect(&self) {
        // SAFETY: the query is open.
        unsafe {
            PdhCollectQueryData(self.query);
        }
    }

    fn zones(&self) -> Vec<(String, f32)> {
        let Some((counter, scale)) = self.zones else { return vec![] };
        let (mut bytes, mut count) = (0u32, 0u32);
        // SAFETY: without a buffer the call only says how much room it needs.
        let first = unsafe { PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, None) };
        if first != PDH_MORE_DATA || bytes == 0 {
            return vec![];
        }
        // The names follow the items in the same block, so it is sized in bytes and aligned for the items.
        let mut block = vec![0u64; (bytes as usize).div_ceil(8) + 8];
        bytes = (block.len() * 8) as u32;
        let items = block.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        // SAFETY: the block is as large as announced.
        if unsafe { PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, Some(items)) } != 0 {
            return vec![];
        }
        (0..count as usize)
            .filter_map(|i| {
                // SAFETY: PDH filled `count` items; their names point into the same block.
                unsafe {
                    let it = &*items.add(i);
                    let ok = matches!(it.FmtValue.CStatus, PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA) && !it.szName.is_null();
                    ok.then(|| (it.szName.to_string().unwrap_or_default(), vitals::celsius(it.FmtValue.Anonymous.doubleValue * scale)))
                }
            })
            .collect()
    }

    fn speed(&self) -> Option<f64> {
        let mut v = PDH_FMT_COUNTERVALUE::default();
        // SAFETY: valid out pointer. The first reading has nothing to compare with and fails.
        let ok = unsafe { PdhGetFormattedCounterValue(self.speed?, FMT_DOUBLE_UNCAPPED, None, &mut v) } == 0;
        // SAFETY: a double was asked for.
        (ok && matches!(v.CStatus, PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA)).then_some(unsafe { v.Anonymous.doubleValue })
    }
}

impl Drop for Counters {
    fn drop(&mut self) {
        // SAFETY: opened in `open`.
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}

// ---- graphics ----------------------------------------------------------------------------

/// A question to the graphics kernel, with room to spare should a later Windows answer with more.
#[repr(C)]
struct Ask {
    q: D3DKMT_QUERYSTATISTICS,
    spare: [u64; 128],
}

fn stats(luid: LUID, kind: D3DKMT_QUERYSTATISTICS_TYPE, id: u32) -> Option<Box<Ask>> {
    // SAFETY: plain data for which all zeroes is a valid value.
    let mut a: Box<Ask> = Box::new(unsafe { std::mem::zeroed() });
    a.q.Type = kind;
    a.q.AdapterLuid = luid;
    // Engines and memory segments are both asked for by number, in the same place.
    a.q.Anonymous.QueryNode = D3DKMT_QUERYSTATISTICS_QUERY_NODE { NodeId: id };
    // SAFETY: the structure is the one the call expects, and larger.
    unsafe { D3DKMTQueryStatistics(&a.q) }.is_ok().then_some(a)
}

fn info<T>(adapter: u32, kind: KMTQUERYADAPTERINFOTYPE, out: &mut T) -> bool {
    let mut q = D3DKMT_QUERYADAPTERINFO {
        hAdapter: adapter,
        Type: kind,
        pPrivateDriverData: out as *mut T as *mut _,
        PrivateDriverDataSize: size_of::<T>() as u32,
    };
    // SAFETY: the buffer is the structure that belongs to this kind of question, with its size.
    unsafe { D3DKMTQueryAdapterInfo(&mut q) }.is_ok()
}

/// One property of a device, as plain bytes. Asking does not wake the device.
fn property<T: Default>(node: u32, key: &DEVPROPKEY) -> Option<T> {
    let (mut kind, mut n, mut out) = (DEVPROPTYPE::default(), size_of::<T>() as u32, T::default());
    // SAFETY: the buffer is as large as announced; both uses hold plain numbers only.
    let r = unsafe { CM_Get_DevNode_PropertyW(node, key, &mut kind, Some(&mut out as *mut T as *mut u8), &mut n, 0) };
    (r == CR_SUCCESS && n as usize == size_of::<T>()).then_some(out)
}

/// Where a graphics chip sits in the device tree.
fn node_of(luid: LUID) -> Option<u32> {
    const CLASS: PCWSTR = w!("{4d36e968-e325-11ce-bfc1-08002be10318}");
    const GPU_LUID: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x60b193cb_5276_4d0f_96fc_f173abad3ec6), pid: 2 };
    let flags = CM_GETIDLIST_FILTER_CLASS | CM_GETIDLIST_FILTER_PRESENT;
    let mut n = 0;
    let mut ids = Vec::new();
    // SAFETY: the list is as long as Windows said it has to be.
    unsafe {
        if CM_Get_Device_ID_List_SizeW(&mut n, CLASS, flags) == CR_SUCCESS {
            ids = vec![0u16; n as usize];
            if CM_Get_Device_ID_ListW(CLASS, &mut ids, flags) != CR_SUCCESS {
                ids.clear();
            }
        }
    }
    let wanted = (luid.HighPart as u32 as u64) << 32 | luid.LowPart as u64;
    ids.split_inclusive(|c| *c == 0).filter(|id| id.len() > 1).find_map(|id| {
        let mut node = 0;
        // SAFETY: every name in the list ends with a zero.
        let found = unsafe { CM_Locate_DevNodeW(&mut node, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) } == CR_SUCCESS;
        (found && property::<u64>(node, &GPU_LUID) == Some(wanted)).then_some(node)
    })
}

struct Card {
    handle: u32,
    luid: LUID,
    name: String,
    engines: u32,
    segments: u32,
    /// Memory of its own, to put the strongest chip first.
    own: u64,
    /// How long each engine had run at the last reading, in 100 ns.
    ran: Vec<Option<i64>>,
    /// Its device, for the second chip of a laptop: the only kind that is switched off when idle.
    node: Option<u32>,
    awake: vitals::Awake,
}

impl Drop for Card {
    fn drop(&mut self) {
        // SAFETY: the handle came from the enumeration and is closed once.
        unsafe {
            let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: self.handle });
        }
    }
}

impl Card {
    /// Only real chips that draw: no software renderer, no virtual screen.
    fn open(a: &D3DKMT_ADAPTERINFO) -> Option<Card> {
        let mut card = Card {
            handle: a.hAdapter,
            luid: a.AdapterLuid,
            name: String::new(),
            engines: 0,
            segments: 0,
            own: 0,
            ran: vec![],
            node: None,
            awake: Default::default(),
        };
        let mut kind = D3DKMT_ADAPTERTYPE::default();
        if !info(card.handle, KMTQAITYPE_ADAPTERTYPE, &mut kind) {
            return None;
        }
        // SAFETY: both members of the union are the same 32 bits.
        let bits = unsafe { kind.Anonymous.Value };
        let (renders, software, second, indirect) = (bits & 1 != 0, bits & 1 << 2 != 0, bits & 1 << 4 != 0, bits & 1 << 6 != 0);
        if !renders || software || indirect {
            return None;
        }
        let mut reg = D3DKMT_ADAPTERREGISTRYINFO::default();
        if !info(card.handle, KMTQAITYPE_ADAPTERREGISTRYINFO, &mut reg) {
            return None;
        }
        card.name = vitals::card_name(&from_wide(&reg.AdapterString));
        let all = stats(card.luid, D3DKMT_QUERYSTATISTICS_ADAPTER, 0)?;
        // SAFETY: the answer to this question is the adapter member.
        let i = unsafe { all.q.QueryResult.AdapterInformation };
        (card.engines, card.segments) = (i.NodeCount.min(64), i.NbSegments.min(32));
        card.ran = vec![None; card.engines as usize];
        card.own = card.memory().1;
        card.node = second.then(|| node_of(card.luid)).flatten();
        Some(card)
    }

    /// Own memory in use, own memory in all, and memory borrowed from the machine.
    fn memory(&self) -> (u64, u64, u64) {
        let (mut used, mut total, mut shared) = (0, 0, 0);
        for s in 0..self.segments {
            let Some(a) = stats(self.luid, D3DKMT_QUERYSTATISTICS_SEGMENT, s) else { continue };
            // SAFETY: the answer to this question is the segment member.
            let i = unsafe { a.q.QueryResult.SegmentInformation };
            if i.Aperture != 0 {
                shared += i.BytesResident;
            } else {
                used += i.BytesResident;
                total += i.CommitLimit;
            }
        }
        (used, total, shared)
    }

    fn read(&mut self, secs: f32) -> Gpu {
        let (used, total, shared) = self.memory();
        let asleep = self
            .node
            .and_then(|n| property::<CM_POWER_DATA>(n, &DEVPKEY_Device_PowerData))
            .is_some_and(|p| p.PD_MostRecentPowerState == PowerDeviceD3);
        let mut g = Gpu { name: self.name.clone(), used, total, shared, asleep, ..Default::default() };
        if self.node.is_some() && !self.awake.look(!asleep) {
            // The next difference has to start from a fresh reading.
            self.ran.fill(None);
            return g;
        }
        let mut perf = D3DKMT_ADAPTER_PERFDATA::default();
        if info(self.handle, KMTQAITYPE_ADAPTERPERFDATA, &mut perf) {
            // Tenths of a degree; a driver that does not measure leaves zero.
            g.celsius = (1..1500).contains(&perf.Temperature).then(|| perf.Temperature as f32 / 10.0);
            g.fan = if perf.FanRPM < 20_000 { perf.FanRPM } else { 0 };
        }
        let mut busiest = 0.0f32;
        for n in 0..self.engines {
            let Some(a) = stats(self.luid, D3DKMT_QUERYSTATISTICS_NODE, n) else { continue };
            // SAFETY: the answer to this question is the node member.
            let ran = unsafe { a.q.QueryResult.NodeInformation.GlobalInformation.RunningTime };
            if let (Some(before), true) = (self.ran[n as usize].replace(ran), secs > 0.0) {
                busiest = busiest.max((ran - before).max(0) as f32 / (secs * 1e7));
            }
        }
        g.load = (busiest * 100.0).min(100.0);
        g
    }
}

/// Graphics chips, the one with most memory of its own first.
fn cards(old: &mut [Card]) -> Vec<Card> {
    let mut list = [D3DKMT_ADAPTERINFO::default(); 32];
    let mut e = D3DKMT_ENUMADAPTERS2 { NumAdapters: list.len() as u32, pAdapters: list.as_mut_ptr() };
    // SAFETY: the buffer holds as many entries as announced.
    if unsafe { D3DKMTEnumAdapters2(&mut e) }.is_err() {
        return vec![];
    }
    let mut v: Vec<Card> = Vec::new();
    for a in &list[..(e.NumAdapters as usize).min(list.len())] {
        let same = |c: &Card| (c.luid.LowPart, c.luid.HighPart) == (a.AdapterLuid.LowPart, a.AdapterLuid.HighPart);
        match Card::open(a) {
            Some(c) if !v.iter().any(same) => v.push(c),
            // Listed twice, or not a chip we show: give the handle back.
            Some(_) => {}
            // SAFETY: the handle is ours and not kept.
            None => unsafe {
                let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: a.hAdapter });
            },
        }
    }
    // What was known about a chip before carries over, so its load shows no gap.
    for c in &mut v {
        let same = |o: &&mut Card| (o.luid.LowPart, o.luid.HighPart) == (c.luid.LowPart, c.luid.HighPart);
        if let Some(o) = old.iter_mut().find(same).filter(|o| o.ran.len() == c.ran.len()) {
            c.ran = std::mem::take(&mut o.ran);
            c.awake = o.awake;
        }
    }
    v.sort_by_key(|c| std::cmp::Reverse(c.own));
    v
}

// ---- disks and network -------------------------------------------------------------------

struct Disk {
    handle: Handle,
    last: Option<DISK_PERFORMANCE>,
}

fn disks() -> Vec<Disk> {
    (0..16)
        .filter_map(|i| {
            let name = W::new(&format!(r"\\.\PhysicalDrive{i}"));
            // SAFETY: asking for no access at all is enough to read the counters.
            let h =
                unsafe { CreateFileW(name.p(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None) };
            Some(Disk { handle: Handle::ok(h)?, last: None })
        })
        .collect()
}

impl Disk {
    /// Bytes read, bytes written and the share of time at work since the last call.
    fn read(&mut self) -> Option<(u64, u64, f32)> {
        let mut p = DISK_PERFORMANCE::default();
        let mut n = 0;
        // SAFETY: the buffer is the structure this request fills, with its size.
        unsafe {
            DeviceIoControl(
                self.handle.0,
                IOCTL_DISK_PERFORMANCE,
                None,
                0,
                Some(&mut p as *mut _ as *mut _),
                size_of::<DISK_PERFORMANCE>() as u32,
                Some(&mut n),
                None,
            )
            .ok()?;
        }
        let b = self.last.replace(p)?;
        let span = (p.QueryTime - b.QueryTime) as f32;
        let busy = if span > 0.0 { 1.0 - (p.IdleTime - b.IdleTime) as f32 / span } else { 0.0 };
        Some(((p.BytesRead - b.BytesRead).max(0) as u64, (p.BytesWritten - b.BytesWritten).max(0) as u64, busy.clamp(0.0, 1.0)))
    }
}

/// Bytes received and sent so far by the adapters that are real hardware. What passes a VPN or
/// a virtual switch is counted where it leaves the machine, so nothing is counted twice.
fn traffic() -> Option<(u64, u64)> {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    // SAFETY: Windows allocates the table; it is freed below.
    unsafe {
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return None;
        }
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let (mut down, mut up) = (0u64, 0u64);
        for r in rows {
            let f = r.InterfaceAndOperStatusFlags._bitfield;
            // Bits: hardware, filter, connector present.
            let real = f & 0b101 != 0 && f & 0b010 == 0;
            let loopback = r.Type == 24;
            if real && !loopback && r.OperStatus.0 == 1 {
                down += r.InOctets;
                up += r.OutOctets;
            }
        }
        FreeMibTable(table as *const _);
        Some((down, up))
    }
}

// ---- all of it ---------------------------------------------------------------------------

pub struct Sensors {
    counters: Option<Counters>,
    /// Nominal speed of the processor.
    mhz: u32,
    cards: Vec<Card>,
    listed: Instant,
    disks: Vec<Disk>,
    net: Option<(u64, u64)>,
    at: Option<Instant>,
}

impl Sensors {
    pub fn new() -> Sensors {
        Sensors {
            counters: Counters::open(),
            mhz: chip().1,
            cards: cards(&mut []),
            listed: Instant::now(),
            disks: disks(),
            net: None,
            at: None,
        }
    }

    /// Speeds are differences, so the first reading has none; names and temperatures it has.
    pub fn read(&mut self) -> Reading {
        let now = Instant::now();
        let secs = self.at.replace(now).map_or(0.0, |t| now.duration_since(t).as_secs_f32());
        let mut r = Reading::default();
        if let Some(c) = &self.counters {
            c.collect();
            r.cpu_celsius = vitals::processor_zone(&c.zones());
            r.cpu_mhz = c.speed().filter(|p| self.mhz > 0 && (1.0..1000.0).contains(p)).map(|p| (self.mhz as f64 * p / 100.0) as u32);
        }
        // A dock or a driver update changes the list; look again now and then.
        if now.duration_since(self.listed).as_secs() >= 60 {
            self.listed = now;
            self.cards = cards(&mut self.cards);
        }
        r.gpus = self.cards.iter_mut().map(|c| c.read(secs)).collect();
        let mut seen = false;
        let (mut read, mut written, mut busy) = (0u64, 0u64, 0f32);
        for d in &mut self.disks {
            if let Some((a, b, c)) = d.read() {
                (read, written, busy, seen) = (read + a, written + b, busy.max(c), true);
            }
        }
        if seen && secs > 0.0 {
            r.disk = Some(((read as f32 / secs) as u64, (written as f32 / secs) as u64, busy * 100.0));
        }
        let net = traffic();
        if let (Some(b), Some(n), true) = (self.net, net, secs > 0.0) {
            r.net = Some((vitals::rate(b.0, n.0, secs), vitals::rate(b.1, n.1, secs)));
        }
        self.net = net;
        r
    }
}

impl Default for Sensors {
    fn default() -> Self {
        Sensors::new()
    }
}
