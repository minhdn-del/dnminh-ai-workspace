//! Which processes are playing sound or using the microphone right now.

use std::collections::HashSet;
use windows::core::Interface;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

#[derive(Default, Debug)]
pub struct Active {
    pub playing: HashSet<u32>,
    pub recording: HashSet<u32>,
}

/// Needs COM on the calling thread; without it nothing is reported as active.
pub fn active() -> Active {
    let mut a = Active::default();
    // SAFETY: COM calls on interfaces we own.
    unsafe {
        let Ok(devices) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else {
            return a;
        };
        for (flow, set) in [(eRender, &mut a.playing), (eCapture, &mut a.recording)] {
            let _ = collect(&devices, flow, set);
        }
    }
    a
}

unsafe fn collect(devices: &IMMDeviceEnumerator, flow: EDataFlow, out: &mut HashSet<u32>) -> windows::core::Result<()> {
    // SAFETY: indexes stay below the reported counts.
    unsafe {
        let list = devices.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        for i in 0..list.GetCount()? {
            let Ok(m) = list.Item(i)?.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
            let sessions = m.GetSessionEnumerator()?;
            for k in 0..sessions.GetCount()? {
                let s: IAudioSessionControl2 = sessions.GetSession(k)?.cast()?;
                if s.GetState()? == AudioSessionStateActive {
                    if let Ok(pid) = s.GetProcessId() {
                        if pid != 0 {
                            out.insert(pid);
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
