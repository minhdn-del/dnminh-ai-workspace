//! A thin, safe wrapper over the registry.

use super::{from_wide, W};
use windows::core::PWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Registry::*;

pub const HKCU: HKEY = HKEY_CURRENT_USER;
pub const HKLM: HKEY = HKEY_LOCAL_MACHINE;

pub struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: opened by us.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn check(e: windows::Win32::Foundation::WIN32_ERROR) -> windows::core::Result<()> {
    if e == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(e.into())
    }
}

impl Key {
    fn open_as(root: HKEY, path: &str, access: REG_SAM_FLAGS) -> windows::core::Result<Key> {
        let mut k = HKEY::default();
        // SAFETY: valid pointers for the duration of the call.
        check(unsafe { RegOpenKeyExW(root, W::new(path).p(), None, access, &mut k) })?;
        Ok(Key(k))
    }

    /// Read-only, 64-bit view.
    pub fn read(root: HKEY, path: &str) -> Option<Key> {
        Self::open_as(root, path, KEY_READ | KEY_WOW64_64KEY).ok()
    }

    /// Opens for writing, creating the key when missing.
    pub fn write(root: HKEY, path: &str) -> windows::core::Result<Key> {
        let mut k = HKEY::default();
        // SAFETY: valid pointers for the duration of the call.
        check(unsafe {
            RegCreateKeyExW(
                root,
                W::new(path).p(),
                None,
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_READ | KEY_WRITE | KEY_WOW64_64KEY,
                None,
                &mut k,
                None,
            )
        })?;
        Ok(Key(k))
    }

    /// Deletes a key with everything below it.
    pub fn remove(root: HKEY, path: &str) {
        // SAFETY: valid path pointer.
        unsafe {
            let _ = RegDeleteTreeW(root, W::new(path).p());
        }
    }

    pub fn sub(&self, name: &str) -> Option<Key> {
        Self::open_as(self.0, name, KEY_READ | KEY_WOW64_64KEY).ok()
    }

    pub fn subkeys(&self) -> Vec<String> {
        let mut out = Vec::new();
        for i in 0.. {
            let mut name = [0u16; 256];
            let mut n = name.len() as u32;
            // SAFETY: buffer and length match.
            let e = unsafe { RegEnumKeyExW(self.0, i, Some(PWSTR(name.as_mut_ptr())), &mut n, None, None, None, None) };
            if e != ERROR_SUCCESS {
                break;
            }
            out.push(from_wide(&name));
        }
        out
    }

    /// Names of all values.
    pub fn names(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut name = vec![0u16; 16_384];
        for i in 0.. {
            let mut n = name.len() as u32;
            // SAFETY: buffer and length match.
            let e = unsafe { RegEnumValueW(self.0, i, Some(PWSTR(name.as_mut_ptr())), &mut n, None, None, None, None) };
            if e != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&name[..n as usize]));
        }
        out
    }

    fn raw(&self, name: &str) -> Option<(REG_VALUE_TYPE, Vec<u8>)> {
        let w = W::new(name);
        let mut ty = REG_VALUE_TYPE::default();
        let mut n = 0u32;
        // SAFETY: first call asks for the size, second fills a buffer of that size.
        unsafe {
            check(RegQueryValueExW(self.0, w.p(), None, Some(&mut ty), None, Some(&mut n))).ok()?;
            let mut b = vec![0u8; n as usize];
            check(RegQueryValueExW(self.0, w.p(), None, Some(&mut ty), Some(b.as_mut_ptr()), Some(&mut n))).ok()?;
            b.truncate(n as usize);
            Some((ty, b))
        }
    }

    pub fn string(&self, name: &str) -> Option<String> {
        let (ty, b) = self.raw(name)?;
        if ty != REG_SZ && ty != REG_EXPAND_SZ {
            return None;
        }
        let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let s = from_wide(&w);
        Some(if ty == REG_EXPAND_SZ { expand(&s) } else { s })
    }

    pub fn dword(&self, name: &str) -> Option<u32> {
        let (ty, b) = self.raw(name)?;
        (ty == REG_DWORD && b.len() >= 4).then(|| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn binary(&self, name: &str) -> Option<Vec<u8>> {
        self.raw(name).map(|r| r.1)
    }

    fn set(&self, name: &str, ty: REG_VALUE_TYPE, data: &[u8]) -> windows::core::Result<()> {
        // SAFETY: slice carries its own length.
        check(unsafe { RegSetValueExW(self.0, W::new(name).p(), None, ty, Some(data)) })
    }
    pub fn set_binary(&self, name: &str, data: &[u8]) -> windows::core::Result<()> {
        self.set(name, REG_BINARY, data)
    }
    pub fn set_dword(&self, name: &str, v: u32) -> windows::core::Result<()> {
        self.set(name, REG_DWORD, &v.to_le_bytes())
    }
    pub fn set_string(&self, name: &str, v: &str) -> windows::core::Result<()> {
        let b: Vec<u8> = super::wide(v).into_iter().flat_map(u16::to_le_bytes).collect();
        self.set(name, REG_SZ, &b)
    }
    pub fn delete(&self, name: &str) -> windows::core::Result<()> {
        // SAFETY: valid name pointer.
        check(unsafe { RegDeleteValueW(self.0, W::new(name).p()) })
    }
}

/// Expands %VARIABLES%.
pub fn expand(s: &str) -> String {
    if !s.contains('%') {
        return s.to_owned();
    }
    let w = W::new(s);
    // SAFETY: first call returns the needed length.
    unsafe {
        let n = ExpandEnvironmentStringsW(w.p(), None);
        if n == 0 {
            return s.to_owned();
        }
        let mut b = vec![0u16; n as usize];
        ExpandEnvironmentStringsW(w.p(), Some(&mut b));
        from_wide(&b)
    }
}
