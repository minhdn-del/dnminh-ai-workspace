//! Exercises the Windows layer against a real system. Everything happens in folders made here.
#![cfg(windows)]

use care::core::apps::Verdict;
use care::core::areas::Book;
use care::core::journal::Step;
use care::core::organize::{Action, Decision, Rules, Why};
use care::core::settings::Settings;
use care::sys::*;
use std::collections::BTreeMap;
use std::fs::{self, File, FileTimes};
use std::os::windows::fs::FileTimesExt;
use std::os::windows::fs::MetadataExt;
use std::os::windows::io::IntoRawHandle;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// A folder directly under the user profile; the app refuses to tidy AppData.
/// `DNMINH_CARE_TEST_ROOT` names another parent, for computers that keep work on another drive.
struct Place(PathBuf);
impl Place {
    fn new(name: &str) -> Place {
        let base =
            std::env::var_os("DNMINH_CARE_TEST_ROOT").filter(|v| !v.is_empty()).map_or_else(|| PathBuf::from(files::home()), PathBuf::from);
        let p = base.join(format!("care-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Place(p)
    }
    fn s(&self) -> String {
        self.0.to_str().unwrap().to_owned()
    }
    fn put(&self, name: &str, data: &[u8], days: u64) -> PathBuf {
        let p = self.0.join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, data).unwrap();
        age(&p, days);
        p
    }
    fn tree(&self) -> Vec<(String, u64)> {
        fn go(base: &Path, d: &Path, out: &mut Vec<(String, u64)>) {
            for e in fs::read_dir(d).unwrap().flatten() {
                let m = e.metadata().unwrap();
                let rel = e.path().strip_prefix(base).unwrap().to_str().unwrap().to_owned();
                out.push((rel, if m.is_dir() { u64::MAX } else { m.len() }));
                if m.is_dir() {
                    go(base, &e.path(), out);
                }
            }
        }
        let mut v = Vec::new();
        go(&self.0, &self.0, &mut v);
        v.sort();
        v
    }
}
impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn age(p: &Path, days: u64) {
    let t = SystemTime::now() - Duration::from_secs(days * 86_400);
    let f = File::options().write(true).open(p).unwrap();
    f.set_times(FileTimes::new().set_accessed(t).set_modified(t).set_created(t)).unwrap();
}

fn sleeper() -> std::process::Child {
    Command::new("ping").args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap()
}

#[test]
fn memory_figures_make_sense() {
    let m = memory::read();
    assert!(m.total > 256 << 20 && m.available < m.total && m.cached <= m.available, "{m:?}");
    assert!((1..=100).contains(&m.load));
}

#[test]
fn lists_processes_and_groups_them() {
    let _c = Com::new();
    let mut s = process::Sampler::new();
    s.processes();
    std::thread::sleep(Duration::from_millis(300));
    let all = s.processes();
    let me = all.iter().find(|p| p.pid == std::process::id()).expect("own process");
    assert!(me.path.to_lowercase().ends_with(&me.name.to_lowercase()), "{me:?}");
    assert!(me.memory > 0 && me.created > 0);
    let g = s.groups(&|_| false, &|_| None);
    let own = g.iter().find(|g| g.pids.iter().any(|p| p.0 == std::process::id())).unwrap();
    assert_eq!(own.verdict, Verdict::Protected);
    let total: u64 = g.iter().map(|g| g.memory).sum();
    assert!(total < memory::read().total * 2);
    // What a process has used so far is known from its first reading on.
    let (cpu, _) = s.spent(me.pid, me.created).expect("own counters");
    assert!(cpu < 3_600_000, "{cpu}");
    // The desktop of whoever runs the tests, where there is one, was there first.
    if let Some(born) = s.shell_born() {
        assert!(born <= me.created, "{born} {}", me.created);
    }
}

#[test]
fn trims_slows_and_closes_a_process() {
    let _c = Com::new();
    let mut child = sleeper();
    std::thread::sleep(Duration::from_millis(400));
    let mut s = process::Sampler::new();
    let p = s.processes().into_iter().find(|p| p.pid == child.id()).expect("child in list");
    let id = (p.pid, p.created);
    assert!(memory::set_eco(id.0, id.1, true));
    assert!(memory::set_eco(id.0, id.1, false));
    assert!(memory::trim(id.0, id.1));
    // A recycled PID has another start time and must be left alone.
    assert!(!memory::trim(id.0, id.1 + 1));
    assert!(!process::close(&[(id.0, id.1 + 1)], true) || child.try_wait().unwrap().is_none());
    assert!(child.try_wait().unwrap().is_none(), "closed the wrong process");
    assert!(process::close(&[id], true));
    std::thread::sleep(Duration::from_millis(200));
    assert!(child.try_wait().unwrap().is_some());
}

/// The promise of the big button: an idle app gives its memory back and lives on.
#[test]
fn trimming_gives_memory_back() {
    let _c = Com::new();
    let hold = "$a = [byte[]]::new(600MB); for ($i = 0; $i -lt $a.Length; $i += 4096) { $a[$i] = 1 }; 'full'; Start-Sleep 60";
    let mut child = Command::new("powershell").args(["-NoProfile", "-Command", hold]).stdout(Stdio::piped()).spawn().unwrap();
    let mut line = String::new();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(child.stdout.take().unwrap()), &mut line).unwrap();
    assert_eq!(line.trim(), "full");
    let mut s = process::Sampler::new();
    let mut look = || s.processes().into_iter().find(|p| p.pid == child.id()).expect("child in list");
    let (full, before) = (look(), memory::read());
    assert!(full.memory > 600 << 20, "{full:?}");
    let reduced = memory::trim_measured(full.pid, full.created).unwrap();
    println!("Working set reduction {} MB", reduced >> 20);
    assert!(reduced > 500 << 20);
    let t = std::time::Instant::now();
    for _ in 0..8 {
        std::thread::sleep(Duration::from_millis(300));
        let gained = (memory::read().available as i64 - before.available as i64) >> 20;
        println!("{} ms after trimming: app {} MB, {gained} MB more available", t.elapsed().as_millis(), look().memory >> 20);
    }
    assert!(look().memory < 100 << 20);
    assert!(child.try_wait().unwrap().is_none());
    child.kill().unwrap();
}

#[test]
fn finds_second_copies_of_large_files() {
    let p = Place::new("twins");
    let never = std::sync::atomic::AtomicBool::new(false);
    let data = |seed: u8| (0..700_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8 ^ seed).collect::<Vec<u8>>();
    let film = p.put(r"Phim\kỷ niệm.mp4", &data(1), 90);
    let copy = p.put(r"Downloads\kỷ niệm (1).mp4", &data(1), 5);
    // Same size and same samples; only a byte far from them differs.
    let mut near = data(1);
    near[200_000] ^= 1;
    p.put(r"Phim\bản dựng.mp4", &near, 30);
    p.put(r"Phim\khác.mp4", &data(2), 30);
    // One file under two names takes its space only once.
    fs::hard_link(&film, p.0.join(r"Phim\tên khác.mp4")).unwrap();
    let all: Vec<String> = p.tree().into_iter().filter(|x| x.1 != u64::MAX).map(|x| format!(r"{}\{}", p.s(), x.0)).collect();
    assert_eq!(all.len(), 5);

    let mut known = twins::Known::default();
    assert_eq!(twins::find(&all, &mut known, false, &never), [], "nothing is known before reading");
    let found = twins::find(&all, &mut known, true, &never);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].path.as_str(), found[0].bytes), (copy.to_str().unwrap(), 700_000));
    assert!(found[0].kept.contains(r"\Phim\"), "{found:?}");
    assert_eq!(twins::find(&all, &mut known, false, &never), found, "remembered");
    assert!(known.holds(&found[0]));
    assert!(twins::identical(&found[0].path, &found[0].kept, 700_000));
    assert!(!twins::identical(&found[0].path, p.0.join(r"Phim\bản dựng.mp4").to_str().unwrap(), 700_000));
    let letter = p.s().chars().next().unwrap();
    let other = if letter == 'D' { 'C' } else { 'D' };
    assert!(twins::find_in(&all, &mut known, true, &never, Some(other)).is_empty());
    assert_eq!(twins::find_in(&all, &mut known, false, &never, Some(letter)), found);

    // As soon as the copy that stays is touched or gone, nothing may be removed on its account.
    let kept = PathBuf::from(&found[0].kept);
    age(&kept, 1);
    assert!(!known.holds(&found[0]));
    fs::remove_file(&kept).unwrap();
    assert!(!known.holds(&found[0]));
}

#[test]
fn local_drives_and_cached_cloud_exclusion() {
    let drives = disk::drives();
    println!("local: {:?}", drives.iter().map(|d| d.letter).collect::<Vec<_>>());
    let system = std::env::var("SystemDrive").unwrap().chars().next().unwrap();
    assert!(drives.iter().any(|d| d.letter == system));
    let p = Place::new("cloud-scope");
    p.put(r"OneDrive - Org\ignored.bin", b"synced", 4);
    p.put(r"iCloudDrive\ignored.bin", b"synced", 4);
    p.put(r"Google Drive\ignored.bin", b"synced", 4);
    p.put(r"Downloads\kept.bin", b"ok", 4);
    let (_, totals) = disk::measure(vec![p.s()], &Default::default(), 2).unwrap();
    assert_eq!(totals, vec![2]);
}

#[test]
fn drives_given_with_subst_are_left_out() {
    let p = Place::new("alias");
    let free = ('P'..='Y').find(|l| !Path::new(&format!(r"{l}:\")).exists()).expect("a free letter");
    let before = disk::drives();
    assert!(Command::new("subst").arg(format!("{free}:")).arg(&p.0).status().unwrap().success());
    let after = disk::drives();
    let _ = Command::new("subst").arg(format!("{free}:")).arg("/D").status();
    assert_eq!(after.iter().map(|d| d.letter).collect::<String>(), before.iter().map(|d| d.letter).collect::<String>());
}

#[test]
fn measures_folders() {
    let p = Place::new("disk");
    p.put("a.bin", &vec![1; 20 << 20], 0);
    p.put(r"sub\b.bin", &vec![1; 17 << 20], 3);
    p.put(r"sub\deep\c.bin", &vec![1; 40 << 20], 40);
    // A junction back to the top would loop forever if it were followed.
    let _ = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(p.0.join(r"sub\loop")).arg(&p.0).stdout(Stdio::null()).status();
    let g = disk::Progress::default();
    let (m, sum) = disk::measure(vec![p.s()], &g, 4).unwrap();
    assert_eq!(sum, [77 << 20]);
    let mb = |n: u64| n << 20;
    let root = &m[&p.s()];
    assert_eq!(root.bytes, mb(77));
    assert_eq!(root.fresh, [mb(20), mb(37), mb(37)]);
    assert_eq!(m[&format!(r"{}\sub", p.s())].bytes, mb(57));
    assert_eq!(m[&format!(r"{}\a.bin", p.s())].bytes, mb(20));
    assert_eq!(g.files.load(std::sync::atomic::Ordering::Relaxed), 3);
    assert_eq!(disk::sizes_of(vec![p.s(), format!(r"{}\sub\deep", p.s()), r"C:\not here".into()]), [mb(77), mb(40), 0]);
    assert!(!disk::drives().is_empty());
    let _ = fs::remove_dir(p.0.join(r"sub\loop"));
}

/// Threads cut branches into pieces as they go; the sums must not notice.
#[test]
fn sharing_work_does_not_change_the_sums() {
    let p = Place::new("share");
    for a in 0..6 {
        for b in 0..6 {
            let d = p.0.join(format!(r"a{a}\b{b}"));
            for c in 0..5 {
                fs::create_dir_all(d.join(format!(r"c{c}\d"))).unwrap();
                fs::write(d.join(format!(r"c{c}\d\{a}{b}{c}.txt")), vec![7; 100 * a + 10 * b + c]).unwrap();
            }
            fs::File::create(d.join("big.bin")).unwrap().set_len(17 << 20).unwrap();
        }
    }
    let run = |threads| {
        let g = disk::Progress::default();
        let (mut m, sum) = disk::measure(vec![p.s(), format!(r"{}\a3", p.s())], &g, threads).unwrap();
        // Time of the last change is not part of the sums.
        m.values_mut().for_each(|s| s.written = 0);
        (m, sum, g.files.load(std::sync::atomic::Ordering::Relaxed))
    };
    let one = run(1);
    assert_eq!(one.0.len(), 36 + 36 / 6 + 1);
    assert_eq!(one.2, 36 * 6 * 7 / 6);
    for threads in [2, 5, 8, 8, 8] {
        let many = run(threads);
        assert_eq!((many.1, many.2), (one.1.clone(), one.2));
        assert_eq!(many.0, one.0);
    }
}

#[test]
fn cleaning_keeps_new_files_and_never_follows_links() {
    let p = Place::new("junk");
    let precious = Place::new("precious");
    precious.put("ảnh cưới.jpg", b"keep me", 400);
    p.put("old.tmp", b"12345", 10);
    p.put("new.tmp", b"1", 0);
    let ro = p.put(r"d\ro.tmp", b"123", 10);
    let mut perm = fs::metadata(&ro).unwrap().permissions();
    perm.set_readonly(true);
    fs::set_permissions(&ro, perm).unwrap();
    let link = p.0.join("link");
    let _ = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&precious.0).stdout(Stdio::null()).status();
    let t = [junk::Target { dir: p.s(), min_age: 86_400 }];
    let r = junk::purge_targets(&t);
    assert_eq!((r.bytes, r.files), (8, 2));
    assert!(p.0.join("new.tmp").exists() && !p.0.join("old.tmp").exists());
    assert!(precious.0.join("ảnh cưới.jpg").exists());
    // The link itself as a target is refused too.
    let r = junk::purge_targets(&[junk::Target { dir: link.to_str().unwrap().into(), min_age: 0 }]);
    assert_eq!(r.files, 0);
    assert!(precious.0.join("ảnh cưới.jpg").exists());
    let _ = fs::remove_dir(link);
}

#[test]
fn recycle_bin_round_trip() {
    let _c = Com::new();
    let p = Place::new("bin");
    let a = p.put("Hóa đơn.pdf", b"content", 1);
    let s = a.to_str().unwrap().to_owned();
    assert!(recycle::send(&[(s.clone(), 7), (format!(r"{}\none", p.s()), 1)])[0]);
    assert!(!a.exists());
    assert_eq!(recycle::restore(&[s]), [true]);
    assert_eq!(fs::read(&a).unwrap(), b"content");
    // Too large for the bin: must stay where it is instead of vanishing for good.
    assert_eq!(recycle::send(&[(a.to_str().unwrap().into(), u64::MAX)]), [false]);
    assert!(a.exists());
}

fn stored_zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut dir) = (Vec::new(), Vec::new());
    for (n, d) in files {
        let off = out.len() as u32;
        let tail = |v: &mut Vec<u8>| {
            v.extend(0u32.to_le_bytes());
            v.extend((d.len() as u32).to_le_bytes());
            v.extend((d.len() as u32).to_le_bytes());
            v.extend((n.len() as u16).to_le_bytes());
        };
        out.extend([0x50, 0x4b, 3, 4, 20, 0, 0, 8, 0, 0, 0, 0, 0, 0]);
        tail(&mut out);
        out.extend([0, 0]);
        out.extend(n.as_bytes());
        out.extend(*d);
        dir.extend([0x50, 0x4b, 1, 2, 20, 0, 20, 0, 0, 8, 0, 0, 0, 0, 0, 0]);
        tail(&mut dir);
        dir.extend([0; 12]);
        dir.extend(off.to_le_bytes());
        dir.extend(n.as_bytes());
    }
    let (off, n) = (out.len() as u32, files.len() as u16);
    out.extend(&dir);
    out.extend([0x50, 0x4b, 5, 6, 0, 0, 0, 0]);
    out.extend(n.to_le_bytes());
    out.extend(n.to_le_bytes());
    out.extend((dir.len() as u32).to_le_bytes());
    out.extend(off.to_le_bytes());
    out.extend([0, 0]);
    out
}

/// Gives a folder the dates of a time long past, as `age` does for a file.
fn age_dir(p: &Path, days: u64) {
    use std::os::windows::fs::OpenOptionsExt;
    let t = SystemTime::now() - Duration::from_secs(days * 86_400);
    // Windows only hands out a folder to those who ask for it by this flag.
    let f = File::options().write(true).custom_flags(0x0200_0000).open(p).unwrap();
    f.set_times(FileTimes::new().set_accessed(t).set_modified(t).set_created(t)).unwrap();
}

/// The built-in rules with made-up products, suppliers and sites laid over them.
fn sample_book() -> Book {
    Book::with(Some(include_str!("areas-mau.json")))
}

fn sort_job(p: &Place, rules: &Rules, fresh_hours: u32, browser: &[String]) -> organizer::Job {
    organizer::analyse_with(&p.s(), rules, Arc::new(sample_book()), fresh_hours, browser, true, &organizer::Progress::default()).unwrap()
}

/// Where the plan sends an item, by its name.
fn goes<'a>(j: &'a organizer::Job, name: &str) -> &'a Decision {
    j.plan.decisions.iter().find(|d| j.entries[d.entry].name == name).unwrap_or_else(|| panic!("{name} is not in the plan"))
}

fn run_all(p: &Place, j: &organizer::Job) -> organizer::Outcome {
    let todo: Vec<Decision> = j.plan.decisions.iter().filter(|d| d.on).cloned().collect();
    organizer::run(&p.s(), &j.entries, &todo, false, &j.book)
}

#[test]
fn downloads_from_every_place_end_up_in_one_tree_and_come_back() {
    let _com = Com::new();
    let p = Place::new("pack");
    let contents = stored_zip(&[("repo/skills/alpha/SKILL.md", b"hello"), ("repo/package.json", b"{}")]);
    // The same package in the browser's folder and in a folder an earlier version made.
    p.put(r"Chomre Download\caveman-main.zip", &contents, 9);
    p.put(r"File nén\caveman-main.zip", &contents, 8);
    p.put(r"Chomre Download\unfinished.zip.crdownload", b"part", 8);
    p.put(r"Chomre Download\BL_TESU1002005_Draft.pdf", b"bill", 12);
    p.put(r"Tài liệu\Hóa đơn\1C26TAB_00001234.pdf", b"invoice", 30);
    p.put(r"Tài liệu\Hóa đơn\1C26TAB_00001234.xml", b"<xml/>", 30);
    p.put(r"AI\Skills\caveman-main.zip", b"existing", 15);
    p.put("agent-swarm.zip", &stored_zip(&[("bundle/SKILL.md", b"example")]), 8);
    p.put("PROMPT_CAI_DAT_CLAUDE.txt", b"prompt", 3);
    p.put("repo-main.zip", &stored_zip(&[("repo/Cargo.toml", b"cargo")]), 8);
    p.put("photo.zip", &stored_zip(&[("holiday/x.jpg", b"pic")]), 8);
    let before = p.tree();
    let j = sort_job(&p, &Rules::default(), 24, &[]);
    assert_eq!(j.inboxes, ["AI", "Chomre Download", "File nén", "Tài liệu", r"Tài liệu\Hóa đơn"], "what was opened");
    // What already lies in a section of the tree is not looked at.
    assert!(!j.entries.iter().any(|e| e.dir == r"AI\Skills"));
    assert_eq!(goes(&j, "agent-swarm.zip").dest, r"AI\Skills");
    assert_eq!(goes(&j, "agent-swarm.zip").why, "trong gói có SKILL.md");
    assert_eq!(goes(&j, "PROMPT_CAI_DAT_CLAUDE.txt").dest, r"AI\Prompts");
    assert_eq!(goes(&j, "repo-main.zip").dest, r"Hệ thống & App\Mã tham khảo");
    assert_eq!(goes(&j, "photo.zip").dest, r"Ảnh, Video\Ảnh khác");
    assert_eq!(goes(&j, "1C26TAB_00001234.xml").dest, r"Công ty & giấy tờ\Hoá đơn, thuế");
    assert!(goes(&j, "BL_TESU1002005_Draft.pdf").dest.starts_with(r"Hồ sơ nhập khẩu\Theo cont\20"));
    assert_eq!(goes(&j, "unfinished.zip.crdownload").action, Action::Trash(Why::Partial));
    // One of the two identical packages goes; the other joins the skills.
    let twins: Vec<&Decision> = j.plan.decisions.iter().filter(|d| j.entries[d.entry].name == "caveman-main.zip").collect();
    assert_eq!(twins.iter().filter(|d| matches!(d.action, Action::Trash(Why::Duplicate(_)))).count(), 1, "{twins:?}");
    assert_eq!(twins.iter().filter(|d| d.action == Action::Move && d.dest == r"AI\Skills").count(), 1, "{twins:?}");

    let o = run_all(&p, &j);
    assert_eq!((o.moved, o.trashed, o.skipped), (8, 2, 0), "{o:?}");
    // Nothing is overwritten: the package that was there keeps its name and its contents.
    assert_eq!(fs::read(p.0.join(r"AI\Skills\caveman-main.zip")).unwrap(), b"existing");
    assert_eq!(fs::read(p.0.join(r"AI\Skills\caveman-main (2).zip")).unwrap(), contents);
    for d in [
        r"AI\Skills\agent-swarm.zip",
        r"AI\Prompts\PROMPT_CAI_DAT_CLAUDE.txt",
        r"Hệ thống & App\Mã tham khảo\repo-main.zip",
        r"Công ty & giấy tờ\Hoá đơn, thuế\1C26TAB_00001234.pdf",
    ] {
        assert!(p.0.join(d).is_file(), "{d}");
    }
    // Old folders that are empty now are gone; the browser's own folder stays for its next download.
    assert_eq!(o.cleared, 3, "File nén, Tài liệu\\Hóa đơn, Tài liệu");
    assert!(!p.0.join("File nén").exists() && !p.0.join("Tài liệu").exists() && p.0.join("Chomre Download").is_dir());
    // A second look finds nothing left to do.
    let again = sort_job(&p, &Rules::default(), 24, &[]);
    assert!(again.plan.decisions.iter().all(|d| !d.action.is_doing()), "{:?}", again.plan.decisions);

    assert_eq!(organizer::undo(o.id), (13, 0));
    assert_eq!(p.tree(), before);
}

#[test]
fn tidies_a_messy_folder_and_takes_it_back() {
    let _c = Com::new();
    let p = Place::new("messy");
    for n in ["Hóa đơn tháng 1.pdf", "Hóa đơn tháng 2.pdf", "invoice-0231.pdf"] {
        p.put(n, n.as_bytes(), 20);
    }
    let photo = p.put("IMG_2041.jpg", b"jpeg", 20);
    p.put("bài hát.mp3", b"mp3", 20);
    p.put("báo cáo quý.docx", b"same bytes", 30);
    p.put("báo cáo quý (1).docx", b"same bytes", 20);
    p.put("phim.mkv.crdownload", b"half", 9);
    p.put("vừa tải.pdf", b"new", 0);
    p.put("~$báo cáo quý.docx", b"lock", 20);
    p.put("dang-ghi.tmp", b"temp", 20);
    p.put("web.zip", &stored_zip(&[("web/index.html", b"<html>"), ("web/a.js", b"let a")]), 20);
    p.put(r"web\index.html", b"<html>", 20);
    p.put(r"web\a.js", b"let a", 20);
    age_dir(&p.0.join("web"), 20);
    fs::write(
        format!(r"{}\IMG_2041.jpg:Zone.Identifier", p.s()),
        "[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=https://chat.zalo.me/\r\nHostUrl=https://zalo.me/x\r\n",
    )
    .unwrap();
    age(&photo, 20); // writing the mark counts as a change
    fs::create_dir(p.0.join("New folder")).unwrap();
    age_dir(&p.0.join("New folder"), 20);
    // Held open by us, so it must be left alone.
    let busy = p.put("đang mở.xlsx", b"busy", 20);
    use std::os::windows::fs::OpenOptionsExt;
    let hold = File::options().read(true).share_mode(1).open(&busy).unwrap();

    let before = p.tree();
    let job = sort_job(&p, &Rules::default(), 24, &[]);
    let get = |n: &str| goes(&job, n);
    assert_eq!(get("Hóa đơn tháng 1.pdf").dest, r"Công ty & giấy tờ\Hoá đơn, thuế");
    assert_eq!(get("invoice-0231.pdf").dest, r"Hồ sơ nhập khẩu\Chứng từ chưa rõ cont");
    assert_eq!(get("IMG_2041.jpg").dest, r"Ảnh, Video\Ảnh từ Zalo, Telegram");
    let e = &job.entries[get("IMG_2041.jpg").entry];
    assert_eq!((e.host.as_str(), e.server.as_str(), get("IMG_2041.jpg").why.as_str()), ("chat.zalo.me", "zalo.me", "là tệp .jpg"));
    assert_eq!(get("báo cáo quý (1).docx").action, Action::Trash(Why::Duplicate("báo cáo quý.docx".into())));
    assert_eq!(get("phim.mkv.crdownload").action, Action::Trash(Why::Partial));
    assert_eq!(get("New folder").action, Action::Trash(Why::Empty));
    assert!(matches!(get("vừa tải.pdf").action, Action::Stay(_)));
    assert!(matches!(get("đang mở.xlsx").action, Action::Stay(_)));
    for n in ["~$báo cáo quý.docx", "dang-ghi.tmp"] {
        assert_eq!(get(n).action, Action::Stay(care::core::organize::Stay::Temp), "{n}");
    }
    // The archive and the folder it was unpacked into go together, and nothing is dropped for it.
    assert_eq!(
        (get("web.zip").action.clone(), get("web.zip").dest.as_str(), get("web").dest.as_str()),
        (Action::Move, "Chờ xếp", "Chờ xếp")
    );

    let o = organizer::run(&p.s(), &job.entries, &job.plan.decisions, false, &job.book);
    assert_eq!((o.moved, o.trashed, o.skipped), (8, 3, 0), "{o:?}");
    assert!(p.0.join(r"Hồ sơ nhập khẩu\Chứng từ chưa rõ cont\invoice-0231.pdf").exists());
    assert!(p.0.join(r"Chờ xếp\web.zip").exists() && p.0.join(r"Chờ xếp\web\a.js").exists() && !p.0.join("web").exists());
    assert!(
        p.0.join("vừa tải.pdf").exists() && busy.exists() && p.0.join("dang-ghi.tmp").exists() && p.0.join("~$báo cáo quý.docx").exists()
    );

    // Each folder of the tree that received something has its colour now, inside itself.
    assert_eq!(o.icons, 9, "{o:?}");
    for (dir, has_picture) in
        [("Công ty & giấy tờ", true), (r"Công ty & giấy tờ\Hoá đơn, thuế", false), ("Chờ xếp", true), (r"Ảnh, Video\Âm thanh", false)]
    {
        let d = p.0.join(dir);
        let ini = fs::read_to_string(d.join("desktop.ini")).unwrap();
        assert!(ini.contains("IconResource=.care-folder.ico,0") && folder_icon::is_ours(d.to_str().unwrap()), "{dir}: {ini}");
        let attr = |x: &Path| fs::metadata(x).unwrap().file_attributes();
        assert_eq!(
            (attr(&d.join("desktop.ini")) & 6, attr(&d.join(".care-folder.ico")) & 6, attr(&d) & 1),
            (6, 6, 1),
            "{dir}: hidden, system, and the folder marked"
        );
        let ico = fs::read(d.join(".care-folder.ico")).unwrap();
        let book = sample_book();
        let area = &book.areas[book.area_of_folder(dir.split('\\').next().unwrap()).unwrap()];
        assert_eq!(ico, care::core::folder_icon::ico(area.color, area.dark, if has_picture { &area.glyph } else { "" }), "{dir}");
        // Windows itself reads every size out of the file, and Explorer's own lookup finds it.
        for size in care::core::folder_icon::SIZES {
            use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, LoadImageW, HICON, IMAGE_ICON, LR_LOADFROMFILE};
            let w = W::new(d.join(".care-folder.ico").to_str().unwrap());
            // SAFETY: the string outlives the call; the icon is destroyed right after.
            unsafe {
                let h = LoadImageW(None, w.p(), IMAGE_ICON, size as i32, size as i32, LR_LOADFROMFILE)
                    .unwrap_or_else(|e| panic!("{dir} {size}: {e}"));
                DestroyIcon(HICON(h.0)).unwrap();
            }
        }
        use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
        use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICONLOCATION};
        let mut info = SHFILEINFOW::default();
        // SAFETY: the buffer has the size given.
        unsafe {
            SHGetFileInfoW(
                W::new(d.to_str().unwrap()).p(),
                FILE_FLAGS_AND_ATTRIBUTES(0),
                Some(&mut info),
                std::mem::size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICONLOCATION,
            )
        };
        let location = from_wide(&info.szDisplayName);
        assert!(location.to_lowercase().ends_with(r"\.care-folder.ico"), "{dir}: Explorer would show {location:?}");
    }
    // A folder with only its colour in it counts as empty.
    assert!(!folder_icon::is_bare(p.0.join(r"Chờ xếp").to_str().unwrap()));
    let lone = p.0.join(r"Ảnh, Video\Thử rỗng");
    fs::create_dir(&lone).unwrap();
    assert!(folder_icon::set(lone.to_str().unwrap(), b"icon") && folder_icon::is_bare(lone.to_str().unwrap()));
    assert!(folder_icon::clear(lone.to_str().unwrap()) && fs::remove_dir(&lone).is_ok());
    let r = organizer::history().into_iter().find(|r| r.id == o.id).expect("record");
    assert_eq!((r.moved(), r.trashed().0), (8, 3));
    assert_eq!(r.steps.iter().filter(|s| matches!(s, Step::Icon(_))).count(), 9);
    assert!(r.steps.iter().any(|s| matches!(s, Step::Dir(_))));

    assert_eq!(organizer::undo(o.id), (11, 0));
    assert_eq!(p.tree(), before, "folders, icons and all");
    assert!(!organizer::history().iter().any(|r| r.id == o.id));

    // Worked on while the plan was on screen: a copy no longer, whatever its size.
    let copy = p.put("báo cáo quý (1).docx", b"other text", 0);
    let o = organizer::run(&p.s(), &job.entries, &job.plan.decisions, false, &job.book);
    assert_eq!((o.trashed, o.skipped), (2, 1), "{o:?}");
    assert_eq!(fs::read(&copy).unwrap(), b"other text");
    organizer::undo(o.id);
    drop(hold);
}

#[test]
fn a_folder_moves_whole_and_comes_back_whole() {
    let _c = Com::new();
    let p = Place::new("blocks");
    // A build with its archive and checksum, a folder of one container's papers, and a folder nobody can name.
    for f in [
        r"AcmeTrans-1.19.0-win-x64\AcmeTrans.exe",
        r"AcmeTrans-1.19.0-win-x64\resources\app\index.js",
        r"AcmeTrans-1.19.0-win-x64\locales\vi.pak",
    ] {
        p.put(f, f.as_bytes(), 20);
    }
    p.put("AcmeTrans-1.19.0-win-x64.zip", b"zip bytes", 20);
    p.put("AcmeTrans-1.19.0-win-x64.zip.sha256", b"abc", 20);
    for f in ["BL_TESU1002005.pdf", "PL TESU1002005.pdf", "INV TESU1002005.pdf", r"anh\cont 1.jpg"] {
        p.put(&format!(r"New folder (2)\{f}"), f.as_bytes(), 40);
    }
    p.put(r"linh tinh\a.qqq", b"a", 20);
    p.put(r"linh tinh\sau\b.qqq", b"b", 20);
    p.put(r"du-an\.git\HEAD", b"ref", 20);
    p.put(r"du-an\src\main.rs", b"fn main() {}", 20);
    // A folder of the same name is already where one of them is headed.
    p.put(r"Chờ xếp\linh tinh\cu.txt", b"old", 60);
    for d in ["AcmeTrans-1.19.0-win-x64", "New folder (2)", "linh tinh", "du-an"] {
        age_dir(&p.0.join(d), 20);
    }
    let before = p.tree();
    let j = sort_job(&p, &Rules::default(), 24, &[]);
    // One decision for each folder at the top, none for anything inside.
    assert_eq!(j.entries.iter().filter(|e| e.dir.is_empty()).count(), 6);
    assert!(!j.entries.iter().any(|e| ["AcmeTrans.exe", "index.js", "a.qqq", "HEAD", "cont 1.jpg"].contains(&e.name.as_str())));
    let build = r"Hệ thống & App\AcmeTrans\Bản cài";
    for n in ["AcmeTrans-1.19.0-win-x64", "AcmeTrans-1.19.0-win-x64.zip", "AcmeTrans-1.19.0-win-x64.zip.sha256"] {
        assert_eq!(goes(&j, n).dest, build, "{n}");
    }
    let papers = goes(&j, "New folder (2)");
    assert!(papers.dest.starts_with(r"Hồ sơ nhập khẩu\Theo cont\20") && papers.dest.ends_with(r"\TESU1002005"), "{}", papers.dest);
    assert_eq!(papers.why, "3/4 mục bên trong thuộc Hồ sơ nhập khẩu");
    assert_eq!(goes(&j, "du-an").action, Action::Stay(care::core::organize::Stay::Repo));

    let o = run_all(&p, &j);
    assert_eq!((o.moved, o.trashed, o.skipped), (5, 0, 0), "{o:?}");
    // Everything inside came along, in place.
    assert_eq!(
        fs::read(p.0.join(build).join(r"AcmeTrans-1.19.0-win-x64\resources\app\index.js")).unwrap(),
        br"AcmeTrans-1.19.0-win-x64\resources\app\index.js"
    );
    assert!(p.0.join(&papers.dest).join(r"New folder (2)\anh\cont 1.jpg").is_file());
    assert!(!p.0.join("AcmeTrans-1.19.0-win-x64").exists() && !p.0.join("New folder (2)").exists());
    // Two folders of one name are never merged: the newcomer gets a name of its own.
    assert_eq!(fs::read(p.0.join(r"Chờ xếp\linh tinh\cu.txt")).unwrap(), b"old");
    assert!(p.0.join(r"Chờ xếp\linh tinh (2)\sau\b.qqq").is_file() && !p.0.join(r"Chờ xếp\linh tinh\a.qqq").exists());
    assert!(p.0.join(r"du-an\.git\HEAD").is_file());

    assert_eq!(organizer::undo(o.id), (5, 0));
    assert_eq!(p.tree(), before);

    // Removed and made anew while the plan was on screen: it is another folder, and is left alone.
    fs::remove_dir_all(p.0.join("linh tinh")).unwrap();
    p.put(r"linh tinh\khac.txt", b"other", 0);
    let o = run_all(&p, &j);
    assert_eq!((o.moved, o.skipped), (4, 1), "{o:?}");
    assert!(p.0.join(r"linh tinh\khac.txt").is_file());
    organizer::undo(o.id);
}

#[test]
fn the_newest_builds_stay_at_hand_on_disk() {
    let _c = Com::new();
    let p = Place::new("builds");
    for (v, days) in [("1.16.0", 50), ("1.17.0", 40), ("1.18.0", 30), ("1.19.0", 20)] {
        p.put(&format!("AcmeTrans-{v}-win-x64.zip"), v.as_bytes(), days);
    }
    p.put("AcmeTrans-1.16.0-win-x64.zip.sha256", b"sum", 50);
    let before = p.tree();
    let j = sort_job(&p, &Rules::default(), 24, &[]);
    let first = run_all(&p, &j);
    assert_eq!(first.moved, 5);
    let list = |section: &str| {
        let mut v: Vec<String> = fs::read_dir(p.0.join(r"Hệ thống & App\AcmeTrans").join(section))
            .unwrap()
            .flatten()
            .map(|e| e.file_name().into_string().unwrap())
            .filter(|n| !folder_icon::is_mark(n))
            .collect();
        v.sort();
        v
    };
    assert_eq!(list("Bản cài"), ["AcmeTrans-1.17.0-win-x64.zip", "AcmeTrans-1.18.0-win-x64.zip", "AcmeTrans-1.19.0-win-x64.zip"]);
    assert_eq!(list("Bản cũ"), ["AcmeTrans-1.16.0-win-x64.zip", "AcmeTrans-1.16.0-win-x64.zip.sha256"]);

    // A newer build arrives: the oldest of the three makes room.
    p.put("AcmeTrans-1.20.0-win-x64.zip", b"1.20.0", 5);
    let j = sort_job(&p, &Rules::default(), 24, &[]);
    assert_eq!(j.plan.decisions.len(), 2, "{:?}", j.plan.decisions);
    let second = run_all(&p, &j);
    assert_eq!(second.moved, 2);
    assert_eq!(list("Bản cài"), ["AcmeTrans-1.18.0-win-x64.zip", "AcmeTrans-1.19.0-win-x64.zip", "AcmeTrans-1.20.0-win-x64.zip"]);
    assert_eq!(list("Bản cũ"), ["AcmeTrans-1.16.0-win-x64.zip", "AcmeTrans-1.16.0-win-x64.zip.sha256", "AcmeTrans-1.17.0-win-x64.zip"]);
    // Nothing was thrown away at any point.
    assert_eq!((first.trashed, second.trashed), (0, 0));

    assert_eq!(organizer::undo(second.id), (2, 0));
    fs::remove_file(p.0.join("AcmeTrans-1.20.0-win-x64.zip")).unwrap();
    assert_eq!(organizer::undo(first.id), (5, 0));
    assert_eq!(p.tree(), before);
}

#[test]
fn a_chat_apps_folder_is_never_opened_and_a_second_inbox_is() {
    let _c = Com::new();
    let p = Place::new("chat");
    let other = Place::new("inbox2");
    p.put(r"Telegram Desktop\rieng tu.pdf", b"private", 30);
    p.put(r"Telegram Desktop\BL_TESU1002005.pdf", b"private too", 30);
    p.put(r"Chomre Download\Telegram Desktop\khac.jpg", b"x", 30);
    age_dir(&p.0.join("Telegram Desktop"), 30);
    p.put("Hop dong thue kho.pdf", b"contract", 30);
    // A browser that saves somewhere else altogether.
    other.put("PL TESU1002005.pdf", b"list", 30);
    other.put(r"goi\BL_TESU1002005.pdf", b"bill", 30);
    age_dir(&other.0.join("goi"), 30);
    let before = (p.tree(), other.tree());

    let j = sort_job(&p, &Rules::default(), 24, &[other.s()]);
    assert!(j.inboxes.contains(&other.s()), "{:?}", j.inboxes);
    // The chat folder is one line that says why it stays. Nothing in it is known, at any depth.
    let chat: Vec<&Decision> = j.plan.decisions.iter().filter(|d| j.entries[d.entry].name == "Telegram Desktop").collect();
    assert_eq!(chat.len(), 2);
    assert!(chat.iter().all(|d| d.action == Action::Stay(care::core::organize::Stay::Chat) && d.dest.is_empty()));
    let names: Vec<&str> = j.entries.iter().map(|e| e.name.as_str()).collect();
    assert!(!names.iter().any(|n| n.contains("rieng tu") || *n == "BL_TESU1002005.pdf" || *n == "khac.jpg"), "{names:?}");
    let report = organizer::report(&j, false).to_string();
    assert!(!report.contains("rieng tu") && !report.contains("khac.jpg") && report.contains("thư mục riêng của app chat"), "{report}");
    assert_eq!(p.tree(), before.0, "making the report changed nothing");

    // What lies in the other inbox goes into the same tree, a folder there as one block.
    let cont = goes(&j, "PL TESU1002005.pdf").dest.clone();
    assert!(cont.starts_with(r"Hồ sơ nhập khẩu\Theo cont\"), "{cont}");
    assert_eq!(goes(&j, "goi").dest, cont);
    let o = run_all(&p, &j);
    assert_eq!((o.moved, o.skipped), (3, 0), "{o:?}");
    assert!(p.0.join(&cont).join("PL TESU1002005.pdf").is_file() && p.0.join(&cont).join(r"goi\BL_TESU1002005.pdf").is_file());
    assert_eq!(other.tree(), [], "the inbox is empty, and still there");
    assert_eq!(fs::read(p.0.join(r"Telegram Desktop\rieng tu.pdf")).unwrap(), b"private");

    // Later papers of the same container find its folder, whatever month it is by then.
    p.put("HC TESU1002005.pdf", b"health", 2);
    let later = sort_job(&p, &Rules::default(), 24, &[]);
    assert_eq!(goes(&later, "HC TESU1002005.pdf").dest, cont);

    assert_eq!(organizer::undo(o.id), (3, 0));
    fs::remove_file(p.0.join("HC TESU1002005.pdf")).unwrap();
    assert_eq!((p.tree(), other.tree()), before);
}

#[test]
fn the_plan_can_be_written_out_without_doing_anything() {
    let _c = Com::new();
    let p = Place::new("dry");
    p.put("BL_TESU1002005.pdf", b"bill", 30);
    p.put("khong ro.bin", b"?", 30);
    p.put("vừa tải.pdf", b"new", 0);
    p.put(r"AcmeTrans-ipa (3)\AcmeTrans.ipa", b"ipa", 30);
    age_dir(&p.0.join("AcmeTrans-ipa (3)"), 30);
    let before = p.tree();
    let r = organizer::report(&sort_job(&p, &Rules::default(), 24, &[]), false);
    let total = &r["tong"];
    assert_eq!(
        (
            total["so_muc"].as_u64(),
            total["xep"].as_u64(),
            total["cho_xep"].as_u64(),
            total["thu_muc_chuyen_ca_khoi"].as_u64(),
            total["de_yen"].as_u64()
        ),
        (Some(4), Some(3), Some(1), Some(1), Some(1))
    );
    assert_eq!(r["de_yen_vi"]["mới tải, chưa đến hạn xếp"], 1);
    let bill = r["muc"].as_array().unwrap().iter().find(|m| m["nguon"].as_str().unwrap().ends_with("BL_TESU1002005.pdf")).unwrap();
    assert_eq!(
        (bill["viec"].as_str(), bill["mang"].as_str(), bill["do_chac"].as_u64(), bill["vi_sao"].as_str()),
        (Some("xếp"), Some("Hồ sơ nhập khẩu"), Some(95), Some("tên có số cont TESU1002005"))
    );
    assert!(
        bill["dich"].as_str().unwrap().starts_with(&format!(r"{}\Hồ sơ nhập khẩu\Theo cont\", p.s()))
            && bill["hang_muc"].as_str().unwrap().starts_with("Theo cont")
    );
    assert_eq!(r["theo_mang"].as_array().unwrap().len(), 3);
    // Taking new files too, as for the first big tidy-up.
    let all = organizer::report(&sort_job(&p, &Rules::default(), 0, &[]), true);
    assert_eq!(
        (all["tong"]["xep"].as_u64(), all["tong"]["de_yen"].as_u64(), all["tinh_ca_tep_moi"].as_bool()),
        (Some(4), Some(0), Some(true))
    );
    assert_eq!(p.tree(), before);
}

/// Runs the app itself with these arguments, its data kept in `data`. Returns the exit code and what it printed.
fn care(data: &Place, args: &[&str]) -> (i32, serde_json::Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_dnminh-care")).args(args).env("DNMINH_CARE_DATA", data.s()).output().unwrap();
    (out.status.code().unwrap_or(-1), serde_json::from_slice(&out.stdout).unwrap_or(serde_json::Value::Null))
}

/// Files below a folder that are somebody's, not the look this app gives a folder.
fn count_files(dir: &Path) -> usize {
    fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| if e.path().is_dir() { count_files(&e.path()) } else { !folder_icon::is_mark(e.file_name().to_str().unwrap()) as usize })
        .sum()
}

#[test]
fn a_whole_folder_is_tidied_without_a_window_and_comes_back_exactly() {
    let p = Place::new("apply");
    let data = Place::new("apply-data");
    let outside = Place::new("apply-src");
    for i in 0..40 {
        p.put(&format!("Hợp đồng số {i} giai đoạn 2.pdf"), format!("contract {i}").as_bytes(), 30);
        p.put(&format!(r"Chomre Download\BL_TESU1002005_bản_{i}.pdf"), format!("bill {i}").as_bytes(), 30);
        p.put(&format!("Ảnh chụp đám cưới {i}.jpg"), format!("jpeg {i}").as_bytes(), 30);
    }
    for i in 0..20 {
        // Folders with folders in them, and names nobody can place.
        p.put(&format!(r"Thư mục dự án {i}\con\cháu\tệp {i}.txt"), b"deep", 30);
        p.put(&format!(r"Thư mục dự án {i}\ghi chú.txt"), b"note", 30);
        age_dir(&p.0.join(format!("Thư mục dự án {i}")), 30);
        p.put(&format!("không rõ {i}.bin"), format!("? {i}").as_bytes(), 30);
    }
    for i in 0..15 {
        // The same bytes twice, under the name a browser gives a second download.
        p.put(&format!("Bảng kê {i}.xlsx"), format!("same sheet {i:04}").as_bytes(), 40);
        p.put(&format!(r"Chomre Download\Bảng kê {i} (1).xlsx"), format!("same sheet {i:04}").as_bytes(), 30);
    }
    for v in 10..18 {
        p.put(&format!("dnminh-care-1.{v}.0-win-x64.zip"), format!("build {v}").as_bytes(), 60 - v);
    }
    for i in 0..10 {
        p.put(&format!(r"Tài liệu\Hóa đơn\Hóa đơn điện tháng {i}.pdf"), format!("invoice {i}").as_bytes(), 50);
        p.put(&format!(r"File nén\gói lưu {i}.zip"), format!("zip {i}").as_bytes(), 50);
    }
    for i in 0..5 {
        p.put(&format!("{} {i}.pdf", "tên rất dài ".repeat(16)), format!("long {i}").as_bytes(), 30);
    }
    p.put("invoice (1).pdf", b"one", 30);
    p.put("invoice (2).pdf", b"two!", 30);
    // Things that must stay exactly where they are.
    p.put("~$Hợp đồng.docx", b"lock", 30);
    p.put("đang ghi.tmp", b"temp", 30);
    p.put("phim.mkv.crdownload", b"half", 30);
    p.put("rỗng.txt", b"", 30);
    p.put("vừa tải.pdf", b"new", 0);
    p.put(r"Telegram Desktop\riêng tư.pdf", b"private", 30);
    fs::create_dir(p.0.join("New folder")).unwrap();
    for d in ["Telegram Desktop", "New folder"] {
        age_dir(&p.0.join(d), 30);
    }
    // A second name for a file that also lives elsewhere, as in a rehearsal copy made of hard links.
    let original = outside.put("bản gốc.pdf", b"shared bytes of a contract", 30);
    fs::hard_link(&original, p.0.join("Hợp đồng liên kết cứng.pdf")).unwrap();

    let before = p.tree();
    let files = count_files(&p.0);
    assert!(before.len() > 300, "{}", before.len());
    let report = data.0.join("báo cáo.json");
    let root = p.s();
    let inbox = format!(r"{root}\Chomre Download");

    // Writing the plan out changes nothing.
    let plan = data.0.join("kế hoạch.json");
    assert_eq!(care(&data, &["--sort-plan", plan.to_str().unwrap(), "--sort-root", &root, "--inbox", &inbox]).0, 0);
    let planned: serde_json::Value = serde_json::from_slice(&fs::read(&plan).unwrap()).unwrap();
    assert_eq!(
        (planned["goc"].as_str(), planned["hop_den"][0].as_str(), planned["tong"]["ban_trung"].as_u64()),
        (Some(root.as_str()), Some(inbox.as_str()), Some(15))
    );
    assert_eq!(p.tree(), before);

    let (code, said) =
        care(&data, &["--sort-apply", "--all", "--sort-root", &root, "--inbox", &inbox, "--report", report.to_str().unwrap()]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(said, serde_json::from_slice::<serde_json::Value>(&fs::read(&report).unwrap()).unwrap(), "the file holds what was printed");
    let id = said["ma_nhat_ki"].as_i64().unwrap();
    let moved = said["da_chuyen"]["tong"].as_u64().unwrap();
    assert!(id > 0 && said["loi"].is_null());
    assert_eq!(
        (said["vao_thung_rac"].as_u64(), said["da_chuyen"]["thu_muc"].as_u64(), said["ke_hoach"]["ban_trung_de_rieng"].as_u64()),
        (Some(0), Some(20), Some(15))
    );
    assert_eq!((moved, said["bo_qua"].as_u64(), said["thu_muc_cu_rong_da_go"].as_u64()), (227, Some(0), Some(3)), "{said}");
    // Not one file fewer, not one more.
    assert_eq!(count_files(&p.0), files);
    // Copies wait for the owner under their own names; the newest builds are at hand, the rest set apart.
    let in_dir = |rel: &str| {
        fs::read_dir(p.0.join(rel)).unwrap().flatten().filter(|e| !folder_icon::is_mark(e.file_name().to_str().unwrap())).count()
    };
    assert_eq!(
        (in_dir(r"Chờ xếp\Bản trùng"), in_dir(r"Hệ thống & App\DNMINH Care\Bản cài"), in_dir(r"Hệ thống & App\DNMINH Care\Bản cũ")),
        (15, 3, 5)
    );
    assert!(
        p.0.join(r"Chờ xếp\Bản trùng\Bảng kê 3 (1).xlsx").is_file()
            && p.0.join(r"Hệ thống & App\DNMINH Care\Bản cài\dnminh-care-1.17.0-win-x64.zip").is_file()
    );
    assert!(p.0.join(r"Chờ xếp\Thư mục dự án 7\con\cháu\tệp 7.txt").is_file());
    assert!(
        p.0.join(r"Công ty & giấy tờ\Hợp đồng").join(format!("{} 4.pdf", "tên rất dài ".repeat(16))).is_file()
            || p.0.join("Chờ xếp").join(format!("{} 4.pdf", "tên rất dài ".repeat(16))).is_file()
    );
    // The other name of a hard-linked file is untouched, and both still are one file.
    assert_eq!(fs::read(&original).unwrap(), b"shared bytes of a contract");
    let linked = p.0.join(r"Công ty & giấy tờ\Hợp đồng\Hợp đồng liên kết cứng.pdf");
    assert_eq!(fs::read(&linked).unwrap(), b"shared bytes of a contract");
    fs::write(&linked, b"SHARED BYTES OF A CONTRACT").unwrap();
    assert_eq!(fs::read(&original).unwrap(), b"SHARED BYTES OF A CONTRACT", "written through one name, read through the other");
    age(&linked, 30);
    // What a program is using, what was half downloaded, what is new and what a chat app keeps: all in place.
    for stay in [
        "~$Hợp đồng.docx",
        "đang ghi.tmp",
        "phim.mkv.crdownload",
        "rỗng.txt",
        r"Telegram Desktop\riêng tư.pdf",
        "New folder",
        "Chomre Download",
    ] {
        assert!(p.0.join(stay).exists(), "{stay}");
    }
    assert!(!p.0.join("Tài liệu").exists() && !p.0.join("File nén").exists());

    // Asked again, it finds nothing to do.
    let (code, again) = care(&data, &["--sort-apply", "--all", "--keep-dupes", "--sort-root", &root, "--inbox", &inbox]);
    assert_eq!((code, again["da_chuyen"]["tong"].as_u64(), again["ma_nhat_ki"].as_i64()), (0, Some(0), Some(0)), "{again}");

    // Taken back, the folder is what it was: every path, every size, no folder or icon left behind.
    let (code, undone) = care(&data, &["--sort-undo", "last"]);
    assert_eq!(
        (code, undone["ma_nhat_ki"].as_i64(), undone["da_tra_ve_cho_cu"].as_u64(), undone["khong_tra_duoc"].as_u64()),
        (0, Some(id), Some(moved), Some(0)),
        "{undone}"
    );
    assert_eq!(p.tree(), before);
    assert_eq!(fs::read(&original).unwrap(), b"SHARED BYTES OF A CONTRACT");

    // Nothing left to take back; a number that is no record; an argument that is missing.
    assert_eq!(care(&data, &["--sort-undo", "last"]).0, 1);
    assert_eq!(care(&data, &["--sort-undo", "12345"]).0, 1);
    assert_eq!((care(&data, &["--sort-undo"]).0, care(&data, &["--sort-plan", "--all"]).0), (2, 2));
    // Without --all the new file waits its time; by record number works as well as "last".
    let (code, later) = care(&data, &["--sort-apply", "--sort-root", &root, "--inbox", &inbox]);
    assert_eq!((code, later["da_chuyen"]["tong"].as_u64()), (0, Some(moved - 1)), "{later}");
    assert!(p.0.join("vừa tải.pdf").is_file());
    assert_eq!(care(&data, &["--sort-undo", &later["ma_nhat_ki"].to_string()]).0, 0);
    assert_eq!(p.tree(), before);
}

#[test]
fn refuses_dangerous_folders() {
    let home = files::home();
    for p in [r"C:\", r"C:\Windows", r"C:\Program Files", r"C:\Users", &home, &format!(r"{home}\AppData\Local"), r"\\server\share\x"] {
        assert!(!organizer::is_allowed(p), "{p}");
    }
    assert!(organizer::is_allowed(&format!(r"{home}\Downloads")));
    assert!(organizer::is_allowed(r"D:\Tải về"));
}

#[test]
fn own_startup_entry_switches() {
    // On a computer where the app is installed this is its real entry: remember it word for word.
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    const OWN: &str = "DNMINH Care";
    let command = reg::Key::read(reg::HKCU, RUN).and_then(|k| k.string(OWN));
    let choice = reg::Key::read(reg::HKCU, APPROVED).and_then(|k| k.binary(OWN));

    assert!(startup::set_own(true) && startup::own_on());
    assert!(startup::set_own(false) && !startup::own_on());

    // Turning it on again from here would start this test program at sign-in instead of the app.
    if let Some(c) = &command {
        reg::Key::write(reg::HKCU, RUN).unwrap().set_string(OWN, c).unwrap();
    }
    if let Some(b) = &choice {
        reg::Key::write(reg::HKCU, APPROVED).unwrap().set_binary(OWN, b).unwrap();
    }
    assert_eq!(reg::Key::read(reg::HKCU, RUN).and_then(|k| k.string(OWN)), command);
    assert_eq!(reg::Key::read(reg::HKCU, APPROVED).and_then(|k| k.binary(OWN)), choice);
}

#[test]
fn startup_entries_can_be_switched_off_and_on() {
    let _c = Com::new();
    let p = Place::new("startup");
    let exe = p.put("test app.exe", b"MZ", 0);
    let exe = exe.to_str().unwrap();
    let run = reg::Key::write(reg::HKCU, r"Software\Microsoft\Windows\CurrentVersion\Run").unwrap();
    run.set_string("care-test-entry", &format!(r#""{exe}" --tray"#)).unwrap();
    run.set_string("care-test-gone", &format!(r#""{}\removed.exe""#, p.s())).unwrap();
    let find = || startup::list().into_iter().find(|e| e.id == "care-test-entry").expect("entry");
    let e = find();
    assert!(e.on && e.path == exe);
    // What was removed without cleaning up after itself starts nothing.
    assert!(!startup::list().iter().any(|e| e.id == "care-test-gone"));
    run.delete("care-test-gone").unwrap();
    assert_eq!(startup::set(&e, false), startup::Outcome::Done);
    assert!(!find().on);
    assert_eq!(startup::set(&e, true), startup::Outcome::Done);
    assert!(find().on);
    run.delete("care-test-entry").unwrap();
    let _ = reg::Key::write(reg::HKCU, r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run")
        .map(|k| k.delete("care-test-entry"));
}

#[test]
fn read_only_queries_do_not_fail() {
    let _c = Com::new();
    let u = usage::Usage::default();
    let apps = installed::list(&u, false);
    for a in &apps {
        assert!(!a.name.is_empty());
    }
    println!("{} apps, first {:?}", apps.len(), apps.first());
    println!("battery {:?} mode {:?} ssd {:?} uptime {}", battery::read(), battery::mode(), battery::ssd(), battery::uptime());
    println!("history {} startup {}", usage::explorer_history().len(), startup::list().len());
    println!("recycle {:?} idle {} sound {:?}", recycle::info(), desktop::idle_seconds(), audio::active());
    for k in junk::KINDS {
        println!("{} {:?}", k.id, junk::measure(k.id));
    }
    let s = Settings::default();
    assert!(!s.is_kept("x"));
    assert!(battery::uptime() > 0);
}

#[test]
fn sensors_answer_with_sane_figures() {
    let (name, mhz) = sensors::chip();
    println!("chip {name:?}, {mhz} MHz");
    assert!(!name.is_empty());
    let mut s = sensors::Sensors::new();
    let first = s.read();
    assert!(first.disk.is_none() && first.net.is_none(), "speeds need two readings");
    // Something for the disk to carry meanwhile.
    let place = Place::new("sensors");
    place.put("load.bin", &vec![7u8; 16 << 20], 0);
    std::thread::sleep(Duration::from_millis(1100));
    let r = s.read();
    println!("first {first:?}\nthen {r:?}");
    if let Some(c) = r.cpu_celsius {
        assert!((15.0..125.0).contains(&c), "{c}");
    }
    if let Some(m) = r.cpu_mhz {
        assert!((100..10_000).contains(&m), "{m}");
    }
    for g in &r.gpus {
        assert!(!g.name.is_empty());
        assert!((0.0..=100.0).contains(&g.load), "{}", g.load);
        assert!(g.celsius.is_none_or(|c| (0.0..150.0).contains(&c)));
    }
    if let Some((_, _, busy)) = r.disk {
        assert!((0.0..=100.0).contains(&busy), "{busy}");
    }
    // A third reading goes as well as the second: nothing is used up by asking.
    std::thread::sleep(Duration::from_millis(300));
    let again = s.read();
    assert_eq!(again.gpus.len(), r.gpus.len());
    assert_eq!(again.disk.is_some(), r.disk.is_some());
}

// ---- the file table of a drive ----------------------------------------------------------------

/// Has Windows write down what it still holds in memory about a drive, so that the table on the
/// disk knows as much as the folders do.
fn settle(letter: char) {
    use windows::Win32::Storage::FileSystem::*;
    let name: Vec<u16> = format!(r"\\.\{letter}:").encode_utf16().chain([0]).collect();
    // SAFETY: the handle is closed below.
    unsafe {
        let h = CreateFileW(
            windows::core::PCWSTR(name.as_ptr()),
            FILE_GENERIC_READ.0 | FILE_GENERIC_WRITE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
        .expect("the volume opens");
        FlushFileBuffers(h).expect("flush");
        let _ = windows::Win32::Foundation::CloseHandle(h);
    }
}

/// Starts the copy that reads the tables; here it needs no question because the tests run as
/// administrator already.
fn table_helper() -> (Handle, String) {
    let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_nanos() as u64;
    let name = format!("dnminh-care-mft-{:016x}{stamp:016x}", std::process::id() as u64);
    let child = Command::new(env!("CARGO_BIN_EXE_dnminh-care")).args(["--admin", "mft", &name]).spawn().unwrap();
    (Handle(windows::Win32::Foundation::HANDLE(child.into_raw_handle())), name)
}

/// The token of the same user with the administrator group switched off and at the level of
/// an ordinary program, as Windows gives it to programs that were not started as administrator.
struct Plain;
impl Plain {
    fn token() -> windows::Win32::Foundation::HANDLE {
        use windows::Win32::Foundation::{CloseHandle, HANDLE};
        use windows::Win32::Security::*;
        use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
        // SAFETY: plain structs with their sizes; the token is left open for the test's lifetime.
        unsafe {
            let (mut own, mut less, mut act) = (HANDLE::default(), HANDLE::default(), HANDLE::default());
            OpenProcessToken(GetCurrentProcess(), TOKEN_ALL_ACCESS, &mut own).unwrap();
            let (mut sid, mut n) = ([0u32; 17], 68u32);
            let admins = PSID(sid.as_mut_ptr() as *mut _);
            CreateWellKnownSid(WinBuiltinAdministratorsSid, None, Some(admins), &mut n).unwrap();
            let off = [SID_AND_ATTRIBUTES { Sid: admins, Attributes: 0 }];
            CreateRestrictedToken(own, DISABLE_MAX_PRIVILEGE, Some(&off), None, None, &mut less).unwrap();
            let (mut level, mut n) = ([0u32; 17], 68u32);
            let medium = PSID(level.as_mut_ptr() as *mut _);
            CreateWellKnownSid(WinMediumLabelSid, None, Some(medium), &mut n).unwrap();
            let label = TOKEN_MANDATORY_LABEL { Label: SID_AND_ATTRIBUTES { Sid: medium, Attributes: 0x20 } };
            let set = SetTokenInformation(
                less,
                TokenIntegrityLevel,
                &label as *const _ as *const _,
                size_of::<TOKEN_MANDATORY_LABEL>() as u32 + n,
            );
            println!("level of an ordinary program: {set:?}");
            DuplicateTokenEx(less, TOKEN_ALL_ACCESS, None, SecurityImpersonation, TokenImpersonation, &mut act).unwrap();
            let mut member = Default::default();
            let asked = CheckTokenMembership(Some(act), admins, &mut member);
            println!("administrator group in that token: {asked:?} {}", member.as_bool());
            for h in [own, less] {
                let _ = CloseHandle(h);
            }
            act
        }
    }
}

#[test]
fn the_file_table_gives_what_walking_gives() {
    if !elevate::is_admin() {
        println!("needs administrator rights: skipped");
        return;
    }
    let place = Place::new("table");
    place.put(r"Phim\phim dài.mkv", &vec![1u8; 40 << 20], 0);
    place.put(r"Phim\phụ đề.srt", b"1", 0);
    let a = place.put(r"Tài liệu\a.bin", &vec![2u8; 17 << 20], 40);
    place.put(r"Tài liệu\Sâu\b.bin", &vec![3u8; 33 << 20], 3);
    // A second name for a file, a way into a folder from elsewhere, and a file with holes.
    fs::hard_link(&a, place.0.join(r"Phim\a lần nữa.bin")).unwrap();
    let link = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(place.0.join("Lối tắt"))
        .arg(place.0.join("Phim"))
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(link.success());
    let holes = place.put("thưa.vhdx", b"", 0);
    assert!(Command::new("fsutil").args(["sparse", "setflag"]).arg(&holes).stdout(Stdio::null()).status().unwrap().success());
    {
        use std::io::{Seek, SeekFrom, Write};
        let mut f = File::options().write(true).open(&holes).unwrap();
        f.set_len(200 << 20).unwrap();
        f.seek(SeekFrom::Start(100 << 20)).unwrap();
        f.write_all(&vec![5u8; 20 << 20]).unwrap();
    }
    let letter = place.s().chars().next().unwrap();
    settle(letter);

    let (walked, _) = disk::measure(vec![place.s()], &disk::Progress::default(), 4).unwrap();
    let (t, mut seen) = (std::time::Instant::now(), (0, 0));
    let table = mft::read(letter, &mut |f, b| {
        seen = (f, b);
        true
    })
    .expect("the table can be read");
    println!("table of {letter}: {} files, {} GB, {} large items, {:.1} s", seen.0, seen.1 >> 30, table.len(), t.elapsed().as_secs_f32());
    let ours: BTreeMap<_, _> = table.iter().filter(|(p, _)| p.starts_with(&place.s())).collect();
    let theirs: BTreeMap<_, _> = walked.iter().collect();
    println!("table {ours:#?}\nwalk {theirs:#?}");
    assert_eq!(ours, theirs);
    assert_eq!(theirs.len(), 8, "the folder, two folders in it and five files");
}

#[test]
fn the_programs_of_a_drive_read_the_same_both_ways() {
    if !elevate::is_admin() {
        println!("needs administrator rights: skipped");
        return;
    }
    let letter = env("SystemDrive").chars().next().unwrap();
    settle(letter);
    let t = std::time::Instant::now();
    let table = mft::read(letter, &mut |_, _| true).expect("the table can be read");
    let fast = t.elapsed().as_secs_f32();
    // Where the other tests leave no files: programs, their data, and what is counted of Windows.
    let roots: Vec<String> =
        [r"Program Files", r"Program Files (x86)", r"ProgramData", r"Windows"].iter().map(|d| format!(r"{letter}:\{d}")).collect();
    let t = std::time::Instant::now();
    let (walked, _) = disk::measure(roots.clone(), &disk::Progress::default(), 8).unwrap();
    let slow = t.elapsed().as_secs_f32();
    let inside = |p: &&String| roots.iter().any(|r| p.starts_with(r.as_str()));
    let mb = |b: u64| b >> 20;
    let mut odd = Vec::new();
    for p in walked.keys() {
        match table.get(p) {
            None => odd.push(format!("only walked  {:>7} MB  {p}", mb(walked[p].bytes))),
            Some(s) if s.bytes.abs_diff(walked[p].bytes) > (walked[p].bytes / 100).max(1 << 20) => {
                odd.push(format!("differs  {:>7} MB walked, {:>7} MB table  {p}", mb(walked[p].bytes), mb(s.bytes)))
            }
            _ => {}
        }
    }
    for p in table.keys().filter(inside).filter(|p| !walked.contains_key(*p)) {
        odd.push(format!("only table  {:>7} MB  {p}", mb(table[p].bytes)));
    }
    odd.sort();
    let part = table.keys().filter(inside).count();
    println!(
        "drive {letter}: table {} items in {fast:.1} s; of them {part} here, walk {} items in {slow:.1} s, {} differ",
        table.len(),
        walked.len(),
        odd.len()
    );
    for o in odd.iter().take(150) {
        println!("  {o}");
    }
    assert!(walked.len() > 20, "{}", walked.len());
    // Windows and its guard keep writing while both look.
    assert!(odd.len() <= walked.len() / 50 + 3, "{} of {} differ", odd.len(), walked.len());
}

/// A second account on this computer without administrator rights. It is removed again.
struct Guest {
    name: String,
    token: windows::Win32::Foundation::HANDLE,
}
impl Guest {
    fn new() -> Option<Guest> {
        use windows::Win32::Security::{LogonUserW, LOGON32_LOGON_INTERACTIVE, LOGON32_PROVIDER_DEFAULT};
        let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().subsec_nanos();
        let name = format!("care{}", std::process::id() % 100_000);
        // Beyond fourteen characters the tool stops to ask a question.
        let word = format!("Kx9!{:08}aQ", stamp % 100_000_000);
        let made = Command::new("net").args(["user", &name, &word, "/add"]).output().ok()?;
        if !made.status.success() {
            println!("no second account: {}", String::from_utf8_lossy(&made.stderr).trim());
            return None;
        }
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (n, w) = (wide(&name), wide(&word));
        let mut token = Default::default();
        // SAFETY: the strings outlive the call; the token is closed in Drop.
        let on = unsafe {
            LogonUserW(
                windows::core::PCWSTR(n.as_ptr()),
                windows::core::w!("."),
                windows::core::PCWSTR(w.as_ptr()),
                LOGON32_LOGON_INTERACTIVE,
                LOGON32_PROVIDER_DEFAULT,
                &mut token,
            )
        };
        let g = Guest { name, token };
        match on {
            Ok(()) => Some(g),
            Err(e) => {
                println!("the second account cannot log on: {e}");
                None
            }
        }
    }
}
impl Drop for Guest {
    fn drop(&mut self) {
        // SAFETY: the token is ours.
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.token);
        }
        let _ = Command::new("net").args(["user", &self.name, "/delete"]).output();
    }
}

/// While this lives, the thread acts as someone else.
struct As;
impl As {
    fn token(t: windows::Win32::Foundation::HANDLE) -> As {
        // SAFETY: undone in Drop.
        unsafe { windows::Win32::Security::ImpersonateLoggedOnUser(t).unwrap() };
        As
    }
}
impl Drop for As {
    fn drop(&mut self) {
        // SAFETY: undoes what `token` did to this thread.
        unsafe { windows::Win32::Security::RevertToSelf().unwrap() }
    }
}

#[test]
fn the_helper_tells_no_more_than_the_asker_may_see() {
    if !elevate::is_admin() {
        println!("needs administrator rights: skipped");
        return;
    }
    let letter = env("SystemDrive").chars().next().unwrap();
    // At the top of the drive, where every account may look.
    let place = Place(PathBuf::from(format!(r"{letter}:\care-test-{}-asker", std::process::id())));
    let _ = fs::remove_dir_all(&place.0);
    place.put(r"Mở\thấy.bin", &vec![1u8; 20 << 20], 1);
    place.put(r"Kín\không thấy.bin", &vec![2u8; 31 << 20], 1);
    place.put(r"Kín\Trong\sâu.bin", &vec![3u8; 18 << 20], 1);
    // Only administrators may enter one of the folders.
    let shut = place.0.join("Kín");
    let acl = Command::new("icacls").arg(&shut).args(["/inheritance:r", "/grant:r", "*S-1-5-32-544:(OI)(CI)F"]).output().unwrap();
    assert!(acl.status.success(), "{}", String::from_utf8_lossy(&acl.stdout));
    let now = Command::new("icacls").arg(&shut).output().unwrap();
    println!("the closed folder: {}", String::from_utf8_lossy(&now.stdout).trim());
    settle(letter);
    let shut = shut.to_str().unwrap().to_owned();
    assert_eq!(files::listable(&shut), Some(true));

    // What the copy answers to whoever asks, and whether that one could have looked there.
    let ask = |who: Option<windows::Win32::Foundation::HANDLE>| {
        let (child, name) = table_helper();
        let _as = who.map(As::token);
        let a = mft::talk(&child, &name, &[letter], &disk::Progress::default()).expect("an answer");
        let mut folders: Vec<&str> =
            a.items.iter().map(|(p, s)| if s.is_dir { p.as_str() } else { p.rsplit_once('\\').unwrap().0 }).collect();
        folders.sort();
        folders.dedup();
        let hidden: Vec<&str> = folders.iter().copied().filter(|d| files::listable(&format!(r"{d}\")) == Some(false)).collect();
        let here: BTreeMap<String, u64> = a
            .items
            .iter()
            .filter(|(p, _)| p.starts_with(&place.s()))
            .map(|(p, s)| (p[place.s().len()..].to_owned(), s.bytes >> 20))
            .collect();
        (here, a.items.len(), hidden.iter().map(|d| d.to_string()).collect::<Vec<_>>(), files::listable(&shut), a.walk)
    };
    let expect = |list: &[(&str, u64)]| list.iter().map(|(p, mb)| (p.to_string(), *mb)).collect::<BTreeMap<_, _>>();

    let (all, all_count, hidden, sees, walk) = ask(None);
    println!("as administrator: {all_count} items, here {all:?}");
    assert!(walk.is_empty(), "{walk:?}");
    assert_eq!(sees, Some(true));
    assert_eq!(hidden, Vec::<String>::new());
    assert_eq!(all, expect(&[("", 69), (r"\Kín", 49), (r"\Kín\không thấy.bin", 31), (r"\Kín\Trong\sâu.bin", 18), (r"\Mở\thấy.bin", 20)]));

    // The same user with the administrator part of the token switched off.
    let plain = Plain::token();
    let (part, count, hidden, sees, _) = ask(Some(plain));
    println!("without the administrator group: {count} items, here {part:?}, the closed folder opens: {sees:?}");
    assert_eq!(hidden, Vec::<String>::new());
    if sees == Some(false) {
        assert_eq!(part, expect(&[(r"\Mở\thấy.bin", 20)]));
    }

    // Somebody else altogether.
    if let Some(guest) = Guest::new() {
        let (part, count, hidden, sees, _) = ask(Some(guest.token));
        println!("as another account: {count} of {all_count} items, here {part:?}, the closed folder opens: {sees:?}");
        assert_eq!(sees, Some(false), "the test folder is not closed to others");
        assert_eq!(hidden, Vec::<String>::new());
        assert_eq!(part, expect(&[(r"\Mở\thấy.bin", 20)]));
        assert!(count < all_count);
    }

    // A name that is not ours is refused before anything is opened.
    let refused = Command::new(env!("CARGO_BIN_EXE_dnminh-care")).args(["--admin", "mft", r"..\pipe\x"]).status().unwrap();
    assert!(!refused.success());
}

#[test]
fn loads_icons() {
    let _c = Com::new();
    let exe = format!(r"{}\explorer.exe", env("SystemRoot"));
    let p = icons::load(&exe, 48).expect("explorer icon");
    assert_eq!(p.data.len(), (p.width * p.height * 4) as usize);
    assert!(p.data.chunks_exact(4).any(|c| c[3] > 0));
    assert!(p.data.chunks_exact(4).all(|c| c[0].max(c[1]).max(c[2]) <= c[3]), "not premultiplied");
    let t = icons::load("ext:pdf", 48).expect("type icon");
    assert!(t.width >= 16);
    assert!(icons::load(r"C:\nope\nothing.exe", 48).is_none());
}

#[test]
#[ignore = "measures the whole system drive"]
fn how_fast_is_a_scan() {
    let first = std::env::var("THREADS").ok().and_then(|t| t.parse().ok()).unwrap_or(4);
    // The first round reads the disk, the others what Windows still has in memory.
    for (i, threads) in [first, 1, 2, 4, 8, 16].into_iter().enumerate() {
        let (g, t) = (disk::Progress::default(), std::time::Instant::now());
        let (found, sum) = disk::measure(vec![r"C:\".into()], &g, threads).unwrap();
        let files = g.files.load(std::sync::atomic::Ordering::Relaxed);
        let what = if i == 0 { "cold" } else { "warm" };
        println!("{what} {threads} threads: {files} files, {} GB, {} kept, {:.1} s", sum[0] >> 30, found.len(), t.elapsed().as_secs_f32());
    }
}

// ---- Lụa Dock ------------------------------------------------------------------------------

/// The stand-in for the Dock (`examples/luadock-gia.rs`), copied to a folder of the test's own.
///
/// Cargo itself says where the program is: its folders are laid out differently from one version
/// to the next, so a path worked out from this test's own place is right on one machine only.
fn fake_dock(dir: &Path) -> String {
    static BUILT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let built = BUILT.get_or_init(|| {
        let out = Command::new(env!("CARGO"))
            .args(["build", "--locked", "--example", "luadock-gia", "--message-format=json-render-diagnostics"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .stderr(std::process::Stdio::inherit())
            .output()
            .unwrap();
        assert!(out.status.success(), "the stand-in for the Dock could not be built");
        let said = String::from_utf8_lossy(&out.stdout);
        // `"executable":"D:\\...\\luadock-gia.exe"`, or null for what is not a program.
        let path = said.lines().filter_map(|l| l.split_once(r#""executable":""#)?.1.split('"').next()).next_back();
        PathBuf::from(path.expect("cargo did not say where the stand-in is").replace(r"\\", r"\"))
    });
    fs::create_dir_all(dir).unwrap();
    let exe = dir.join("LuaDock.exe");
    fs::copy(built, &exe).unwrap();
    exe.to_str().unwrap().to_owned()
}

/// The plan was made while nothing used these things. By the time it is carried out one is
/// running, a shortcut opens another, and a third is taken into use halfway through the run.
#[test]
fn what_came_into_use_after_the_plan_is_left_alone_too() {
    use care::core::in_use::InUse;
    let _c = Com::new();
    let p = Place::new("app-in-use-late");
    let dir = p.0.join("Cong cu");
    let tool = fake_dock(&dir);
    fs::write(dir.join("song.txt"), "120000").unwrap();
    let pinned = p.put("ban-ve.pdf", b"drawing", 30);
    let late = p.put("den-sau.pdf", b"comes into use halfway", 30);
    p.put("IMG_2031.jpg", b"picture", 30);
    p.put("IMG_2032.jpg", b"another picture", 30);
    for f in ["LuaDock.exe", "song.txt"] {
        let old = SystemTime::now() - Duration::from_secs(30 * 86400);
        let at = File::options().write(true).open(dir.join(f)).unwrap();
        at.set_times(FileTimes::new().set_modified(old).set_accessed(old).set_created(old)).unwrap();
    }
    age_dir(&dir, 30);
    let nothing = in_use::Gathered::default();
    let j = organizer::analyse_using(
        &p.s(),
        &Rules::default(),
        Arc::new(sample_book()),
        24,
        &[],
        true,
        &organizer::Progress::default(),
        nothing,
    )
    .unwrap();
    for name in ["Cong cu", "ban-ve.pdf", "den-sau.pdf", "IMG_2031.jpg"] {
        assert_eq!(goes(&j, name).action, Action::Move, "{name}");
    }

    let mut running = Command::new(&tool).spawn().unwrap();
    assert!(soon(|| dock::runs_from(&tool)));
    let links = Place::new("app-in-use-late-links");
    shortcut(&links.0.join("Ban ve.lnk"), &pinned, None, "");
    // From the second reading on, something points at the third file as well.
    let readings = std::cell::Cell::new(0);
    let gather = || {
        readings.set(readings.get() + 1);
        let mut set = in_use::gather_from(&[links.s()]).set;
        if readings.get() > 1 {
            set.add_path(late.to_str().unwrap());
            set.seal();
        }
        set
    };
    let gather: &dyn Fn() -> InUse = &gather;
    let mut watch = in_use::Watch::new(gather, (Duration::ZERO, Duration::ZERO));
    let mut todo: Vec<Decision> = j.plan.decisions.iter().filter(|d| d.on).cloned().collect();
    todo.sort_by_key(|d| j.entries[d.entry].name == "den-sau.pdf");
    let o = organizer::run_watching(&p.s(), &j.entries, &todo, organizer::Mode::default(), &j.book, &mut watch);
    running.kill().unwrap();
    let _ = running.wait();
    assert_eq!(o.reasons.get("đang được dùng làm app"), Some(&3), "{o:?}");
    assert_eq!((o.moved, o.skipped), (2, 3), "{o:?}");
    assert!(Path::new(&tool).exists() && pinned.exists() && late.exists());
    assert!(!p.0.join("IMG_2031.jpg").exists());

    // Between two full readings the running programs alone are read again.
    let mut watch = in_use::Watch::new(&InUse::new, (Duration::from_secs(3600), Duration::ZERO));
    let me = std::env::current_exe().unwrap();
    assert!(watch.holds(me.to_str().unwrap()) && !watch.holds(&p.0.join("x.pdf").to_string_lossy()));
}

/// A program that was started needs a moment before its traces show.
fn soon(mut f: impl FnMut() -> bool) -> bool {
    for _ in 0..60 {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    f()
}

fn asked(dir: &Path) -> Vec<String> {
    fs::read_to_string(dir.join("lenh.txt")).unwrap_or_default().lines().map(str::to_owned).collect()
}

#[test]
fn the_dock_is_asked_and_changed_through_its_own_program() {
    use care::core::dock::{Glass, Outcome, Setting};
    let p = Place::new("dock");
    let dir = p.0.join("dock");
    let exe = fake_dock(&dir);

    let s = dock::state(&exe).unwrap();
    assert!(s.running && s.start_glass && s.gauge && !s.auto_hide);
    assert_eq!((s.version.as_str(), s.glass, s.tone, s.depth, s.ram_mb), ("1.5.0", Glass::On, 0, 62, 38.4));

    // Every switch of the page reaches the Dock, and the next look shows it.
    for (change, line) in [
        (Setting::StartGlass(false), "kinh-start 0"),
        (Setting::Gauge(false), "o-cpu-ram 0"),
        (Setting::Tone(6), "tong-kinh 6"),
        (Setting::Depth(40), "do-dam-kinh 40"),
        (Setting::AutoHide(true), "tu-lan 1"),
    ] {
        assert_eq!(dock::set(&exe, change), Outcome::Done, "{line}");
        assert_eq!(asked(&dir).last().map(String::as_str), Some(line));
    }
    let s = dock::state(&exe).unwrap();
    assert!(!s.start_glass && !s.gauge && s.auto_hide);
    assert_eq!((s.glass, s.tone, s.depth), (Glass::Off, 6, 40));
    assert_eq!(dock::panel(&exe), Outcome::Done);
    assert_eq!(asked(&dir).last().map(String::as_str), Some("panel"));

    // A glass the Dock paused by itself is told apart from one that was switched off.
    fs::write(dir.join("gia.txt"), "chay=1\nkinh-start=0\ntinh-trang=tam-tat-vi-loi\n").unwrap();
    let s = dock::state(&exe).unwrap();
    assert_eq!(s.glass, Glass::Fault);
    assert!(s.glass.reason().is_some() && s.headline().1);

    // No Dock running: its settings can still be read, changes are turned down.
    fs::write(dir.join("gia.txt"), "chay=0\ntong-kinh=3\n").unwrap();
    let s = dock::state(&exe).unwrap();
    assert!(!s.running);
    assert_eq!(s.tone, 3);
    assert_eq!(dock::set(&exe, Setting::Tone(1)), Outcome::NotRunning);
    assert_eq!(dock::panel(&exe), Outcome::NotRunning);
    assert_eq!(dock::state(&exe).unwrap().tone, 3);

    // A program that is not there is no error, only no answer.
    let missing = p.0.join("khong-co").join("LuaDock.exe");
    assert_eq!(dock::state(missing.to_str().unwrap()), None);
    assert_eq!(dock::set(missing.to_str().unwrap(), Setting::Gauge(true)), Outcome::Failed);
    // The file the answer came in is not left lying around.
    let left: Vec<_> = fs::read_dir(data_dir())
        .map(|d| {
            d.flatten().filter(|e| e.file_name().to_string_lossy().starts_with(&format!("dock-state-{}", std::process::id()))).collect()
        })
        .unwrap_or_default();
    assert!(left.is_empty());
}

#[test]
fn a_dock_that_hangs_does_not_hold_the_app_up() {
    let p = Place::new("dock-slow");
    let exe = fake_dock(&p.0.join("dock"));
    fs::write(p.0.join("dock").join("cham.txt"), "20000").unwrap();
    let began = std::time::Instant::now();
    assert_eq!(
        dock::run(&exe, &["--state".to_owned(), p.0.join("out.json").to_str().unwrap().to_owned()], Duration::from_millis(400)),
        None
    );
    assert!(began.elapsed() < Duration::from_secs(5));
    // The helper this call started was ended; nothing keeps running from that file.
    assert!(!dock::runs_from(&exe));
}

#[test]
fn a_running_dock_is_replaced_only_after_it_has_left() {
    use care::core::dock::{self as plan, Machine, Step};
    let p = Place::new("dock-move");
    let care_dir = p.0.join("Care");
    let old_dir = p.0.join("Cu").join("App");
    let old = fake_dock(&old_dir);
    for name in plan::CONFIG {
        fs::write(old_dir.join(name), format!("cu {name}")).unwrap();
    }
    // A Dock that takes a moment to leave, like the real one with its guard.
    fs::write(old_dir.join("song.txt"), "1500").unwrap();
    let mut lingering = Command::new(&old).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(dock::runs_from(&old));

    let m = Machine { running: Some(old.clone()), ..Default::default() };
    let mut steps = plan::install_plan(&m, care_dir.to_str().unwrap(), true);
    // What starts with Windows on the computer running this test is nobody's to change.
    steps.steps.retain(|s| !matches!(s, Step::PointStartup(_)));
    let target = plan::target(care_dir.to_str().unwrap());
    let carried = fs::read(&old).unwrap();
    let placed_while_running = std::cell::Cell::new(false);
    let place = |bytes: &[u8], to: &Path| {
        placed_while_running.set(dock::runs_from(&old));
        fs::write(to, bytes)
    };
    assert_eq!(dock::carry_out(&steps, Some(&carried), place), Ok(()));
    assert!(!placed_while_running.get());
    assert!(asked(&old_dir).contains(&"exit".to_owned()));
    assert_eq!(fs::read(&target).unwrap(), carried);
    // Its settings came along, and the new one was started.
    let new_dir = Path::new(&target).parent().unwrap();
    for name in plan::CONFIG {
        assert_eq!(fs::read_to_string(new_dir.join(name)).unwrap(), format!("cu {name}"));
    }
    assert!(soon(|| asked(new_dir).contains(&"start".to_owned())));
    let _ = lingering.wait();

    // Settings that are already there are kept on the next update.
    fs::write(new_dir.join("Lua.ini"), "moi").unwrap();
    let m = Machine { found: Some(old.clone()), ..Default::default() };
    let mut again = plan::install_plan(&m, care_dir.to_str().unwrap(), true);
    again.steps.retain(|s| !matches!(s, Step::PointStartup(_)));
    assert!(soon(|| !dock::runs_from(&target)));
    assert_eq!(dock::carry_out(&again, Some(&carried), |b, to| fs::write(to, b)), Ok(()));
    assert_eq!(fs::read_to_string(new_dir.join("Lua.ini")).unwrap(), "moi");

    // Taking it out again: the files go, the folder goes.
    let m = Machine { startup: None, ..Default::default() };
    let out = plan::remove_plan(&m, care_dir.to_str().unwrap(), true, true);
    assert_eq!(dock::carry_out(&out, None, |_, _| Ok(())), Ok(()));
    assert!(!Path::new(&target).exists());
    let rest: Vec<_> = fs::read_dir(new_dir).map(|d| d.flatten().map(|e| e.file_name()).collect()).unwrap_or_default();
    // Only the stand-in's own notes may be left; the real Dock's files are all named in the plan.
    assert!(rest.iter().all(|n| matches!(n.to_str(), Some("gia.txt" | "lenh.txt"))), "{rest:?}");
}

#[test]
fn a_dock_that_will_not_leave_keeps_its_file() {
    use care::core::dock::{Plan, Step};
    let p = Place::new("dock-stay");
    let dir = p.0.join("dock");
    let exe = fake_dock(&dir);
    fs::write(dir.join("song.txt"), "60000").unwrap();
    let mut stubborn = Command::new(&exe).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let before = fs::read(&exe).unwrap();
    let plan =
        Plan { steps: vec![Step::Exit(exe.clone()), Step::WaitGone(2), Step::Place(exe.clone()), Step::Start(exe.clone())], note: None };
    let placed = std::cell::Cell::new(false);
    let r = dock::carry_out(&plan, Some(b"moi"), |_, _| {
        placed.set(true);
        Ok(())
    });
    assert!(r.is_err());
    assert!(!placed.get());
    assert_eq!(fs::read(&exe).unwrap(), before);
    // Nothing was started a second time either.
    assert_eq!(asked(&dir).iter().filter(|l| *l == "start").count(), 1);
    stubborn.kill().unwrap();
    let _ = stubborn.wait();
}

#[test]
fn looking_for_the_dock_changes_nothing() {
    // Whatever this computer has: these only read.
    let m = dock::machine();
    if let Some(r) = &m.running {
        assert!(r.to_lowercase().ends_with("luadock.exe"));
        assert_eq!(dock::find().as_deref(), Some(r.as_str()));
    }
    assert!(dock::images().iter().any(|p| p.to_lowercase().ends_with(".exe")));
    assert_eq!(dock::task_target("DNMINH Care khong co tac vu nay"), None);
}

/// Changes what starts at sign-in, so it runs only where the computer is thrown away afterwards.
#[test]
fn the_sign_in_task_follows_the_dock() {
    if std::env::var_os("CI").is_none() {
        eprintln!("bỏ qua: chỉ chạy trên máy CI");
        return;
    }
    let _com = Com::new();
    let p = Place::new("dock-task");
    let (a, b) = (fake_dock(&p.0.join("a")), fake_dock(&p.0.join("b")));
    let name = format!("DNMINH Care thu {}", std::process::id());
    dock::point_task(&name, &a).unwrap();
    assert_eq!(dock::task_target(&name).as_deref(), Some(a.as_str()));
    dock::point_task(&name, &b).unwrap();
    assert_eq!(dock::task_target(&name).as_deref(), Some(b.as_str()));
    dock::remove_task(&name).unwrap();
    assert_eq!(dock::task_target(&name), None);
}

// ---- what is used as an app stays where it is -----------------------------------------------

/// Writes a shortcut the way Windows itself does, so reading it is checked against another hand.
fn shortcut(at: &Path, target: &Path, dir: Option<&Path>, args: &str) {
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    let script = "$l = (New-Object -ComObject WScript.Shell).CreateShortcut($env:CARE_AT); $l.TargetPath = $env:CARE_TARGET; \
                  if ($env:CARE_DIR) { $l.WorkingDirectory = $env:CARE_DIR }; $l.Arguments = $env:CARE_ARGS; $l.Save()";
    let ok = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("CARE_AT", at)
        .env("CARE_TARGET", target)
        .env("CARE_DIR", dir.map(|d| d.as_os_str().to_owned()).unwrap_or_default())
        .env("CARE_ARGS", args)
        .status()
        .unwrap();
    assert!(ok.success() && at.exists(), "the shortcut could not be written");
}

#[test]
fn gathering_what_is_in_use_only_reads_and_is_quick() {
    let g = in_use::gather();
    eprintln!("gom đường dẫn đang dùng: {} ms, {} đường dẫn", g.ms, g.set.len());
    for (name, ms, n) in &g.sources {
        eprintln!("  {name}: {ms} ms, {n:?}");
    }
    // This very program is running, so it is in the set, and so are the folders above it.
    let me = std::env::current_exe().unwrap();
    assert!(g.set.holds(me.to_str().unwrap()));
    assert!(g.set.holds(me.parent().unwrap().to_str().unwrap()));
    assert!(!g.set.holds(me.with_extension("khong-co").to_str().unwrap()));
    assert_eq!(g.sources.len(), 6);
    // Processes and the registry can always be read; the others may be closed to a plain user.
    for must in ["tien_trinh", "khoa_run"] {
        assert!(g.sources.iter().any(|s| s.0 == must && s.2.is_some()), "{must}");
    }
    assert!(g.ms < 20_000, "{} ms", g.ms);
}

#[test]
fn a_shortcut_s_target_folder_and_arguments_are_read() {
    let _c = Com::new();
    let p = Place::new("lnk");
    let tool = p.put(r"Tai ve\Cong cu A\tool.exe", b"MZ", 30);
    let data = p.put(r"Tai ve\Kho B\du lieu.db", b"db", 30);
    let work = p.0.join(r"Tai ve\Thu muc lam viec");
    fs::create_dir_all(&work).unwrap();
    let links = p.0.join("Loi tat");
    shortcut(&links.join(r"Nhom\Cong cu A.lnk"), &tool, Some(&work), &format!("--mo \"{}\" /nhanh", data.display()));
    let (target, dir, args) = in_use::link(links.join(r"Nhom\Cong cu A.lnk").to_str().unwrap()).unwrap();
    assert!(target.eq_ignore_ascii_case(tool.to_str().unwrap()), "{target}");
    assert!(dir.eq_ignore_ascii_case(work.to_str().unwrap()), "{dir}");
    assert!(args.contains("du lieu.db"), "{args}");
    assert_eq!(in_use::link(p.0.join("khong-co.lnk").to_str().unwrap()), None);

    // Shortcuts are found below the folder too, and each part of them counts.
    let g = in_use::gather_from(&[links.to_str().unwrap().to_owned()]);
    let at = |rel: &str| p.0.join(rel).to_str().unwrap().to_owned();
    for rel in [
        r"Tai ve\Cong cu A\tool.exe",
        r"Tai ve\Cong cu A",
        r"Tai ve\Thu muc lam viec",
        r"Tai ve\Kho B",
        r"Tai ve\Kho B\du lieu.db",
        "Tai ve",
    ] {
        assert!(g.set.holds(&at(rel)), "{rel}");
    }
    for rel in [r"Tai ve\Cong cu", r"Tai ve\Cong cu A\khac.txt", r"Tai ve\Kho", r"Tai ve\Kho BB"] {
        assert!(!g.set.holds(&at(rel)), "{rel}");
    }
    // A folder of shortcuts that is not there leaves that one source out and nothing else.
    let g = in_use::gather_from(&[at("khong co thu muc nay")]);
    assert_eq!(g.skipped(), ["loi_tat"]);
    assert!(g.set.holds(std::env::current_exe().unwrap().to_str().unwrap()));
}

#[test]
fn what_is_used_as_an_app_is_left_where_it_is() {
    let _c = Com::new();
    let p = Place::new("app-in-use");
    // A portable app that is running right now, from a folder that has lain there for weeks.
    let running_dir = p.0.join("Cong cu dang chay");
    let running = fake_dock(&running_dir);
    fs::write(running_dir.join("song.txt"), "120000").unwrap();
    let mut tool = Command::new(&running).spawn().unwrap();
    // One that only a shortcut leads to, beside a neighbour with nearly the same name.
    let pinned = p.put(r"App10\chay.exe", b"MZ pinned", 30);
    p.put(r"App1\chay.exe", b"MZ other", 30);
    p.put(r"App1\ghi chu.txt", b"note", 30);
    // A copy that a shortcut opens, and the same file under its plain name.
    p.put("bang-ve.pdf", b"same drawing", 30);
    let copy = p.put("bang-ve (1).pdf", b"same drawing", 30);
    p.put("IMG_2031.jpg", b"picture", 30);
    // The folder of the running program is aged as a whole; its program file is held by Windows.
    for d in ["Cong cu dang chay", "App10", "App1"] {
        age_dir(&p.0.join(d), 30);
    }
    let links = Place::new("app-in-use-links");
    shortcut(&links.0.join("App muoi.lnk"), &pinned, None, "");
    shortcut(&links.0.join("Ban ve.lnk"), &copy, None, "");
    assert!(soon(|| dock::runs_from(&running)));

    let used = in_use::gather_from(&[links.s()]);
    let before = p.tree();
    let j =
        organizer::analyse_using(&p.s(), &Rules::default(), Arc::new(sample_book()), 24, &[], true, &organizer::Progress::default(), used)
            .unwrap();
    for name in ["Cong cu dang chay", "App10", "bang-ve (1).pdf"] {
        let d = goes(&j, name);
        assert_eq!(d.action, Action::Stay(care::core::organize::Stay::App), "{name}");
        assert!(!d.on, "{name}");
    }
    assert_eq!(goes(&j, "App1").action, Action::Move);
    assert_eq!(goes(&j, "bang-ve.pdf").action, Action::Move);
    assert_eq!(goes(&j, "IMG_2031.jpg").action, Action::Move);

    // The table for the user names the reason, and how long the gathering took.
    let r = organizer::report(&j, false);
    assert_eq!(r["de_yen_vi"]["đang được dùng làm app"], 3);
    assert_eq!(r["dang_dung"]["so_muc_de_yen"], 3);
    assert!(r["dang_dung"]["so_duong_dan"].as_u64().unwrap() >= 3);
    assert!(r["thoi_gian_ms"]["gom_dang_dung"].is_u64());
    assert!(r["dang_dung"]["nguon"]["loi_tat"]["so"].as_u64().unwrap() >= 2);
    let row = r["muc"].as_array().unwrap().iter().find(|m| m["nguon"].as_str().unwrap().ends_with("App10")).unwrap();
    assert_eq!((row["viec"].as_str(), row["vi_sao"].as_str()), (Some("để yên"), Some("đang được dùng làm app")));
    assert_eq!(p.tree(), before, "making the plan moved nothing");

    // Carrying the plan out: the three stay exactly where they were, the rest is tidied.
    let o = run_all(&p, &j);
    assert!(o.moved >= 3, "{o:?}");
    assert!(dock::runs_from(&running));
    assert!(Path::new(&running).exists() && pinned.exists() && copy.exists());
    assert!(!p.0.join("App1").exists() && !p.0.join("IMG_2031.jpg").exists() && !p.0.join("bang-ve.pdf").exists());
    // The shortcuts still lead somewhere.
    for l in ["App muoi.lnk", "Ban ve.lnk"] {
        let (target, _, _) = in_use::link(links.0.join(l).to_str().unwrap()).unwrap();
        assert!(Path::new(&target).exists(), "{target}");
    }
    tool.kill().unwrap();
    let _ = tool.wait();

    // Once nothing leads there any more, the same items are tidied like any other.
    let j = organizer::analyse_using(
        &p.s(),
        &Rules::default(),
        Arc::new(sample_book()),
        24,
        &[],
        true,
        &organizer::Progress::default(),
        in_use::Gathered::default(),
    )
    .unwrap();
    assert_eq!(goes(&j, "App10").action, Action::Move);
    // The folder the program ran from holds files written a moment ago, so it may still rest as
    // "new"; what matters is that it is no longer held back as an app.
    assert_ne!(goes(&j, "Cong cu dang chay").action, Action::Stay(care::core::organize::Stay::App));
}
