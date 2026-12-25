//! A record of every tidy-up, so it can be undone.

use super::store;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Step {
    /// A folder we created.
    Dir(String),
    /// from, to
    Move(String, String),
    /// Original path and size of something sent to the Recycle Bin.
    Trash(String, u64),
    /// A folder that was given its coloured icon.
    Icon(String),
    /// A folder of an earlier layout that was removed once it was empty.
    Gone(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Record {
    /// Unix milliseconds; also the file name.
    pub id: i64,
    pub root: String,
    pub steps: Vec<Step>,
    pub undone: bool,
    /// Done by the weekly schedule rather than by hand.
    pub auto: bool,
}

impl Record {
    pub fn moved(&self) -> usize {
        self.steps.iter().filter(|s| matches!(s, Step::Move(..))).count()
    }
    pub fn trashed(&self) -> (usize, u64) {
        self.steps.iter().fold((0, 0), |a, s| if let Step::Trash(_, n) = s { (a.0 + 1, a.1 + n) } else { a })
    }
}

#[derive(Serialize, Deserialize)]
struct Head {
    root: String,
    auto: bool,
}

const KEEP: usize = 40;

/// Appends each step as it happens, so a power cut loses at most the step in progress.
pub struct Writer {
    file: fs::File,
    pub record: Record,
}

fn line<T: Serialize>(f: &mut fs::File, v: &T) -> io::Result<()> {
    let mut b = serde_json::to_vec(v).map_err(io::Error::other)?;
    b.push(b'\n');
    f.write_all(&b)
}

impl Writer {
    pub fn create(dir: &Path, id: i64, root: &str, auto: bool) -> io::Result<Writer> {
        fs::create_dir_all(dir)?;
        // Never over a record that is there: two runs started in the same instant get two records.
        let mut file = fs::File::options().write(true).create_new(true).open(path_of(dir, id))?;
        line(&mut file, &Head { root: root.to_owned(), auto })?;
        Ok(Writer { file, record: Record { id, root: root.to_owned(), auto, ..Default::default() } })
    }

    /// Call right after the step succeeded.
    pub fn push(&mut self, s: Step) -> io::Result<()> {
        line(&mut self.file, &s)?;
        self.record.steps.push(s);
        Ok(())
    }
}

fn path_of(dir: &Path, id: i64) -> PathBuf {
    dir.join(format!("{id}.log"))
}

fn read(path: &Path) -> Option<Record> {
    let id = path.file_stem()?.to_str()?.parse().ok()?;
    let text = fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    let head: Head = serde_json::from_str(lines.next()?).ok()?;
    // A torn last line is simply ignored.
    let steps = lines.map_while(|l| serde_json::from_str(l).ok()).collect();
    Some(Record { id, root: head.root, auto: head.auto, steps, undone: false })
}

/// Newest first; empty records and old ones are cleaned up along the way.
pub fn list(dir: &Path) -> Vec<Record> {
    let Ok(rd) = fs::read_dir(dir) else { return vec![] };
    let mut v: Vec<Record> =
        rd.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "log")).filter_map(|e| read(&e.path())).collect();
    v.sort_by_key(|r| std::cmp::Reverse(r.id));
    for r in v.iter().skip(KEEP) {
        let _ = fs::remove_file(path_of(dir, r.id));
    }
    v.truncate(KEEP);
    v.retain(|r| r.moved() + r.trashed().0 > 0);
    v
}

/// Drops a record once it has been undone.
pub fn forget(dir: &Path, id: i64) {
    let _ = fs::remove_file(path_of(dir, id));
}

/// Keeps only the steps that could not be undone, or drops the record when none are left.
pub fn rewrite(dir: &Path, r: &Record) -> io::Result<()> {
    if r.steps.is_empty() {
        forget(dir, r.id);
        return Ok(());
    }
    let mut out = serde_json::to_vec(&Head { root: r.root.clone(), auto: r.auto }).map_err(io::Error::other)?;
    out.push(b'\n');
    for s in &r.steps {
        out.extend(serde_json::to_vec(s).map_err(io::Error::other)?);
        out.push(b'\n');
    }
    store::write_atomic(&path_of(dir, r.id), &out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("care-journal-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn survives_a_torn_line() {
        let d = dir("torn");
        let mut w = Writer::create(&d, 5, r"C:\Users\an\Downloads", false).unwrap();
        w.push(Step::Move("a".into(), "b".into())).unwrap();
        w.push(Step::Trash("c".into(), 9)).unwrap();
        w.file.write_all(b"{\"Move\":[\"x\"").unwrap();
        drop(w);
        let l = list(&d);
        assert_eq!((l.len(), l[0].moved(), l[0].trashed()), (1, 1, (1, 9)));
    }

    #[test]
    fn folders_and_their_icons_are_steps_too() {
        let d = dir("icons");
        let mut w = Writer::create(&d, 3, r"D:\Download", false).unwrap();
        let steps = [
            Step::Dir(r"D:\Download\AI".into()),
            Step::Icon(r"D:\Download\AI".into()),
            Step::Move(r"D:\Download\goi".into(), r"D:\Download\AI\goi".into()),
        ];
        for s in &steps {
            w.push(s.clone()).unwrap();
        }
        drop(w);
        assert_eq!(list(&d)[0].steps, steps);
        // A record written before icons existed reads as before.
        fs::write(
            path_of(&d, 4),
            "{\"root\":\"r\",\"auto\":true}\n{\"Dir\":\"a\"}\n{\"Move\":[\"x\",\"a\\\\x\"]}\n{\"Trash\":[\"y\",7]}\n",
        )
        .unwrap();
        let old = &list(&d)[0];
        assert_eq!((old.id, old.auto, old.steps.len(), old.moved(), old.trashed()), (4, true, 3, 1, (1, 7)));
    }

    #[test]
    fn newest_first_and_bounded() {
        let d = dir("many");
        for i in 1..=60 {
            Writer::create(&d, i, "r", i % 2 == 0).unwrap().push(Step::Move("a".into(), "b".into())).unwrap();
        }
        Writer::create(&d, 99, "empty", false).unwrap();
        let l = list(&d);
        assert_eq!(l[0].id, 60);
        assert!(l.len() <= KEEP);
        assert!(fs::read_dir(&d).unwrap().count() <= KEEP);
    }

    #[test]
    fn rewrite_and_forget() {
        let d = dir("rw");
        let mut w = Writer::create(&d, 7, "r", false).unwrap();
        w.push(Step::Move("a".into(), "b".into())).unwrap();
        w.push(Step::Move("c".into(), "d".into())).unwrap();
        let mut r = w.record.clone();
        drop(w);
        r.steps.remove(0);
        rewrite(&d, &r).unwrap();
        assert_eq!(list(&d)[0].steps, r.steps);
        r.steps.clear();
        rewrite(&d, &r).unwrap();
        assert!(list(&d).is_empty());
    }
}
