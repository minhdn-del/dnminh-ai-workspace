//! Reads only the central directory of a ZIP: enough to tell whether it was already extracted.

use std::io::{self, Read, Seek, SeekFrom};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipEntry {
    pub path: String,
    pub size: u64,
}

const EOCD: u32 = 0x0605_4b50;
const EOCD64: u32 = 0x0606_4b50;
const EOCD64_LOC: u32 = 0x0706_4b50;
const CDIR: u32 = 0x0201_4b50;
const MAX_DIR: u64 = 64 * 1024 * 1024;

fn u16le(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}
fn u32le(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}
fn u64le(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}
fn bad(m: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, m.to_owned())
}

/// Lists the files (not folders) stored in a ZIP archive.
pub fn list<R: Read + Seek>(r: &mut R) -> io::Result<Vec<ZipEntry>> {
    let len = r.seek(SeekFrom::End(0))?;
    let tail_len = len.min(65_557 + 20);
    r.seek(SeekFrom::Start(len - tail_len))?;
    let mut tail = vec![0u8; tail_len as usize];
    r.read_exact(&mut tail)?;
    if tail.len() < 22 {
        return Err(bad("too short"));
    }
    let at = (0..=tail.len() - 22).rev().find(|&i| u32le(&tail, i) == EOCD).ok_or_else(|| bad("no directory"))?;
    let mut count = u16le(&tail, at + 10) as u64;
    let mut size = u32le(&tail, at + 12) as u64;
    let mut off = u32le(&tail, at + 16) as u64;
    if (count == 0xFFFF || size == 0xFFFF_FFFF || off == 0xFFFF_FFFF) && at >= 20 && u32le(&tail, at - 20) == EOCD64_LOC {
        let pos = u64le(&tail, at - 20 + 8);
        r.seek(SeekFrom::Start(pos))?;
        let mut b = [0u8; 56];
        r.read_exact(&mut b)?;
        if u32le(&b, 0) != EOCD64 {
            return Err(bad("zip64"));
        }
        count = u64le(&b, 32);
        size = u64le(&b, 40);
        off = u64le(&b, 48);
    }
    if count > 50_000 || size > MAX_DIR || off.checked_add(size).is_none_or(|e| e > len) {
        return Err(bad("directory out of range"));
    }
    r.seek(SeekFrom::Start(off))?;
    let mut dir = vec![0u8; size as usize];
    r.read_exact(&mut dir)?;

    let mut out = Vec::with_capacity(count.min(100_000) as usize);
    let mut p = 0usize;
    while p + 46 <= dir.len() && u32le(&dir, p) == CDIR {
        let flags = u16le(&dir, p + 8);
        let mut usize_ = u32le(&dir, p + 24) as u64;
        let (n, x, c) = (u16le(&dir, p + 28) as usize, u16le(&dir, p + 30) as usize, u16le(&dir, p + 32) as usize);
        let name_at = p + 46;
        let extra_at = name_at + n;
        let next = extra_at + x + c;
        if next > dir.len() {
            return Err(bad("truncated"));
        }
        if usize_ == 0xFFFF_FFFF {
            // ZIP64 extra field: the uncompressed size comes first when present.
            let mut e = extra_at;
            while e + 4 <= extra_at + x {
                let (id, sz) = (u16le(&dir, e), u16le(&dir, e + 2) as usize);
                if id == 1 && sz >= 8 && e + 12 <= extra_at + x {
                    usize_ = u64le(&dir, e + 4);
                    break;
                }
                e += 4 + sz;
            }
        }
        let raw = &dir[name_at..extra_at];
        let path = match std::str::from_utf8(raw) {
            Ok(s) => s.to_owned(),
            Err(_) if flags & 0x800 == 0 => raw.iter().map(|&b| if b < 128 { b as char } else { '?' }).collect(),
            Err(_) => String::from_utf8_lossy(raw).into_owned(),
        };
        if out.len() >= 50_000 {return Err(bad("too many entries"));}
        if !path.ends_with('/') && !path.ends_with('\\') {
            out.push(ZipEntry { path: path.replace('\\', "/"), size: usize_ });
        }
        p = next;
    }
    if out.is_empty() && count > 0 && p == 0 {
        return Err(bad("empty directory"));
    }
    Ok(out)
}

/// Share of archive files (by count) found with the same size under a folder.
/// `lookup` receives a path relative to the folder and returns the size on disk.
pub fn coverage(entries: &[ZipEntry], folder: &str, lookup: impl Fn(&str) -> Option<u64>) -> f32 {
    if entries.is_empty() {
        return 0.0;
    }
    let hit = |strip: bool| {
        entries
            .iter()
            .filter(|e| {
                let rel = if strip {
                    match e.path.split_once('/') {
                        Some((root, rest)) if root.eq_ignore_ascii_case(folder) => rest,
                        _ => return false,
                    }
                } else {
                    e.path.as_str()
                };
                // Names we could not decode still count when nothing contradicts them.
                lookup(rel) == Some(e.size)
            })
            .count()
    };
    hit(false).max(hit(true)) as f32 / entries.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// Minimal stored-only ZIP writer for tests.
    fn make(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut dir = Vec::new();
        for (name, data) in files {
            let off = out.len() as u32;
            out.extend(0x0403_4b50u32.to_le_bytes());
            out.extend([20, 0, 0, 8, 0, 0, 0, 0, 0, 0]);
            out.extend(0u32.to_le_bytes());
            out.extend((data.len() as u32).to_le_bytes());
            out.extend((data.len() as u32).to_le_bytes());
            out.extend((name.len() as u16).to_le_bytes());
            out.extend(0u16.to_le_bytes());
            out.extend(name.as_bytes());
            out.extend(*data);
            dir.extend(CDIR.to_le_bytes());
            dir.extend([20, 0, 20, 0, 0, 8, 0, 0, 0, 0, 0, 0]);
            dir.extend(0u32.to_le_bytes());
            dir.extend((data.len() as u32).to_le_bytes());
            dir.extend((data.len() as u32).to_le_bytes());
            dir.extend((name.len() as u16).to_le_bytes());
            dir.extend([0; 12]);
            dir.extend(off.to_le_bytes());
            dir.extend(name.as_bytes());
        }
        let (off, n) = (out.len() as u32, files.len() as u16);
        out.extend(&dir);
        out.extend(EOCD.to_le_bytes());
        out.extend([0; 4]);
        out.extend(n.to_le_bytes());
        out.extend(n.to_le_bytes());
        out.extend((dir.len() as u32).to_le_bytes());
        out.extend(off.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out
    }

    #[test]
    fn lists_files_only() {
        let z = make(&[("bộ/", b""), ("bộ/a.txt", b"hello"), ("bộ/b/c.bin", b"123")]);
        let l = list(&mut Cursor::new(z)).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0], ZipEntry { path: "bộ/a.txt".into(), size: 5 });
    }

    #[test]
    fn rejects_garbage() {
        assert!(list(&mut Cursor::new(vec![0u8; 500])).is_err());
        assert!(list(&mut Cursor::new(Vec::new())).is_err());
        let mut z = make(&[("a", b"1")]);
        let n = z.len();
        z[n - 6] = 0xFF; // directory offset out of range
        assert!(list(&mut Cursor::new(z)).is_err());
    }

    #[test]
    fn coverage_handles_both_extraction_layouts() {
        let e = vec![
            ZipEntry { path: "site/index.html".into(), size: 10 },
            ZipEntry { path: "site/app.js".into(), size: 20 },
        ];
        // Extracted as site\index.html (root folder merged).
        let flat = |p: &str| match p {
            "index.html" => Some(10),
            "app.js" => Some(20),
            _ => None,
        };
        assert_eq!(coverage(&e, "site", flat), 1.0);
        // Extracted as site\site\index.html ("Extract to site\").
        let nested = |p: &str| match p {
            "site/index.html" => Some(10),
            "site/app.js" => Some(99),
            _ => None,
        };
        assert_eq!(coverage(&e, "site", nested), 0.5);
        assert_eq!(coverage(&[], "x", |_| Some(1)), 0.0);
    }
}
