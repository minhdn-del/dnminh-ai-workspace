//! Made-up data for looking at the interface during development. Not part of releases.

use super::mail::{Live, Power};
use super::App;
use crate::core::advisor::{tips, Facts};
use crate::core::apps::{Group, Hog, State, Verdict};
use crate::core::areas::{Book, Inner};
use crate::core::boot::{Boot, Cost};
use crate::core::fmt::{DAY, GB, HOUR, MB};
use crate::core::growth::{Growth, Size, Snapshot};
use crate::core::journal::{Record, Step};
use crate::core::knowledge::Role;
use crate::core::organize::{self, Entry, Options, Rules, Twins};
use crate::sys::battery::{Battery, Mode, Ssd};
use crate::sys::disk::Drive;
use crate::sys::installed::App as Program;
use crate::sys::junk::Tally;
use crate::sys::memory::Memory;
use crate::sys::organizer::Job;
use crate::sys::sensors::{Gpu, Reading};
use crate::sys::startup::{self, Source};
use crate::sys::twins::Spare;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;

fn group(name: &str, mb: u64, cpu: f32, state: State, role: Option<Role>, verdict: Verdict, unused: Option<i64>) -> Group {
    let path = format!(r"C:\Program Files\{name}\{name}.exe");
    Group {
        key: if name == "Windows" { "windows".into() } else { path.to_lowercase() },
        name: name.into(),
        company: String::new(),
        path,
        package: String::new(),
        pids: vec![],
        memory: mb * MB,
        cpu,
        stray_cpu: cpu,
        io: 0,
        state,
        role,
        verdict,
        unused,
        kept: false,
    }
}

fn groups() -> Vec<Group> {
    use State::*;
    use Verdict::*;
    let mut v = vec![
        group("Google Chrome", 2140, 6.2, Active, Some(Role::Browser), Keep, Some(0)),
        group("Windows", 1630, 2.1, Working, Some(Role::System), Protected, None),
        group("Zalo", 612, 0.4, Idle, Some(Role::Chat), Optional, Some(3 * HOUR)),
        group("Visual Studio Code", 984, 1.6, Open, Some(Role::Tool), Keep, Some(400)),
        group("Microsoft Edge", 418, 0.1, Idle, Some(Role::Browser), Unneeded, Some(6 * DAY)),
        group("Steam", 336, 0.2, Idle, Some(Role::Launcher), Unneeded, Some(21 * DAY)),
        group("Spotify", 288, 1.1, Playing, Some(Role::Media), Keep, Some(1200)),
        group("Adobe Creative Cloud", 242, 9.0, Working, Some(Role::Helper), Optional, Some(33 * DAY)),
        group("Microsoft Teams", 397, 0.2, Idle, Some(Role::Chat), Optional, Some(2 * DAY)),
        group("OneDrive", 164, 0.0, Idle, Some(Role::Cloud), Optional, None),
        group("Windows Security", 211, 0.5, Working, Some(Role::Security), Protected, None),
        group("UniKey", 9, 0.0, Idle, Some(Role::Input), Protected, None),
        group("Realtek Audio", 24, 0.0, Idle, Some(Role::Driver), Protected, None),
        group("Google Update", 31, 0.0, Idle, Some(Role::Updater), Unneeded, None),
        group("Docker Desktop", 522, 0.6, Minimized, Some(Role::Tool), Keep, Some(5 * HOUR)),
        group("UltraViewer", 46, 0.0, Idle, Some(Role::Remote), Unneeded, Some(12 * DAY)),
        group("Notion", 305, 0.1, Minimized, Some(Role::Tool), Keep, Some(2 * HOUR)),
    ];
    v.sort_by_key(|a| std::cmp::Reverse(a.memory));
    v
}

fn entries(now: i64) -> Vec<Entry> {
    let f = |name: &str, mb: f64, days: i64, host: &str| Entry {
        name: name.into(),
        size: (mb * MB as f64) as u64,
        created: now - days * DAY,
        modified: now - days * DAY,
        accessed: now - days * DAY,
        host: host.into(),
        ..Default::default()
    };
    let mut v = vec![
        f("Hóa đơn điện T10.pdf", 0.3, 40, "evn.com.vn"),
        f("hoadon_viettel_11.pdf", 0.2, 20, "viettel.vn"),
        f("Invoice-20931.pdf", 0.1, 33, "openai.com"),
        f("Hoa don FPT thang 12.pdf", 0.2, 5, "fpt.vn"),
        f("CV Nguyen Van A.docx", 0.4, 70, "mail.google.com"),
        f("Hop dong thue nha 2026.docx", 1.2, 64, "zalo.me"),
        f("Báo cáo doanh thu Q3.xlsx", 2.4, 50, "drive.google.com"),
        f("Báo cáo doanh thu Q4.xlsx", 2.6, 9, "drive.google.com"),
        f("Giáo trình tiếng Anh B2.pdf", 48.0, 120, "drive.google.com"),
        f("Slide bao ve do an.pptx", 18.0, 30, "drive.google.com"),
        f("ZaloSetup-24.9.1.exe", 118.0, 140, "zalo.me"),
        f("ChromeSetup.exe", 1.4, 210, "google.com"),
        f("python-3.13.1-amd64.exe", 27.0, 160, "python.org"),
        f("CapCut_installer.exe", 3.1, 44, "capcut.com"),
        f("ubuntu-24.04.iso", 5900.0, 230, "ubuntu.com"),
        f("Phim gia dinh 2023.mkv", 2300.0, 260, ""),
        f("video_demo.mp4", 340.0, 21, "facebook.com"),
        f("wedding-raw.zip", 1800.0, 90, "drive.google.com"),
        f("template-landing.zip", 86.0, 60, "github.com"),
        f("font-svn.rar", 22.0, 75, "mediafire.com"),
        f("logo-final.ai", 14.0, 52, "drive.google.com"),
        f("banner-tet.psd", 220.0, 48, "drive.google.com"),
        f("nhac nen.mp3", 7.0, 38, "youtube.com"),
        f("export.csv", 3.0, 18, ""),
        f("data.json", 0.6, 15, ""),
        f("Unconfirmed 48213.crdownload", 412.0, 12, ""),
        f("movie.torrent", 0.1, 45, ""),
        f("bai tap (1).docx", 0.5, 28, ""),
        f("bai tap.docx", 0.5, 28, ""),
    ];
    for i in 0..46 {
        v.push(f(
            &format!("IMG_20260{}{:02}_{:06}.jpg", 1 + i % 9, 1 + i % 28, 90000 + i * 713),
            3.4 + (i % 5) as f64,
            20 + i as i64 * 3,
            "photos.google.com",
        ));
    }
    for i in 0..23 {
        v.push(f(&format!("Screenshot 2026-0{}-{:02} 1{}0312.png", 1 + i % 9, 1 + i, i % 10), 0.8, 14 + i as i64 * 4, ""));
    }
    for n in ["Dự án web", "Ảnh cưới"] {
        v.push(Entry { is_dir: true, ..f(n, 0.0, 90, "") });
    }
    v.push(Entry { is_dir: true, app: true, ..f("Cong cu tai video", 86.0, 60, "") });
    v.push(Entry { app: true, ..f("ghi-chu-nhanh.exe", 4.2, 90, "github.com") });
    v.push(Entry { product: "Zalo".into(), installer: true, ..f("ZaloSetup-24.8.2.exe", 114.0, 200, "zalo.me") });
    v
}

pub fn fill(a: &mut App) {
    let now = crate::sys::now();
    a.demo = true;
    a.home = r"C:\Users\Minh".into();
    let total = 16 * GB - 300 * MB;
    let battery = Battery {
        percent: 78,
        watts: Some(9.4),
        left: Some(3 * HOUR + 40 * 60),
        full: 52_100,
        design: 60_000,
        cycles: 312,
        ..Default::default()
    };
    let g = groups();
    a.live = Live {
        memory: Memory { total, available: total * 38 / 100, cached: total * 24 / 100, load: 62 },
        cpu: 13.0,
        battery: Some(battery),
        drives: vec![Drive { letter: 'C', total: 237 * GB, free: 41 * GB }, Drive { letter: 'D', total: 466 * GB, free: 288 * GB }],
        groups: None,
        leak: Some(("Google Chrome".into(), r"c:\program files\google chrome\google chrome.exe".into(), 900 * MB)),
        short: None,
        hog: g.iter().find(|x| x.name == "Adobe Creative Cloud").map(|x| Hog {
            name: x.name.clone(),
            key: x.key.clone(),
            cpu: 9.0,
            minutes: 23,
        }),
        freed_today: 2300 * MB,
        eco: Arc::new(vec![
            g.iter().find(|x| x.name == "Zalo").unwrap().key.clone(),
            g.iter().find(|x| x.name == "OneDrive").unwrap().key.clone(),
        ]),
    };
    a.groups = Arc::new(g);
    a.set.keep = vec![r"c:\program files\onedrive\onedrive.exe".into()];
    a.ram = (0..121).map(|i| 58.0 + 9.0 * ((i as f32) / 17.0).sin() + if i > 90 { -6.0 } else { 3.0 } + (i % 7) as f32 * 0.4).collect();
    a.cpu = (0..121).map(|i| (12.0 + 14.0 * ((i as f32) / 6.0).sin().abs() + (i * 7 % 11) as f32).min(100.0)).collect();
    a.chip = ("Intel Core i7-12700H".into(), 2300);
    a.vitals = Some(Reading {
        cpu_celsius: Some(61.0),
        cpu_mhz: Some(3420),
        gpus: vec![
            Gpu {
                name: "GeForce RTX 3060".into(),
                load: 24.0,
                celsius: Some(54.0),
                used: 1400 * MB,
                total: 6 * GB,
                shared: 0,
                fan: 0,
                asleep: false,
            },
            Gpu {
                name: "Intel Iris Xe Graphics".into(),
                load: 7.0,
                celsius: None,
                used: 0,
                total: 0,
                shared: 900 * MB,
                fan: 0,
                asleep: false,
            },
        ],
        disk: Some((18 * MB, 4 * MB, 6.0)),
        net: Some((2400 * 1024, 180 * 1024)),
    });
    let wave = |base: f32, swing: f32, pace: f32| {
        (0..61).map(|i| (base + swing * (i as f32 / pace).sin().abs() + (i * 5 % 7) as f32).clamp(0.0, 100.0)).collect::<VecDeque<f32>>()
    };
    a.gpu = vec![wave(14.0, 22.0, 5.0), wave(3.0, 6.0, 9.0)];
    a.disk = wave(1.0, 9.0, 4.0);
    a.net = wave(20.0, 60.0, 7.0).into_iter().map(|v| v * 30_000.0).collect();
    a.power = Some(Power {
        battery: Some(battery),
        mode: Some(Mode::Balanced),
        ssd: Some(Ssd { life: 96, celsius: 38, written: 11 * 1024 * GB, hours: 4100, failing: false }),
        uptime: 12 * DAY,
    });

    for (id, mb) in [
        ("temp", 1240),
        ("browser", 1870),
        ("apps", 640),
        ("shader", 210),
        ("reports", 38),
        ("dev", 3400),
        ("recycle", 820),
        ("windows", 460),
        ("update", 2100),
    ] {
        a.junk.insert(id, Tally { bytes: mb * MB, files: 400 });
    }

    // Growth: a small believable history.
    let hour = (now / 3600) as u32;
    let mut growth = Growth::default();
    for step in (0..=30u32).rev() {
        let mut items = HashMap::new();
        let mut add = |p: &str, dir: bool, gb: f64| {
            items.insert(p.to_owned(), Size { bytes: (gb * GB as f64) as u64, fresh: [0; 3], is_dir: dir, written: hour - 200 });
        };
        let t = (30 - step) as f64;
        let me = r"C:\Users\Minh";
        for (p, dir, gb) in [
            (r"AppData\Roaming\ZaloPC", true, 3.0 + t * 0.21),
            (r"Downloads", true, 11.0 + t * 0.32),
            (r"Downloads\Phim", true, 5.1),
            (r"Downloads\ubuntu-24.04.iso", false, 5.8),
            (r"Downloads\Khoa hoc Excel.zip", false, 2.3),
            (r"Downloads\Office 2021.img", false, 1.9),
            (r"Videos", true, 18.4),
            (r"Pictures", true, 12.7),
            (r"Documents", true, 7.9),
            (r"Desktop", true, 2.2),
            (r"AppData\Local\Google\Chrome\User Data", true, 2.4 + (t * 0.11).min(2.0)),
            (r"AppData\Local\Microsoft\Edge\User Data", true, 1.3),
            (r"AppData\Local\Temp", true, 1.2),
            (r"AppData\Local\CapCut", true, 1.0 + if t > 18.0 { (t - 18.0) * 0.4 } else { 0.0 }),
            (r"AppData\Roaming\Code", true, 1.3 + t * 0.02),
            (r"Videos\quay man hinh.mkv", false, 4.2),
        ] {
            add(&format!(r"{me}\{p}"), dir, gb);
        }
        for (p, gb) in
            [("Riot Games", 16.0), ("Adobe", 14.8), ("Autodesk", 7.0), ("Microsoft Office", 5.0), ("BlueStacks_nxt", 4.2), ("Google", 0.7)]
        {
            add(&format!(r"C:\Program Files\{p}"), true, gb);
        }
        add(me, true, 90.0);
        add(r"C:\Users", true, 90.0);
        add(r"C:\Program Files", true, 49.0);
        add(r"C:\hiberfil.sys", false, 6.3);
        add(r"C:\pagefile.sys", false, 3.2 + t * 0.05);
        add(r"C:\", true, 158.0);
        add(r"D:\May ao", true, 24.7);
        add(r"D:\May ao\ubuntu.vmdk", false, 21.0 + t * 0.12);
        add(r"D:\Phim", true, 96.0);
        add(r"D:\Phim\Dune 2.mkv", false, 9.6);
        add(r"D:\Anh cuoi", true, 31.0);
        add(r"D:\Game", true, 22.0);
        add(r"D:\Game\pak01.vpk", false, 6.1);
        add(r"D:\", true, 177.0);
        let mut drives = BTreeMap::new();
        drives.insert('C', ((41.0 + step as f64 * 0.95) as u64 * GB, 237 * GB));
        drives.insert('D', (288 * GB, 466 * GB));
        growth.ingest(Snapshot { hour: hour - step * 24, items, drives });
    }
    a.growth = Some(Box::new(growth));
    a.spares = [("Office 2021.img", 1.9, r"D:\Bo cai"), ("Khoa hoc Excel.zip", 2.3, r"C:\Users\Minh\Documents\Hoc tap")]
        .map(|(n, gb, kept)| Spare {
            path: format!(r"C:\Users\Minh\Downloads\{n}"),
            bytes: (gb * GB as f64) as u64,
            kept: format!(r"{kept}\{n}"),
        })
        .to_vec();
    a.refresh_growth();

    // Sorting runs the real rules on made-up files.
    let list = entries(now);
    let at = |n: &str| list.iter().position(|e| e.name == n).unwrap();
    let facts = organize::Facts {
        twins: vec![Twins { members: vec![at("bai tap.docx"), at("bai tap (1).docx")], outside: None }],
        extracted: HashMap::from([(at("wedding-raw.zip"), at("Ảnh cưới"))]),
        installed: vec!["Zalo".into(), "Google Chrome".into(), "Python 3.13".into(), "CapCut".into()],
        inside: HashMap::from([(at("Ảnh cưới"), (1..=6).map(|i| Inner { name: format!("DSC_{i:04}.jpg"), is_dir: false }).collect())]),
        ..Default::default()
    };
    let book = Arc::new(Book::builtin());
    let plan = organize::plan(&list, &facts, &Rules::default(), &book, &Options { now, fresh_hours: 24, tz: 7 * 3600 });
    let root = r"C:\Users\Minh\Downloads".to_owned();
    a.sort.roots = vec![root.clone(), r"C:\Users\Minh\Desktop".into()];
    a.mess = HashMap::from([(root.clone(), list.len()), (a.sort.roots[1].clone(), 14)]);
    a.sort.job = Some(Box::new(Job {
        root: root.clone(),
        entries: list,
        plan,
        book,
        inboxes: Vec::new(),
        took: (0, 0),
        in_use: Default::default(),
    }));
    let steps = |m: usize, t: usize| -> Vec<Step> {
        (0..m).map(|i| Step::Move(format!("a{i}"), "b".into())).chain((0..t).map(|i| Step::Trash(format!("c{i}"), 21 * MB))).collect()
    };
    a.history = vec![
        Record { id: (now - 3 * DAY) * 1000, root: root.clone(), steps: steps(58, 0), undone: false, auto: true },
        Record { id: (now - 9 * DAY) * 1000, root: root.clone(), steps: steps(211, 34), undone: false, auto: false },
        Record { id: (now - 10 * DAY) * 1000, root, steps: steps(12, 2), undone: true, auto: false },
    ];

    let p = |name: &str, publisher: &str, mb: u64, days: Option<i64>| Program {
        name: name.into(),
        publisher: publisher.into(),
        version: "1.0".into(),
        bytes: mb * MB,
        last_used: days.map(|d| now - d * DAY),
        ..Default::default()
    };
    a.programs = Some(vec![
        p("League of Legends", "Riot Games", 16_400, Some(210)),
        p("Adobe Premiere Pro 2024", "Adobe", 8_900, Some(130)),
        p("BlueStacks 5", "now.gg", 4_300, Some(95)),
        p("AutoCAD 2023", "Autodesk", 7_200, Some(320)),
        p("Google Chrome", "Google LLC", 640, Some(0)),
        p("Zalo", "VNG Corp.", 910, Some(0)),
        p("Visual Studio Code", "Microsoft Corporation", 480, Some(0)),
        p("Spotify", "Spotify AB", 390, Some(1)),
        p("7-Zip 24.08", "Igor Pavlov", 6, Some(12)),
        p("UniKey", "Pham Kim Long", 2, Some(0)),
        p("Microsoft 365", "Microsoft Corporation", 5_100, Some(2)),
        p("OBS Studio", "OBS Project", 420, Some(61)),
    ]);

    let e = |name: &str, on: bool, role: Option<Role>, source: Source| startup::Entry {
        id: name.into(),
        name: name.into(),
        path: format!(r"C:\Program Files\{name}\{name}.exe"),
        on,
        source,
        role,
    };
    a.startup = Some(vec![
        e("Steam", true, Some(Role::Launcher), Source::User),
        e("Microsoft Edge", true, Some(Role::Browser), Source::User),
        e("Adobe Creative Cloud", true, Some(Role::Helper), Source::Machine(false)),
        e("Zalo", true, Some(Role::Chat), Source::User),
        e("UniKey", true, Some(Role::Input), Source::User),
        e("Windows Security", true, Some(Role::Security), Source::Machine(false)),
        e("OneDrive", true, Some(Role::Cloud), Source::User),
        e("Realtek Audio", true, Some(Role::Driver), Source::Machine(false)),
        e("Spotify", false, Some(Role::Media), Source::User),
        e("Microsoft Teams", false, Some(Role::Chat), Source::Store(String::new())),
    ]);

    let spent = [("Steam", 4_100, 380), ("Microsoft Edge", 1_200, 60), ("Adobe Creative Cloud", 7_900, 210), ("Zalo", 6_400, 300)];
    let more = [("UniKey", 100, 1), ("OneDrive", 2_200, 90), ("Realtek Audio", 300, 4)];
    let cost = |x: &(&str, u32, u64)| Cost { path: format!(r"c:\program files\{0}\{0}.exe", x.0.to_lowercase()), cpu: x.1, io: x.2 * MB };
    a.boot = Boot::new(1, spent.iter().chain(&more).map(cost).collect());

    let answer = r#"{"phien_ban":"1.6.0","dang_chay":1,"kinh_start":1,"kinh_tinh_trang":"dang-bat","o_cpu_ram":1,"tong_kinh":0,"do_dam_kinh":62,"tu_lan":0,"ram_mb":36.4}"#;
    a.dock = super::pages::Dock {
        exe: Some(r"D:\LuaDock\App\LuaDock.exe".into()),
        state: crate::core::dock::State::parse(answer),
        known: true,
        ..Default::default()
    };
    a.tips = tips(
        &Facts {
            memory_load: 62,
            unneeded: (5, 1073 * MB),
            junk: a.junk_total(),
            messy: 101,
            removable: 800 * MB,
            spares: (0, 0),
            grower: Some(("Downloads".into(), 2300 * MB)),
            tight: Some(('C', 41 * GB, 237 * GB, Some(43))),
            forgotten: (4, 36 * GB),
            uptime: 12 * DAY,
            startup: 3,
            leak: None,
            hog: Some(("Adobe Creative Cloud".into(), 23)),
            slow_start: (2, 12_000),
            worn: None,
            short: None,
        },
        4,
    );
}
