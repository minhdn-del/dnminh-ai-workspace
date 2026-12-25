//! Sizes read straight from the file table of an NTFS volume.
//!
//! Windows keeps one small record for every file and folder, all in one place: the master
//! file table. Reading that table from start to end tells the size of everything without
//! opening a single folder, which is what makes it many times faster than walking the tree.
//! The layout is the one Microsoft documents (FILE_RECORD_SEGMENT_HEADER, ATTRIBUTE_RECORD_HEADER).
//!
//! The result is made to equal what walking the folders as the user would have found: links
//! are left alone, the same parts of the Windows folder are counted, files that only exist
//! online are not, and folders the user may not list stay closed. So both ways of measuring
//! can follow one another without anything seeming to grow or shrink.

use super::growth::{Size, DIR_MIN, FILE_MIN};
use std::collections::HashMap;

/// The root folder is always this record; those before 24 are the volume's own bookkeeping.
const ROOT: u64 = 5;
const RESERVED: u64 = 24;

const SPARSE: u32 = 0x200;
const REPARSE: u32 = 0x400;
const COMPRESSED: u32 = 0x800;
const OFFLINE: u32 = 0x1000;
/// In a folder listing this bit says "only online"; on disk it says "has extended attributes",
/// which every signed program file has. It must not be read here.
#[cfg(test)]
const HAS_EXTENDED: u32 = 0x0004_0000;
const RECALL_ON_DATA: u32 = 0x0040_0000;
/// Reparse tags with this bit stand for another place: junctions, symlinks, mount points.
const SURROGATE: u32 = 0x2000_0000;
/// Files Windows itself keeps packed; they look sparse but are all there.
const TAG_WOF: u32 = 0x8000_0017;

/// Parts of the Windows folder that grow; the rest is hard-linked and misleading.
pub const WINDOWS_PARTS: &[&str] = &["softwaredistribution", "temp", "logs", "installer", "livekernelreports", "minidump"];

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    b.get(at..at + 2).map(|x| u16::from_le_bytes([x[0], x[1]]))
}
fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()))
}
fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    b.get(at..at + 8).map(|x| u64::from_le_bytes(x.try_into().unwrap()))
}

/// 100 ns ticks since 1601 to Unix seconds.
fn unix(ticks: u64) -> i64 {
    (ticks / 10_000_000) as i64 - 11_644_473_600
}

/// Puts back the two bytes at the end of every 512 that the table keeps aside to notice torn
/// writes. False when the record is not a whole one.
pub fn mend(r: &mut [u8]) -> bool {
    if r.len() < 48 || &r[..4] != b"FILE" {
        return false;
    }
    let (Some(at), Some(count)) = (u16_at(r, 4).map(usize::from), u16_at(r, 6).map(usize::from)) else { return false };
    if count == 0 || at + count * 2 > r.len() || (count - 1) * 512 > r.len() {
        return false;
    }
    let mark = [r[at], r[at + 1]];
    for i in 1..count {
        let end = i * 512 - 2;
        if r[end..end + 2] != mark {
            return false;
        }
        r[end] = r[at + i * 2];
        r[end + 1] = r[at + i * 2 + 1];
    }
    true
}

struct Attr<'a> {
    kind: u32,
    raw: &'a [u8],
}

impl<'a> Attr<'a> {
    fn is_resident(&self) -> bool {
        self.raw[8] == 0
    }
    /// Streams and indexes can carry a name; the file's own content has none.
    fn is_named(&self) -> bool {
        self.raw[9] != 0
    }
    fn flags(&self) -> u16 {
        u16_at(self.raw, 12).unwrap_or(0)
    }
    fn value(&self) -> Option<&'a [u8]> {
        let (len, at) = (u32_at(self.raw, 16)? as usize, u16_at(self.raw, 20)? as usize);
        if self.is_resident() {
            self.raw.get(at..at.checked_add(len)?)
        } else {
            None
        }
    }
}

fn attributes(r: &[u8]) -> impl Iterator<Item = Attr<'_>> {
    let mut at = u16_at(r, 20).unwrap_or(0) as usize;
    let end = (u32_at(r, 24).unwrap_or(0) as usize).min(r.len());
    std::iter::from_fn(move || {
        let kind = u32_at(r, at)?;
        if kind == 0xFFFF_FFFF {
            return None;
        }
        let len = u32_at(r, at + 4)? as usize;
        if len < 24 || len % 8 != 0 || at + len > end {
            return None;
        }
        let a = Attr { kind, raw: &r[at..at + len] };
        at += len;
        Some(a)
    })
}

/// The pieces a file lies in on the volume: first cluster and number of clusters of each.
pub fn runs(mut p: &[u8]) -> Option<Vec<(u64, u64)>> {
    let number = |b: &[u8], signed: bool| {
        let mut v = if signed && b.last().is_some_and(|x| x & 0x80 != 0) { -1i64 } else { 0 };
        for x in b.iter().rev() {
            v = (v << 8) | *x as i64;
        }
        v
    };
    let (mut out, mut lcn) = (Vec::new(), 0i64);
    while let Some(&head) = p.first() {
        if head == 0 {
            break;
        }
        let (count, jump) = ((head & 0x0F) as usize, (head >> 4) as usize);
        // A piece without a place is a hole; the table has none.
        if count == 0 || count > 8 || jump == 0 || jump > 8 || p.len() < 1 + count + jump {
            return None;
        }
        lcn += number(&p[1 + count..1 + count + jump], true);
        let n = number(&p[1..1 + count], false);
        if lcn < 0 || n <= 0 {
            return None;
        }
        out.push((lcn as u64, n as u64));
        p = &p[1 + count + jump..];
    }
    (!out.is_empty()).then_some(out)
}

/// Where the table itself lies, read from its own first record. None when the list goes on in
/// other records, which only a badly scattered table needs.
pub fn table_runs(first: &[u8]) -> Option<Vec<(u64, u64)>> {
    let mut found = None;
    for a in attributes(first) {
        match a.kind {
            0x20 => return None,
            0x80 if !a.is_named() && !a.is_resident() && u64_at(a.raw, 16) == Some(0) => {
                let at = u16_at(a.raw, 32)? as usize;
                found = runs(a.raw.get(at..)?);
            }
            _ => {}
        }
    }
    found
}

/// What a record says about its file, gathered from its attributes.
#[derive(Clone, Copy, Default, Debug)]
struct Facts {
    is_dir: bool,
    created: i64,
    modified: i64,
    attrs: u32,
    security: u32,
    /// Length of the content, and what it takes on disk when sparse or compressed.
    data: Option<(u64, Option<u64>)>,
    tag: Option<u32>,
}

/// A file whose record did not hold everything: the pieces are put together at the end.
#[derive(Default)]
struct Loose {
    facts: Facts,
    whole: bool,
    links: Vec<(u64, Vec<u8>)>,
}

#[derive(Default)]
struct Dir {
    parent: u64,
    name: String,
    security: u32,
    /// Its own record was seen.
    known: bool,
    /// A link to another place: nothing below it counts.
    closed: bool,
    /// Files directly inside.
    own: Size,
}

#[derive(Clone, Copy, PartialEq)]
enum Mark {
    Unknown,
    Open,
    Shut,
}

/// Collects the records of one volume.
pub struct Tally {
    now: i64,
    /// "C:\".
    root: String,
    /// How many records the table has; a number beyond it is damage.
    limit: u64,
    /// Record number to place in `dirs`, plus one.
    index: Vec<u32>,
    dirs: Vec<Dir>,
    /// Folder, name and size of every large file.
    big: Vec<(u32, String, Size)>,
    loose: HashMap<u64, Loose>,
    pub files: u64,
    pub bytes: u64,
}

fn add(total: &mut Size, s: &Size) {
    total.bytes += s.bytes;
    for k in 0..3 {
        total.fresh[k] += s.fresh[k];
    }
    total.written = total.written.max(s.written);
}

fn text(utf16: &[u8]) -> String {
    let units: Vec<u16> = utf16.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&units)
}

impl Tally {
    pub fn new(now: i64, root: &str, records: u64) -> Tally {
        Tally {
            now,
            root: root.to_owned(),
            limit: records,
            index: Vec::new(),
            dirs: Vec::new(),
            big: Vec::new(),
            loose: HashMap::new(),
            files: 0,
            bytes: 0,
        }
    }

    fn slot(&mut self, record: u64) -> usize {
        let r = record as usize;
        if r >= self.index.len() {
            self.index.resize(r + 1, 0);
        }
        if self.index[r] == 0 {
            self.dirs.push(Dir { parent: u64::MAX, ..Default::default() });
            self.index[r] = self.dirs.len() as u32;
        }
        self.index[r] as usize - 1
    }

    /// Takes one record, already mended.
    pub fn feed(&mut self, number: u64, r: &[u8]) {
        let (Some(flags), Some(base)) = (u16_at(r, 22), u64_at(r, 32)) else { return };
        let base = base & 0x0000_FFFF_FFFF_FFFF;
        if flags & 1 == 0 || number >= self.limit || base >= self.limit {
            return;
        }
        let mut f = Facts { is_dir: flags & 2 != 0, ..Default::default() };
        let mut links: [(u64, &[u8]); 8] = [(0, &[]); 8];
        let (mut n, mut list, mut more) = (0, false, Vec::new());
        for a in attributes(r) {
            match a.kind {
                0x10 => {
                    if let Some(v) = a.value().filter(|v| v.len() >= 36) {
                        f.created = unix(u64_at(v, 0).unwrap_or(0));
                        f.modified = unix(u64_at(v, 8).unwrap_or(0));
                        f.attrs = u32_at(v, 32).unwrap_or(0);
                        f.security = u32_at(v, 52).unwrap_or(0);
                    }
                }
                0x20 => list = true,
                0x30 => {
                    let Some(v) = a.value().filter(|v| v.len() >= 66) else { continue };
                    let (chars, space) = (v[64] as usize, v[65]);
                    // The short name of old programs is a second name for the same place.
                    let Some(name) = v.get(66..66 + chars * 2).filter(|_| space != 2) else { continue };
                    let link = (u64_at(v, 0).unwrap_or(0) & 0x0000_FFFF_FFFF_FFFF, name);
                    if link.0 >= self.limit {
                        continue;
                    }
                    if n < links.len() {
                        links[n] = link;
                        n += 1;
                    } else {
                        more.push(link);
                    }
                    if f.tag.is_none() && u32_at(v, 56).is_some_and(|x| x & REPARSE != 0) {
                        f.tag = u32_at(v, 60);
                    }
                }
                0x80 if !a.is_named() => {
                    if a.is_resident() {
                        f.data = Some((u32_at(a.raw, 16).unwrap_or(0) as u64, None));
                    } else if u64_at(a.raw, 16) == Some(0) {
                        let thin = a.flags() & 0x8001 != 0 && u16_at(a.raw, 32).is_some_and(|at| at >= 72);
                        f.data = Some((u64_at(a.raw, 48).unwrap_or(0), if thin { u64_at(a.raw, 64) } else { None }));
                    }
                }
                0xC0 => f.tag = a.value().and_then(|v| u32_at(v, 0)).or(f.tag),
                _ => {}
            }
        }
        let links = links[..n].iter().copied().chain(more);
        if base == 0 && !list {
            let all: Vec<(u64, &[u8])> = links.collect();
            self.place(number, &f, &all);
            return;
        }
        // Spread over several records: keep what this one knows.
        let l = self.loose.entry(if base == 0 { number } else { base }).or_default();
        l.links.extend(links.map(|(p, name)| (p, name.to_vec())));
        let (data, tag) = (l.facts.data.or(f.data), l.facts.tag.or(f.tag));
        if base == 0 {
            (l.facts, l.whole) = (f, true);
        }
        (l.facts.data, l.facts.tag) = (data, tag);
    }

    fn place(&mut self, number: u64, f: &Facts, links: &[(u64, &[u8])]) {
        if number < RESERVED && number != ROOT {
            return;
        }
        let link = f.attrs & REPARSE != 0 && f.tag.is_some_and(|t| t & SURROGATE != 0);
        if f.is_dir {
            let Some((parent, name)) = links.first() else { return };
            let i = self.slot(number);
            let d = &mut self.dirs[i];
            (d.parent, d.name, d.security, d.known) = (*parent, text(name), f.security, true);
            // Exclude synced trees even when their contents have been pinned locally.
            d.closed = link || super::personal::sync_folder(&d.name) || f.tag.is_some_and(|t| t & 0xffff_0fff == 0x9000_001a);
            return;
        }
        if link {
            return;
        }
        let (length, on_disk) = f.data.unwrap_or_default();
        // Exclude cloud provider tags even for cached files.
        let cloud = f.tag.is_some_and(|t| t & 0xFFFF_0FFF == 0x9000_001A);
        if f.attrs & (OFFLINE | RECALL_ON_DATA) != 0 || cloud {
            return;
        }
        let mut bytes = length;
        if bytes >= FILE_MIN && f.attrs & (SPARSE | COMPRESSED) != 0 && f.tag != Some(TAG_WOF) {
            bytes = on_disk.unwrap_or(bytes);
        }
        let age = self.now - f.created;
        let size = Size {
            bytes,
            fresh: [1, 7, 30].map(|d| if age < d * 86_400 { bytes } else { 0 }),
            is_dir: false,
            written: (f.modified.max(0) / 3600) as u32,
        };
        // Every name of a file with several is found by someone who walks the folders.
        for (parent, name) in links {
            let i = self.slot(*parent);
            add(&mut self.dirs[i].own, &size);
            self.files += 1;
            self.bytes += bytes;
            if bytes >= FILE_MIN {
                self.big.push((i as u32, text(name), size));
            }
        }
    }

    fn path(&self, mut i: usize) -> String {
        let root = self.index.get(ROOT as usize).map_or(usize::MAX, |r| (*r as usize).wrapping_sub(1));
        let mut names = Vec::new();
        while i != root && names.len() < 512 {
            names.push(self.dirs[i].name.as_str());
            match self.index.get(self.dirs[i].parent as usize) {
                Some(&p) if p != 0 => i = p as usize - 1,
                _ => break,
            }
        }
        names.reverse();
        format!("{}{}", self.root, names.join("\\"))
    }

    /// Everything large on the volume. `listable` says whether the user may list a folder; it
    /// is asked once for each set of permissions, with one folder that carries it. Without an
    /// answer, as for a folder that went away meanwhile, the next folder is asked again.
    pub fn finish(mut self, listable: &mut dyn FnMut(&str) -> Option<bool>) -> HashMap<String, Size> {
        for (number, l) in std::mem::take(&mut self.loose) {
            if l.whole {
                let links: Vec<(u64, &[u8])> = l.links.iter().map(|(p, n)| (*p, n.as_slice())).collect();
                self.place(number, &l.facts, &links);
            }
        }
        let mut out = HashMap::new();
        let Some(root) = self.index.get(ROOT as usize).filter(|r| **r != 0).map(|r| *r as usize - 1) else { return out };
        let mut mark = vec![Mark::Unknown; self.dirs.len()];
        let mut may: HashMap<u32, bool> = HashMap::new();
        let top = listable(&self.root);
        mark[root] = if top.unwrap_or(true) { Mark::Open } else { Mark::Shut };
        if let Some(answer) = top.filter(|_| self.dirs[root].security != 0) {
            may.insert(self.dirs[root].security, answer);
        }
        let windows = self.dirs.iter().position(|d| d.known && d.parent == ROOT && d.name.eq_ignore_ascii_case("windows"));
        let mut chain = Vec::new();
        for start in 0..self.dirs.len() {
            // Up to a folder that is settled, then back down.
            let mut i = start;
            chain.clear();
            while mark[i] == Mark::Unknown && chain.len() < 512 {
                chain.push(i);
                match self.index.get(self.dirs[i].parent as usize) {
                    Some(&p) if p != 0 && self.dirs[i].known => i = p as usize - 1,
                    _ => break,
                }
            }
            let mut open = mark[i] == Mark::Open;
            for &d in chain.iter().rev() {
                let dir = &self.dirs[d];
                let parent = self.index.get(dir.parent as usize).filter(|p| **p != 0).map(|p| *p as usize - 1);
                let in_windows = windows.is_some() && parent == windows;
                let kept = !in_windows || WINDOWS_PARTS.contains(&dir.name.to_lowercase().as_str());
                open = open && dir.known && !dir.closed && kept && parent.is_some_and(|p| mark[p] == Mark::Open);
                if open {
                    // Folders from before Windows 2000 carry their permissions elsewhere: each is asked.
                    let known = may.get(&dir.security).copied().filter(|_| dir.security != 0);
                    open = known.unwrap_or_else(|| {
                        let answer = listable(&self.path(d));
                        if let Some(a) = answer.filter(|_| dir.security != 0) {
                            may.insert(dir.security, a);
                        }
                        answer.unwrap_or(true)
                    });
                }
                mark[d] = if open { Mark::Open } else { Mark::Shut };
            }
        }
        let mut total: Vec<Size> = self.dirs.iter().map(|d| Size { is_dir: true, ..d.own }).collect();
        for (d, dir) in self.dirs.iter().enumerate() {
            if mark[d] != Mark::Open || d == root {
                continue;
            }
            let (own, mut i) = (dir.own, d);
            while i != root {
                i = self.index[self.dirs[i].parent as usize] as usize - 1;
                add(&mut total[i], &own);
            }
        }
        for d in (0..self.dirs.len()).filter(|d| mark[*d] == Mark::Open) {
            if total[d].bytes >= DIR_MIN {
                out.insert(self.path(d), total[d]);
            }
        }
        for (d, name, size) in &self.big {
            if mark[*d as usize] == Mark::Open {
                out.insert(format!(r"{}\{name}", self.path(*d as usize).trim_end_matches('\\')), *size);
            }
        }
        out
    }
}

// ---- how the result travels from the helper with administrator rights ----------------------

/// The answer does not read as one.
#[derive(Debug, PartialEq)]
pub struct Garbled;

/// One line of the answer: a path with its size, or how far the reading has come.
#[derive(Debug, PartialEq)]
pub enum Line {
    Item(String, Size),
    Progress {
        files: u64,
        bytes: u64,
    },
    /// This volume could not be read from its table; its folders have to be walked.
    Skipped(char),
    /// All volumes were read.
    Done,
}

/// The pipe the answer comes through is named like this, with 32 digits at the end.
pub const PIPE: &str = "dnminh-care-mft-";

pub fn is_pipe_name(name: &str) -> bool {
    name.strip_prefix(PIPE).is_some_and(|x| x.len() == 32 && x.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

impl Line {
    pub fn write(&self, out: &mut Vec<u8>) {
        match self {
            Line::Item(path, s) => {
                out.push(1);
                out.extend((path.len() as u32).to_le_bytes());
                out.extend(path.as_bytes());
                out.extend(s.bytes.to_le_bytes());
                for f in s.fresh {
                    out.extend(f.to_le_bytes());
                }
                out.extend(s.written.to_le_bytes());
                out.push(s.is_dir as u8);
            }
            Line::Progress { files, bytes } => {
                out.push(2);
                out.extend(files.to_le_bytes());
                out.extend(bytes.to_le_bytes());
            }
            Line::Done => out.push(3),
            Line::Skipped(letter) => out.extend([4, *letter as u8]),
        }
    }

    /// Reads one line from the start of `b`. Returns it with its length, or None when more
    /// bytes have to arrive first.
    pub fn read(b: &[u8]) -> Result<Option<(Line, usize)>, Garbled> {
        let Some(&kind) = b.first() else { return Ok(None) };
        match kind {
            1 => {
                let Some(n) = u32_at(b, 1).map(|n| n as usize) else { return Ok(None) };
                if n > 40_000 {
                    return Err(Garbled);
                }
                let end = 5 + n + 8 + 24 + 4 + 1;
                if b.len() < end {
                    return Ok(None);
                }
                let path = String::from_utf8(b[5..5 + n].to_vec()).map_err(|_| Garbled)?;
                let at = 5 + n;
                let q = |i: usize| u64_at(b, at + i * 8).unwrap_or(0);
                let size =
                    Size { bytes: q(0), fresh: [q(1), q(2), q(3)], written: u32_at(b, at + 32).unwrap_or(0), is_dir: b[at + 36] != 0 };
                Ok(Some((Line::Item(path, size), end)))
            }
            2 if b.len() >= 17 => Ok(Some((Line::Progress { files: u64_at(b, 1).unwrap_or(0), bytes: u64_at(b, 9).unwrap_or(0) }, 17))),
            2 => Ok(None),
            3 => Ok(Some((Line::Done, 1))),
            4 => Ok(b.get(1).map(|l| (Line::Skipped(*l as char), 2))),
            _ => Err(Garbled),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1024 * 1024;
    const NOW: i64 = 1_800_000_000;

    fn ticks(unix: i64) -> u64 {
        (unix + 11_644_473_600) as u64 * 10_000_000
    }

    fn padded(mut v: Vec<u8>) -> Vec<u8> {
        while v.len() % 8 != 0 {
            v.push(0);
        }
        v
    }

    /// A resident attribute without a name.
    fn attr(kind: u32, value: &[u8]) -> Vec<u8> {
        let mut a = vec![0u8; 24];
        a[..4].copy_from_slice(&kind.to_le_bytes());
        a[10..12].copy_from_slice(&24u16.to_le_bytes());
        a[16..20].copy_from_slice(&(value.len() as u32).to_le_bytes());
        a[20..22].copy_from_slice(&24u16.to_le_bytes());
        a.extend(value);
        let mut a = padded(a);
        let len = a.len() as u32;
        a[4..8].copy_from_slice(&len.to_le_bytes());
        a
    }

    fn std(days_old: i64, attrs: u32, security: u32) -> Vec<u8> {
        let mut v = vec![0u8; 72];
        v[..8].copy_from_slice(&ticks(NOW - days_old * 86_400).to_le_bytes());
        v[8..16].copy_from_slice(&ticks(NOW - 7200).to_le_bytes());
        v[32..36].copy_from_slice(&attrs.to_le_bytes());
        v[52..56].copy_from_slice(&security.to_le_bytes());
        attr(0x10, &v)
    }

    fn name(parent: u64, s: &str, space: u8) -> Vec<u8> {
        let wide: Vec<u16> = s.encode_utf16().collect();
        let mut v = vec![0u8; 66];
        // The upper 16 bits count how often the record was reused; they are not part of the number.
        v[..8].copy_from_slice(&(parent | 7 << 48).to_le_bytes());
        v[64] = wide.len() as u8;
        v[65] = space;
        v.extend(wide.iter().flat_map(|c| c.to_le_bytes()));
        attr(0x30, &v)
    }

    /// Content that lies outside the record; `on_disk` makes it a sparse one.
    fn data(len: u64, on_disk: Option<u64>) -> Vec<u8> {
        let head = if on_disk.is_some() { 72 } else { 64 };
        let mut a = vec![0u8; head];
        a[..4].copy_from_slice(&0x80u32.to_le_bytes());
        a[8] = 1;
        a[12..14].copy_from_slice(&(if on_disk.is_some() { 0x8000u16 } else { 0 }).to_le_bytes());
        a[32..34].copy_from_slice(&(head as u16).to_le_bytes());
        a[40..48].copy_from_slice(&len.div_ceil(4096).saturating_mul(4096).to_le_bytes());
        a[48..56].copy_from_slice(&len.to_le_bytes());
        a[56..64].copy_from_slice(&len.to_le_bytes());
        if let Some(d) = on_disk {
            a[64..72].copy_from_slice(&d.to_le_bytes());
        }
        a.extend([0x21, 0x10, 0x00, 0x01, 0x11, 0x05, 0xFD, 0x00]);
        let mut a = padded(a);
        let len = a.len() as u32;
        a[4..8].copy_from_slice(&len.to_le_bytes());
        a
    }

    /// A record as it lies on disk, with the bytes at the end of each 512 set aside.
    fn record(flags: u16, base: u64, attrs: &[Vec<u8>]) -> Vec<u8> {
        let mut r = vec![0u8; 1024];
        r[..4].copy_from_slice(b"FILE");
        r[4..6].copy_from_slice(&48u16.to_le_bytes());
        r[6..8].copy_from_slice(&3u16.to_le_bytes());
        r[20..22].copy_from_slice(&56u16.to_le_bytes());
        r[22..24].copy_from_slice(&flags.to_le_bytes());
        r[32..40].copy_from_slice(&base.to_le_bytes());
        let mut at = 56;
        for a in attrs {
            r[at..at + a.len()].copy_from_slice(a);
            at += a.len();
        }
        r[at..at + 4].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        r[24..28].copy_from_slice(&((at + 8) as u32).to_le_bytes());
        r[48..50].copy_from_slice(&[0xAB, 0xCD]);
        for i in 1..3 {
            let end = i * 512 - 2;
            r.copy_within(end..end + 2, 48 + i * 2);
            r[end..end + 2].copy_from_slice(&[0xAB, 0xCD]);
        }
        r
    }

    const FILE: u16 = 1;
    const DIR: u16 = 3;

    fn file(parent: u64, n: &str, mb: u64, days_old: i64) -> Vec<u8> {
        record(FILE, 0, &[std(days_old, 0x20, 1), name(parent, n, 1), data(mb * MB, None)])
    }
    fn dir(parent: u64, n: &str, security: u32) -> Vec<u8> {
        record(DIR, 0, &[std(400, 0, security), name(parent, n, 1)])
    }

    #[test]
    fn a_record_is_mended_or_refused() {
        let long = "a".repeat(200);
        let mut r = record(FILE, 0, &[std(1, 0, 1), name(5, &long, 1)]);
        // Before mending, the name that crosses the end of the first 512 bytes is damaged.
        assert_eq!(&r[510..512], &[0xAB, 0xCD]);
        assert!(mend(&mut r));
        assert_eq!(&r[510..512], &[b'a', 0]);
        let mut torn = record(FILE, 0, &[std(1, 0, 1)]);
        torn[1022] = 0;
        assert!(!mend(&mut torn));
        assert!(!mend(&mut vec![0u8; 1024]));
    }

    #[test]
    fn pieces_of_a_file_are_read_from_their_short_form() {
        // 16 clusters from cluster 256, then 5 clusters three before that.
        assert_eq!(runs(&[0x21, 0x10, 0x00, 0x01, 0x11, 0x05, 0xFD, 0x00]), Some(vec![(256, 16), (253, 5)]));
        // A hole, a piece that would lie before the start, and nothing at all.
        assert_eq!(runs(&[0x01, 0x10, 0x00]), None);
        assert_eq!(runs(&[0x11, 0x05, 0xFD, 0x00]), None);
        assert_eq!(runs(&[0x00]), None);
        let mut first = record(FILE, 0, &[std(1, 6, 1), name(5, "$MFT", 3), data(64 * MB, None)]);
        assert!(mend(&mut first));
        assert_eq!(table_runs(&first), Some(vec![(256, 16), (253, 5)]));
        let mut scattered = record(FILE, 0, &[std(1, 6, 1), attr(0x20, &[0; 32]), data(64 * MB, None)]);
        assert!(mend(&mut scattered));
        assert_eq!(table_runs(&scattered), None);
    }

    fn tally(records: Vec<(u64, Vec<u8>)>) -> (HashMap<String, Size>, Vec<String>) {
        let mut t = Tally::new(NOW, r"C:\", 100);
        for (n, mut r) in records {
            assert!(mend(&mut r), "record {n}");
            t.feed(n, &r);
        }
        let mut asked = Vec::new();
        let out = t.finish(&mut |p| {
            asked.push(p.to_owned());
            // "Mất" is gone by the time it is asked about.
            (!p.ends_with("Mất")).then_some(!p.ends_with("Kín"))
        });
        (out, asked)
    }

    #[test]
    fn the_table_gives_what_walking_the_folders_would() {
        let link = record(DIR, 0, &[std(9, REPARSE, 1), name(31, "Lối tắt", 1), attr(0xC0, &0xA000_0003u32.to_le_bytes())]);
        let two_names = record(FILE, 0, &[std(100, 0x20, 1), name(31, "hai.bin", 1), name(30, "hai-nua.bin", 1), data(20 * MB, None)]);
        let short_too = record(FILE, 0, &[std(3, 0x20, 1), name(31, "PHIM~1.MKV", 2), name(31, "phim.mkv", 1), data(100 * MB, None)]);
        let online = record(
            FILE,
            0,
            &[
                std(100, SPARSE | REPARSE, 1),
                name(31, "trên mây.mp4", 1),
                data(300 * MB, Some(0)),
                attr(0xC0, &0x9000_301Au32.to_le_bytes()),
            ],
        );
        let sparse = record(FILE, 0, &[std(100, SPARSE, 1), name(31, "thưa.vhdx", 1), data(400 * MB, Some(30 * MB))]);
        let (out, asked) = tally(vec![
            // Files first: the table knows no order.
            (40, short_too),
            (41, file(31, "note.txt", 1, 100)),
            (42, file(33, "ntoskrnl.exe", 60, 100)),
            (43, file(34, "t.tmp", 50, 100)),
            (44, file(5, "pagefile.sys", 70, 100)),
            (45, file(35, "qua lối tắt.bin", 80, 100)),
            (46, file(36, "bí mật.bin", 90, 100)),
            (47, two_names),
            // One file in two records: the list of its parts here, the content there.
            (48, record(FILE, 0, &[std(100, 0x20, 1), attr(0x20, &[0; 32]), name(31, "to.iso", 1)])),
            (49, record(FILE, 48, &[data(200 * MB, None)])),
            (50, record(0, 0, &[std(100, 0x20, 1), name(31, "đã xóa.bin", 1), data(500 * MB, None)])),
            (51, online),
            (52, sparse),
            (0, record(FILE, 0, &[std(100, 6, 1), name(5, "$MFT", 3), data(1000 * MB, None)])),
            // A program file with a signature kept beside it, in a folder marked the same way.
            (53, record(FILE, 0, &[std(100, 0x20 | HAS_EXTENDED, 1), name(37, "msedge.dll", 1), data(300 * MB, None)])),
            (37, record(DIR, 0, &[std(400, HAS_EXTENDED, 1), name(5, "Edge", 1)])),
            (36, dir(30, "Kín", 9)),
            (35, link),
            (34, dir(32, "Temp", 1)),
            (33, dir(32, "System32", 1)),
            (32, dir(5, "Windows", 1)),
            (31, dir(30, "Minh", 1)),
            (30, dir(5, "Users", 1)),
            (5, dir(5, ".", 1)),
        ]);
        let mb = |p: &str| out.get(p).map(|s| (s.bytes / MB, s.is_dir));
        assert_eq!(mb(r"C:\Users\Minh"), Some((351, true)));
        assert_eq!(mb(r"C:\Users"), Some((371, true)));
        assert_eq!(mb(r"C:\Windows\Temp"), Some((50, true)));
        assert_eq!(mb(r"C:\Windows"), Some((50, true)));
        assert_eq!(mb(r"C:\"), Some((791, true)));
        assert_eq!(mb(r"C:\Edge"), Some((300, true)));
        assert_eq!(mb(r"C:\Edge\msedge.dll"), Some((300, false)));
        assert_eq!(mb(r"C:\Users\Minh\phim.mkv"), Some((100, false)));
        assert_eq!(mb(r"C:\Users\Minh\hai.bin"), Some((20, false)));
        assert_eq!(mb(r"C:\Users\hai-nua.bin"), Some((20, false)));
        assert_eq!(mb(r"C:\Users\Minh\to.iso"), Some((200, false)));
        assert_eq!(mb(r"C:\Users\Minh\thưa.vhdx"), Some((30, false)));
        assert_eq!(mb(r"C:\Windows\Temp\t.tmp"), Some((50, false)));
        assert_eq!(mb(r"C:\pagefile.sys"), Some((70, false)));
        assert_eq!(out.len(), 14, "{:?}", out.keys().collect::<Vec<_>>());
        // New files are told from old ones, and the last change is kept.
        let minh = out[r"C:\Users\Minh"];
        assert_eq!(minh.fresh, [0, 100 * MB, 100 * MB]);
        assert_eq!(minh.written, ((NOW - 7200) / 3600) as u32);
        // One question for each kind of permission, not one for each folder.
        assert_eq!(asked, [r"C:\", r"C:\Users\Kín"]);
    }

    #[test]
    fn a_closed_root_or_a_broken_tree_gives_nothing() {
        let mut t = Tally::new(NOW, r"D:\", 100);
        for (n, mut r) in [(5, dir(5, ".", 1)), (30, dir(5, "A", 1)), (40, file(30, "x.bin", 100, 1))] {
            assert!(mend(&mut r));
            t.feed(n, &r);
        }
        assert!(t.finish(&mut |_| Some(false)).is_empty());
        // Folders that name each other as parent, and one whose parent is gone.
        let (out, _) = tally(vec![
            (5, dir(5, ".", 1)),
            (30, dir(31, "A", 1)),
            (31, dir(30, "B", 1)),
            (32, dir(99, "C", 1)),
            (40, file(30, "x.bin", 100, 1)),
            (41, file(32, "y.bin", 100, 1)),
        ]);
        assert!(out.is_empty(), "{out:?}");
    }

    #[test]
    fn lines_travel_whole_or_wait() {
        let size = Size { bytes: 5 * MB, fresh: [1, 2, 3], is_dir: true, written: 77 };
        let mut b = Vec::new();
        for l in [Line::Progress { files: 9, bytes: 99 }, Line::Item(r"C:\Thư mục".into(), size), Line::Skipped('D'), Line::Done] {
            l.write(&mut b);
        }
        let mut at = 0;
        let mut got = Vec::new();
        while let Ok(Some((l, n))) = Line::read(&b[at..]) {
            got.push(l);
            at += n;
        }
        assert_eq!(got, [Line::Progress { files: 9, bytes: 99 }, Line::Item(r"C:\Thư mục".into(), size), Line::Skipped('D'), Line::Done]);
        assert_eq!(at, b.len());
        // Half a line is not an error, a line of an unknown kind is.
        assert_eq!(Line::read(&b[17..30]), Ok(None));
        assert_eq!(Line::read(&[9, 0, 0]), Err(Garbled));
        assert_eq!(Line::read(&[4]), Ok(None));
    }

    #[test]
    fn an_answer_holds_for_all_folders_with_the_same_permissions() {
        // Three folders share their permissions. The first is gone when asked, so the second
        // is asked too, and its answer serves the third.
        let (out, asked) = tally(vec![
            (5, dir(5, ".", 1)),
            (30, dir(5, "Mất", 7)),
            (31, dir(5, "Hai", 7)),
            (32, dir(5, "Ba", 7)),
            (33, dir(5, "Kín", 8)),
            (34, dir(5, "Cũng kín", 8)),
            (40, file(31, "a.bin", 60, 1)),
            (41, file(32, "b.bin", 70, 1)),
            (42, file(34, "c.bin", 80, 1)),
            // A number far beyond the table is damage and must not cost memory.
            (43, record(FILE, 0, &[std(1, 0x20, 1), name(1 << 40, "d.bin", 1), data(90 * MB, None)])),
        ]);
        assert_eq!(asked, [r"C:\", r"C:\Mất", r"C:\Hai", r"C:\Kín"]);
        let mut found: Vec<_> = out.keys().map(String::as_str).collect();
        found.sort();
        assert_eq!(found, [r"C:\", r"C:\Ba", r"C:\Ba\b.bin", r"C:\Hai", r"C:\Hai\a.bin"]);
    }

    #[test]
    fn only_our_own_pipe_names_pass() {
        assert!(is_pipe_name("dnminh-care-mft-0123456789abcdef0123456789abcdef"));
        for bad in [
            "",
            "dnminh-care-mft-",
            "dnminh-care-mft-0123456789ABCDEF0123456789abcdef",
            r"dnminh-care-mft-0123456789abcdef0123456789abcde\x",
            r"..\dnminh-care-mft-0123456789abcdef0123456789abcdef",
        ] {
            assert!(!is_pipe_name(bad), "{bad}");
        }
    }
}
