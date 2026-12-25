//! RAM figures, trimming and low-power mode for other processes.

use super::Handle;
use windows::Win32::Foundation::{FILETIME, HANDLE};
use windows::Win32::System::ProcessStatus::{EmptyWorkingSet, GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Memory {
    pub total: u64,
    pub available: u64,
    /// File cache Windows keeps around and gives back on demand.
    pub cached: u64,
    /// Percent in use.
    pub load: u8,
}

impl Memory {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.available)
    }
}

pub fn read() -> Memory {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let mut p = PERFORMANCE_INFORMATION { cb: size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
    // SAFETY: both structs carry their size.
    unsafe {
        if GlobalMemoryStatusEx(&mut m).is_err() {
            return Memory::default();
        }
        let _ = GetPerformanceInfo(&mut p, p.cb);
    }
    let total = m.ullTotalPhys.max(1);
    let available = m.ullAvailPhys.min(total);
    Memory {
        total,
        available,
        cached: (p.SystemCache as u64 * p.PageSize as u64).min(available),
        load: ((total - available) as f64 / total as f64 * 100.0).round() as u8,
    }
}

/// A waitable Windows low-memory signal. The threshold sampler also works without it.
pub fn low_signal() -> Option<Handle> {
    use windows::Win32::System::Memory::{CreateMemoryResourceNotification, LowMemoryResourceNotification};
    // SAFETY: returns an owned kernel handle or a failed result.
    Handle::ok(unsafe { CreateMemoryResourceNotification(LowMemoryResourceNotification) })
}

/// Opens a process and makes sure the PID was not recycled since we last looked.
pub fn open_same(pid: u32, created: u64, access: PROCESS_ACCESS_RIGHTS) -> Option<Handle> {
    // SAFETY: plain call; the handle is owned below.
    let h = Handle::ok(unsafe { OpenProcess(access | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) })?;
    (created_at(h.0) == Some(created)).then_some(h)
}

fn created_at(h: HANDLE) -> Option<u64> {
    let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: valid out pointers.
    unsafe { GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) }.ok()?;
    Some(((c.dwHighDateTime as u64) << 32) | c.dwLowDateTime as u64)
}

/// Asks Windows to page out what an idle process is not using.
pub fn trim(pid: u32, created: u64) -> bool {
    match open_same(pid, created, PROCESS_SET_QUOTA) {
        // SAFETY: handle has the needed rights.
        Some(h) => unsafe { EmptyWorkingSet(h.0) }.is_ok(),
        None => false,
    }
}

/// Measure on the same process handle before and after. Exclude unrelated changes
/// elsewhere in the system from the amount attributed to this operation.
pub fn trim_measured(pid: u32, created: u64) -> Option<u64> {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    let h = open_same(pid, created, PROCESS_SET_QUOTA | PROCESS_QUERY_INFORMATION | PROCESS_VM_READ)?;
    let resident = || -> Option<u64> {
        let mut info = PROCESS_MEMORY_COUNTERS { cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
        // SAFETY: the handle and output buffer live for each call.
        unsafe { GetProcessMemoryInfo(h.0, &mut info, info.cb) }.ok()?;
        Some(info.WorkingSetSize as u64)
    };
    let before = resident()?;
    if before < 4 << 20 {
        return None;
    }
    // SAFETY: the handle has quota and query rights and the PID was checked above.
    unsafe { EmptyWorkingSet(h.0) }.ok()?;
    Some(before.saturating_sub(resident().unwrap_or(before)))
}

/// Low power (EcoQoS) and low memory priority for background work, or back to normal.
pub fn set_eco(pid: u32, created: u64, on: bool) -> bool {
    let Some(h) = open_same(pid, created, PROCESS_SET_INFORMATION) else { return false };
    let power = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        // A zero mask hands the decision back to Windows.
        ControlMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
        StateMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
    };
    let mem = MEMORY_PRIORITY_INFORMATION { MemoryPriority: if on { MEMORY_PRIORITY_LOW } else { MEMORY_PRIORITY_NORMAL } };
    // SAFETY: sizes match the structs.
    unsafe {
        let a = SetProcessInformation(
            h.0,
            ProcessPowerThrottling,
            &power as *const _ as *const _,
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
        let b = SetProcessInformation(
            h.0,
            ProcessMemoryPriority,
            &mem as *const _ as *const _,
            size_of::<MEMORY_PRIORITY_INFORMATION>() as u32,
        );
        a.is_ok() || b.is_ok()
    }
}

/// Gives back our own idle memory once the window is gone.
pub fn trim_self() {
    // SAFETY: pseudo handle to the current process.
    unsafe {
        let _ = EmptyWorkingSet(GetCurrentProcess());
    }
}
