//! App and file icons as plain pixels.

use super::W;
use windows::core::Interface;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

/// Premultiplied BGRA, top row first.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// Reads a 32-bit bitmap; `mask` supplies transparency for icons that have none of their own.
fn read(color: HBITMAP, mask: Option<HBITMAP>) -> Option<Pixels> {
    // SAFETY: the DC is released below; buffers match the header we pass.
    unsafe {
        let mut b = BITMAP::default();
        if GetObjectW(color.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as *mut _)) == 0 {
            return None;
        }
        let (w, h) = (b.bmWidth, b.bmHeight.abs());
        if w <= 0 || h <= 0 || w > 512 || h > 512 {
            return None;
        }
        let dc = GetDC(None);
        let grab = |bmp: HBITMAP| -> Option<Vec<u8>> {
            let mut i = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut d = vec![0u8; (w * h * 4) as usize];
            (GetDIBits(dc, bmp, 0, h as u32, Some(d.as_mut_ptr() as *mut _), &mut i, DIB_RGB_COLORS) == h).then_some(d)
        };
        let data = grab(color);
        let mask = mask.and_then(grab);
        ReleaseDC(None, dc);
        let mut data = data?;
        settle(&mut data, mask.as_deref());
        // A solid black square means Windows had nothing to give.
        let blank = data.chunks_exact(4).all(|p| p == [0, 0, 0, 255]);
        (!blank).then_some(Pixels { width: w as u32, height: h as u32, data })
    }
}

/// Makes sure the pixels are premultiplied, whichever way Windows handed them over.
fn settle(d: &mut [u8], mask: Option<&[u8]>) {
    if d.chunks_exact(4).all(|p| p[3] == 0) {
        // Old icons carry their shape in a separate mask: white means see-through.
        for (k, p) in d.chunks_exact_mut(4).enumerate() {
            let hidden = mask.is_some_and(|m| m[k * 4] != 0);
            if hidden {
                p.fill(0);
            } else {
                p[3] = 255;
            }
        }
        return;
    }
    let straight = d.chunks_exact(4).any(|p| p[0].max(p[1]).max(p[2]) > p[3]);
    if straight {
        for p in d.chunks_exact_mut(4) {
            let a = p[3] as u32;
            for c in &mut p[..3] {
                *c = ((*c as u32 * a + 127) / 255) as u8;
            }
        }
    }
}

fn from_exe(path: &str, size: u32) -> Option<Pixels> {
    let mut i = HICON::default();
    // SAFETY: icon and its bitmaps are freed below.
    unsafe {
        let r = SHDefExtractIconW(W::new(path).p(), 0, 0, Some(&mut i), None, size);
        if r.0 != 0 || i.is_invalid() {
            return None;
        }
        let mut info = ICONINFO::default();
        let ok = GetIconInfo(i, &mut info).is_ok();
        let p = if ok && !info.hbmColor.is_invalid() { read(info.hbmColor, Some(info.hbmMask)) } else { None };
        for b in [info.hbmColor, info.hbmMask] {
            if !b.is_invalid() {
                let _ = DeleteObject(b.into());
            }
        }
        let _ = DestroyIcon(i);
        p
    }
}

fn from_shell(name: &str, size: u32) -> Option<Pixels> {
    // SAFETY: COM is initialised by the calling thread; the bitmap is freed below.
    unsafe {
        let i: IShellItem = SHCreateItemFromParsingName(W::new(name).p(), None).ok()?;
        let f: IShellItemImageFactory = i.cast().ok()?;
        let b = f.GetImage(SIZE { cx: size as i32, cy: size as i32 }, SIIGBF_ICONONLY).ok()?;
        let p = read(b, None);
        let _ = DeleteObject(b.into());
        p
    }
}

/// Icon for the usual kind of file with this extension, without touching any file.
fn from_type(ext: &str, size: u32) -> Option<Pixels> {
    use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
    use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
    let mut s = SHFILEINFOW::default();
    let list = if size > 32 {
        SHIL_EXTRALARGE
    } else if size > 16 {
        SHIL_LARGE
    } else {
        SHIL_SMALL
    };
    // SAFETY: struct carries its size; the icon is destroyed below.
    unsafe {
        let ok = SHGetFileInfoW(
            W::new(&format!("x.{ext}")).p(),
            FILE_ATTRIBUTE_NORMAL,
            Some(&mut s),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_SYSICONINDEX | SHGFI_USEFILEATTRIBUTES,
        );
        if ok == 0 {
            return None;
        }
        let l: IImageList = SHGetImageList(list as i32).ok()?;
        let i = l.GetIcon(s.iIcon, ILD_TRANSPARENT.0).ok()?;
        let mut info = ICONINFO::default();
        let p = if GetIconInfo(i, &mut info).is_ok() { read(info.hbmColor, Some(info.hbmMask)) } else { None };
        for b in [info.hbmColor, info.hbmMask] {
            if !b.is_invalid() {
                let _ = DeleteObject(b.into());
            }
        }
        let _ = DestroyIcon(i);
        p
    }
}

/// `key` is a program path, `pkg:<family>` for Store apps, or `ext:<extension>`.
pub fn load(key: &str, size: u32) -> Option<Pixels> {
    if let Some(ext) = key.strip_prefix("ext:") {
        return from_type(ext, size);
    }
    if let Some(family) = key.strip_prefix("pkg:") {
        // Most packages name their main app "App".
        return ["App", "app", family.split(['_', '.']).next().unwrap_or("App")]
            .iter()
            .find_map(|a| from_shell(&format!(r"shell:AppsFolder\{family}!{a}"), size));
    }
    if key.is_empty() {
        return None;
    }
    from_exe(key, size).or_else(|| if super::files::exists(key) { from_shell(key, size) } else { None })
}

#[cfg(test)]
mod tests {
    use super::settle;

    #[test]
    fn premultiplies_only_when_needed() {
        let mut a = vec![200, 100, 0, 128];
        settle(&mut a, None);
        assert_eq!(a, [100, 50, 0, 128]);
        let mut b = vec![100, 50, 0, 128];
        settle(&mut b, None);
        assert_eq!(b, [100, 50, 0, 128]);
    }

    #[test]
    fn old_icons_use_their_mask() {
        let mut a = vec![1, 2, 3, 0, 9, 9, 9, 0];
        settle(&mut a, Some(&[0, 0, 0, 0, 255, 255, 255, 0]));
        assert_eq!(a, [1, 2, 3, 255, 0, 0, 0, 0]);
    }
}
