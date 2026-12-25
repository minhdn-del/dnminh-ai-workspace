//! Read names only from RAR4 and RAR5. Never extract data or run an external archiver.
use std::io::{Read, Seek, SeekFrom};

fn vint(mut r: impl Read) -> Option<u64> {
    let mut n = 0;
    for shift in (0..63).step_by(7) {
        let mut byte = [0];
        r.read_exact(&mut byte).ok()?;
        n |= u64::from(byte[0] & 127) << shift;
        if byte[0] < 128 {
            return Some(n);
        }
    }
    None
}

fn word(b: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as usize)
}
fn dword(b: &[u8], i: usize) -> Option<u64> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?) as u64)
}

fn header5(mut b: &[u8]) -> Option<(u64, Option<&[u8]>, bool)> {
    let kind = vint(&mut b)?;
    let flags = vint(&mut b)?;
    if flags & 1 != 0 {
        vint(&mut b)?;
    }
    let data = if flags & 2 != 0 { vint(&mut b)? } else { 0 };
    if kind == 4 {
        return None;
    } // encrypted headers
    if kind != 2 {
        return Some((data, None, kind == 5));
    }
    let attrs = vint(&mut b)?;
    vint(&mut b)?; // unpacked size
    vint(&mut b)?; // attributes
    if attrs & 2 != 0 {
        b = b.get(4..)?;
    }
    if attrs & 4 != 0 {
        b = b.get(4..)?;
    }
    vint(&mut b)?; // compression
    vint(&mut b)?; // host
    let len = usize::try_from(vint(&mut b)?).ok()?;
    let name = b.get(..len)?;
    Some((data, (attrs & 1 == 0).then_some(name), false))
}

fn header4(b: &[u8]) -> Option<(u64, Option<&[u8]>, bool)> {
    let flags = word(b, 3)?;
    let mut size = if flags & 0x8000 != 0 { dword(b, 7)? } else { 0 };
    if b[2] == 0x73 && flags & 0x80 != 0 {
        return None;
    }
    if b[2] != 0x74 {
        return Some((size, None, b[2] == 0x7b));
    }
    let start = if flags & 0x100 != 0 {
        size |= dword(b, 32)? << 32;
        40
    } else {
        32
    };
    let name = b.get(start..start + word(b, 26)?)?.split(|x| *x == 0).next()?;
    Some((size, (flags & 0xe0 != 0xe0).then_some(name), false))
}

pub fn names(mut r: impl Read + Seek) -> Option<Vec<String>> {
    let end = r.seek(SeekFrom::End(0)).ok()?;
    r.rewind().ok()?;
    let mut sig = [0; 8];
    r.read_exact(&mut sig).ok()?;
    let five = &sig == b"Rar!\x1a\x07\x01\x00";
    if !five && &sig[..7] != b"Rar!\x1a\x07\x00" {
        return None;
    }
    let mut at = if five { 8 } else { 7 };
    let mut out = Vec::new();
    let mut budget = 8usize << 20;
    let mut buf = Vec::new();
    for _ in 0..20_000 {
        if at == end {
            break;
        }
        r.seek(SeekFrom::Start(at)).ok()?;
        let (size, prefix) = if five {
            r.seek(SeekFrom::Current(4)).ok()?;
            (usize::try_from(vint(&mut r)?).ok()?, 0)
        } else {
            buf.resize(7, 0);
            r.read_exact(&mut buf).ok()?;
            (word(&buf, 5)?, 7)
        };
        if size < (if five { 2 } else { 7 }) || size > 2_097_152 {
            return None;
        }
        budget = budget.checked_sub(size)?;
        buf.resize(size, 0);
        r.read_exact(&mut buf[prefix..]).ok()?;
        let (packed, name, done) = if five { header5(&buf)? } else { header4(&buf)? };
        at = r.stream_position().ok()?.checked_add(packed)?;
        if at > end {
            return None;
        }
        if let Some(n) = name.filter(|n| n.len() <= 4096) {
            out.push(String::from_utf8_lossy(n).replace('\\', "/"));
        }
        if done {
            break;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    #[test]
    fn reads_old_headers_and_skips_data() {
        let mut b = b"Rar!\x1a\x07\x00".to_vec();
        for n in ["example\\SKILL.md", "README.md"] {
            let mut h = [0; 32];
            h[2] = 0x74;
            h[4] = 128;
            h[5] = 32 + n.len() as u8;
            h[7] = 3;
            h[26] = n.len() as u8;
            b.extend(h);
            b.extend(n.as_bytes());
            b.extend([0; 3]);
        }
        assert_eq!(names(Cursor::new(&b)).unwrap(), ["example/SKILL.md", "README.md"]);
        b.pop();
        assert!(names(Cursor::new(b)).is_none());
    }

    #[test]
    fn reads_v5_and_refuses_truncation() {
        let mut b = b"Rar!\x1a\x07\x01\x00".to_vec();
        b.extend([0, 0, 0, 0, 17, 2, 2, 1, 0, 1, 0, 0, 0, 8]);
        b.extend(b"SKILL.md");
        b.push(1);
        assert_eq!(names(Cursor::new(&b)).unwrap(), ["SKILL.md"]);
        for i in 0..b.len() {
            let _ = names(Cursor::new(&b[..i]));
        }
        b[12] = 255;
        assert!(names(Cursor::new(b)).is_none());
    }
}
