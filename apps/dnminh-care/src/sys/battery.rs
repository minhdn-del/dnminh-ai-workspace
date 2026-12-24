//! Battery wear and draw, power mode, SSD wear and time since the last real restart.

use super::{Handle, W};
use std::sync::OnceLock;
use windows::core::{s, w, GUID};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Power::*;
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Battery {
    /// Charge in percent.
    pub percent: u8,
    pub plugged: bool,
    pub charging: bool,
    /// Watts flowing out while discharging, or in while charging.
    pub watts: Option<f32>,
    /// Seconds until empty.
    pub left: Option<i64>,
    /// Capacity today and when new, in mWh.
    pub full: u32,
    pub design: u32,
    pub cycles: u32,
}

impl Battery {
    /// Share of the original capacity that is left.
    pub fn health(&self) -> Option<u8> {
        // Firmware sometimes reports nonsense; show nothing rather than a wrong figure.
        if self.design < 5_000 || self.full < 500 {
            return None;
        }
        let h = self.full as f64 / self.design as f64 * 100.0;
        (5.0..=130.0).contains(&h).then(|| h.round().min(100.0) as u8)
    }
}

/// Cheap: percent and whether the charger is in. None on machines without a battery.
pub fn quick() -> Option<Battery> {
    let mut s = SYSTEM_POWER_STATUS::default();
    // SAFETY: valid out pointer.
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    const NO_BATTERY: u8 = 128;
    if s.BatteryFlag != 255 && s.BatteryFlag & NO_BATTERY != 0 || s.BatteryLifePercent > 100 {
        return None;
    }
    Some(Battery {
        percent: s.BatteryLifePercent,
        plugged: s.ACLineStatus == 1,
        charging: s.BatteryFlag != 255 && s.BatteryFlag & 8 != 0,
        left: (s.BatteryLifeTime != u32::MAX && s.ACLineStatus == 0).then_some(s.BatteryLifeTime as i64),
        ..Default::default()
    })
}

unsafe fn ioctl<I, O>(h: &Handle, code: u32, input: &I, out: &mut O) -> bool {
    let mut n = 0;
    // SAFETY: caller picks plain structs matching the control code; sizes come from the types.
    unsafe {
        DeviceIoControl(
            h.0,
            code,
            Some(input as *const I as *const _),
            size_of::<I>() as u32,
            Some(out as *mut O as *mut _),
            size_of::<O>() as u32,
            Some(&mut n),
            None,
        )
        .is_ok()
            && n > 0
    }
}

/// Full details; asks every battery in the machine.
pub fn read() -> Option<Battery> {
    let mut b = quick()?;
    let (mut milliwatts, mut known_rate) = (0i64, false);
    // SAFETY: SetupAPI set is destroyed below; buffers are sized as Windows asks.
    unsafe {
        let Ok(set) = SetupDiGetClassDevsW(Some(&GUID_DEVICE_BATTERY), None, None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE) else {
            return Some(b);
        };
        for i in 0..8 {
            let mut d = SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInterfaces(set, None, &GUID_DEVICE_BATTERY, i, &mut d).is_err() {
                break;
            }
            let mut need = 0;
            let _ = SetupDiGetDeviceInterfaceDetailW(set, &d, None, 0, Some(&mut need), None);
            if !(8..=4096).contains(&need) {
                continue;
            }
            let mut buf = vec![0u64; (need as usize).div_ceil(8) + 1];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &d, Some(detail), need, None, None).is_err() {
                continue;
            }
            let path = windows::core::PCWSTR(std::ptr::addr_of!((*detail).DevicePath) as *const u16);
            let Some(h) = Handle::ok(CreateFileW(
                path,
                FILE_GENERIC_READ.0 | FILE_GENERIC_WRITE.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )) else {
                continue;
            };
            let (wait, mut tag) = (0u32, 0u32);
            if !ioctl(&h, IOCTL_BATTERY_QUERY_TAG, &wait, &mut tag) || tag == 0 {
                continue;
            }
            let ask = BATTERY_QUERY_INFORMATION { BatteryTag: tag, InformationLevel: BatteryInformation, AtRate: 0 };
            let mut info = BATTERY_INFORMATION::default();
            let good = ioctl(&h, IOCTL_BATTERY_QUERY_INFORMATION, &ask, &mut info)
                && info.Capabilities & BATTERY_SYSTEM_BATTERY != 0
                && info.Capabilities & BATTERY_CAPACITY_RELATIVE == 0;
            if !good {
                continue;
            }
            let real = |c: u32| if c == BATTERY_UNKNOWN_CAPACITY { 0 } else { c };
            b.design += real(info.DesignedCapacity);
            b.full += real(info.FullChargedCapacity);
            b.cycles = b.cycles.max(info.CycleCount);
            let ask = BATTERY_WAIT_STATUS { BatteryTag: tag, ..Default::default() };
            let mut st = BATTERY_STATUS::default();
            if ioctl(&h, IOCTL_BATTERY_QUERY_STATUS, &ask, &mut st) && st.Rate as u32 != BATTERY_UNKNOWN_RATE {
                milliwatts += st.Rate as i64;
                known_rate = true;
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    // Below half a watt is measuring noise around "full".
    b.watts = (known_rate && milliwatts.abs() >= 500 && milliwatts.abs() < 250_000).then_some(milliwatts.abs() as f32 / 1000.0);
    Some(b)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Saver,
    Balanced,
    Performance,
}

const SAVER: GUID = GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a);
const PERFORMANCE: GUID = GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238);

type Get = unsafe extern "system" fn(*mut GUID) -> u32;
type Set = unsafe extern "system" fn(GUID) -> u32;

/// The calls behind the power slider. Absent before Windows 10 1709.
fn overlay() -> Option<(Get, Set)> {
    static F: OnceLock<Option<(Get, Set)>> = OnceLock::new();
    *F.get_or_init(|| {
        // SAFETY: signatures as used by the Windows power flyout.
        unsafe {
            let m = LoadLibraryW(w!("powrprof.dll")).ok()?;
            let get = GetProcAddress(m, s!("PowerGetEffectiveOverlayScheme"))?;
            let set = GetProcAddress(m, s!("PowerSetActiveOverlayScheme"))?;
            type Any = unsafe extern "system" fn() -> isize;
            Some((std::mem::transmute::<Any, Get>(get), std::mem::transmute::<Any, Set>(set)))
        }
    })
}

/// Current power mode, or None when Windows does not offer the choice.
pub fn mode() -> Option<Mode> {
    let (get, _) = overlay()?;
    let mut g = GUID::zeroed();
    // SAFETY: valid out pointer.
    if unsafe { get(&mut g) } != ERROR_SUCCESS.0 {
        return None;
    }
    match g {
        SAVER => Some(Mode::Saver),
        PERFORMANCE => Some(Mode::Performance),
        g if g == GUID::zeroed() => Some(Mode::Balanced),
        // Some makers add steps between balanced and best performance.
        _ => Some(Mode::Balanced),
    }
}

pub fn set_mode(m: Mode) -> bool {
    let Some((_, set)) = overlay() else { return false };
    let g = match m {
        Mode::Saver => SAVER,
        Mode::Balanced => GUID::zeroed(),
        Mode::Performance => PERFORMANCE,
    };
    // SAFETY: plain call by value.
    let done = unsafe { set(g) } == ERROR_SUCCESS.0;
    done && mode() == Some(m)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ssd {
    /// Remaining rated life in percent.
    pub life: u8,
    pub celsius: i16,
    /// Bytes written since new.
    pub written: u64,
    pub hours: u64,
    /// The drive itself says it is running out of spare cells, unreliable or read-only.
    pub failing: bool,
}

impl Ssd {
    /// Time to copy what matters somewhere else.
    pub fn is_worrying(&self) -> bool {
        self.failing || self.life <= 5
    }
}

/// Wear of the drive Windows runs from. None when the drive or its driver does not tell.
pub fn ssd() -> Option<Ssd> {
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Ask {
        property: STORAGE_PROPERTY_ID,
        kind: STORAGE_QUERY_TYPE,
        data: STORAGE_PROTOCOL_SPECIFIC_DATA,
        log: [u8; 512],
    }
    const HEALTH_LOG: u32 = 2;
    let drive = super::env("SystemDrive");
    let drive = if drive.is_empty() { "C:".to_owned() } else { drive };
    // SAFETY: the buffer is a plain struct large enough for the reply.
    unsafe {
        let h = Handle::ok(CreateFileW(
            W::new(&format!(r"\\.\{drive}")).p(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        ))?;
        let mut a: Ask = std::mem::zeroed();
        a.property = StorageDeviceProtocolSpecificProperty;
        a.kind = PropertyStandardQuery;
        a.data = STORAGE_PROTOCOL_SPECIFIC_DATA {
            ProtocolType: ProtocolTypeNvme,
            DataType: NVMeDataTypeLogPage.0 as u32,
            ProtocolDataRequestValue: HEALTH_LOG,
            ProtocolDataOffset: size_of::<STORAGE_PROTOCOL_SPECIFIC_DATA>() as u32,
            ProtocolDataLength: 512,
            ..Default::default()
        };
        let input = a;
        if !ioctl(&h, IOCTL_STORAGE_QUERY_PROPERTY, &input, &mut a) || a.data.ProtocolDataLength < 512 {
            return None;
        }
        parse_health(&a.log)
    }
}

/// NVMe SMART / health information log.
pub fn parse_health(l: &[u8; 512]) -> Option<Ssd> {
    let wide = |at: usize| u128::from_le_bytes(l[at..at + 16].try_into().unwrap());
    let kelvin = u16::from_le_bytes([l[1], l[2]]);
    // An empty reply reads as absolute zero.
    if !(233..=400).contains(&kelvin) {
        return None;
    }
    // One unit is a thousand 512-byte blocks.
    let written = wide(48).checked_mul(512_000).and_then(|n| u64::try_from(n).ok())?;
    Some(Ssd {
        life: 100u8.saturating_sub(l[5]),
        celsius: kelvin as i16 - 273,
        written,
        hours: u64::try_from(wide(128)).ok()?,
        // Critical warning: bit 0 spare space low, bit 2 reliability degraded, bit 3 read-only.
        failing: l[0] & 0b1101 != 0,
    })
}

/// Seconds since Windows really started. Shutting down with Fast Startup does not reset it.
pub fn uptime() -> i64 {
    // SAFETY: no arguments.
    (unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } / 1000) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_needs_sane_numbers() {
        let b = |full, design| Battery { full, design, ..Default::default() }.health();
        assert_eq!(b(41_000, 50_000), Some(82));
        assert_eq!(b(52_000, 50_000), Some(100));
        assert_eq!(b(0, 50_000), None);
        assert_eq!(b(100, 100), None); // relative units
        assert_eq!(b(500_000, 50_000), None);
    }

    #[test]
    fn reads_the_nvme_health_log() {
        let mut l = [0u8; 512];
        assert_eq!(parse_health(&l), None);
        l[1..3].copy_from_slice(&311u16.to_le_bytes());
        l[5] = 7;
        l[48..56].copy_from_slice(&20_000_000u64.to_le_bytes());
        l[128..136].copy_from_slice(&1234u64.to_le_bytes());
        assert_eq!(parse_health(&l), Some(Ssd { life: 93, celsius: 38, written: 10_240_000_000_000, hours: 1234, failing: false }));
        // Too warm is a passing state; spare cells running out is not.
        l[0] = 0b10;
        assert!(!parse_health(&l).unwrap().is_worrying());
        l[0] = 0b1;
        assert!(parse_health(&l).unwrap().is_worrying());
        l[0] = 0;
        l[5] = 140; // past its rated life
        assert_eq!(parse_health(&l).unwrap().life, 0);
    }
}
