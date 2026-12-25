//! Exercises the Windows layer against a real system. Everything happens in folders made here.
#![cfg(windows)]

use care::core::apps::Verdict;
use care::core::journal::Step;
use care::core::organize::{Action, Rules, Why};
use care::core::settings::Settings;
use care::sys::*;
use std::collections::BTreeMap;
use std::fs::{self, File, FileTimes};
use std::os::windows::fs::FileTimesExt;
use std::os::windows::io::IntoRawHandle;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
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

#[test]
fn smart_downloads_round_trip() {
    let _com = Com::new();
    let p = Place::new("pack");
    let contents = stored_zip(&[("repo/skills/alpha/SKILL.md", b"hello"), ("repo/package.json", b"{}")]);
    p.put(r"Chomre Download\caveman-main.zip", &contents, 9);
    p.put(r"File nén\caveman-main.zip", &contents, 8);
    p.put(r"Chomre Download\unfinished.zip.crdownload", b"part", 8);
    p.put(r"AI\Skills\caveman-main.zip", b"existing", 15);
    p.put(r"unrelated\ignore.zip", &contents, 12);
    p.put("agent-swarm.zip", &stored_zip(&[("bundle/SKILL.md", b"example")]), 8);
    p.put("PROMPT_CAI_DAT_CLAUDE.txt", b"prompt", 3);
    p.put("repo-main.zip", &stored_zip(&[("repo/Cargo.toml", b"cargo")]), 8);
    p.put("photo.zip", &stored_zip(&[("holiday/x.jpg", b"pic")]), 8);
    let before = p.tree();
    let rules = Rules::default();
    let watch = organizer::Progress::default();
    let mut j = organizer::analyse(&p.s(), &rules, 24, &watch).unwrap();
    organizer::include_inboxes(&mut j, &rules, 24, &watch);
    let todo = j.plan.decisions.into_iter().filter(|d| d.on).collect::<Vec<_>>();
    assert_eq!(todo.len(), 6, "{todo:?}");
    assert!(todo.iter().all(|d| d.action == Action::Move));
    assert_eq!(todo.iter().filter(|d| d.dest == r"AI\Skills").count(), 3);
    let result = organizer::run(&p.s(), &j.entries, &todo, false);
    assert_eq!(result.moved, 6, "{result:?}");
    assert_eq!(fs::read(p.0.join(r"AI\Skills\caveman-main.zip")).unwrap(), b"existing");
    for d in [r"AI\Skills\agent-swarm.zip", r"AI\Prompts\PROMPT_CAI_DAT_CLAUDE.txt", r"Mã nguồn\repo-main.zip", r"Hình ảnh\photo.zip"]
    {
        assert!(p.0.join(d).is_file(), "{d}");
    }
    assert_eq!(organizer::undo(result.id).1, 0);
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
    p.put("web.zip", &stored_zip(&[("web/index.html", b"<html>"), ("web/a.js", b"let a")]), 20);
    p.put(r"web\index.html", b"<html>", 20);
    p.put(r"web\a.js", b"let a", 20);
    fs::write(format!(r"{}\IMG_2041.jpg:Zone.Identifier", p.s()), "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://zalo.me/x\r\n").unwrap();
    age(&photo, 20); // writing the mark counts as a change
    fs::create_dir(p.0.join("New folder")).unwrap();
    // Held open by us, so it must be left alone.
    let busy = p.put("đang mở.xlsx", b"busy", 20);
    use std::os::windows::fs::OpenOptionsExt;
    let hold = File::options().read(true).share_mode(1).open(&busy).unwrap();

    let before = p.tree();
    let g = organizer::Progress::default();
    let job = organizer::analyse(&p.s(), &Rules::default(), 24, &g).unwrap();
    let get = |n: &str| job.plan.decisions.iter().find(|d| job.entries[d.entry].name == n).unwrap_or_else(|| panic!("{n}"));
    assert_eq!(get("Hóa đơn tháng 1.pdf").dest, r"Tài liệu\Hóa đơn");
    assert_eq!(get("IMG_2041.jpg").dest, "Hình ảnh");
    assert_eq!(job.entries[get("IMG_2041.jpg").entry].host, "zalo.me");
    assert_eq!(get("báo cáo quý (1).docx").action, Action::Trash(Why::Duplicate("báo cáo quý.docx".into())));
    assert_eq!(get("web.zip").action, Action::Trash(Why::Extracted("web".into())));
    assert_eq!(get("phim.mkv.crdownload").action, Action::Trash(Why::Partial));
    assert!(matches!(get("vừa tải.pdf").action, Action::Stay(_)));
    assert!(matches!(get("đang mở.xlsx").action, Action::Stay(_)));

    let o = organizer::run(&p.s(), &job.entries, &job.plan.decisions, false);
    assert_eq!((o.trashed, o.skipped), (3, 0), "{o:?}");
    assert_eq!(o.moved, 6, "{o:?}");
    assert!(p.0.join(r"Tài liệu\Hóa đơn\invoice-0231.pdf").exists());
    assert!(!p.0.join("web.zip").exists() && p.0.join(r"web\a.js").exists());
    assert!(p.0.join("vừa tải.pdf").exists() && busy.exists());
    let r = organizer::history().into_iter().find(|r| r.id == o.id).expect("record");
    assert_eq!((r.moved(), r.trashed().0), (6, 3));
    assert!(r.steps.iter().any(|s| matches!(s, Step::Dir(_))));

    assert_eq!(organizer::undo(o.id), (9, 0));
    assert_eq!(p.tree(), before);
    assert!(!organizer::history().iter().any(|r| r.id == o.id));

    // Worked on while the plan was on screen: a copy no longer, whatever its size.
    let copy = p.put("báo cáo quý (1).docx", b"other text", 0);
    let o = organizer::run(&p.s(), &job.entries, &job.plan.decisions, false);
    assert_eq!((o.trashed, o.skipped), (2, 1), "{o:?}");
    assert_eq!(fs::read(&copy).unwrap(), b"other text");
    organizer::undo(o.id);
    drop(hold);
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
        assert!((5.0..125.0).contains(&c), "{c}");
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
