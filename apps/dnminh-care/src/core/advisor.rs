//! Picks the few things worth doing right now.

use super::fmt::{self, GB, MB};

/// Everything the home page knows, gathered from the other modules.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub memory_load: u8,
    /// Background apps judged unnecessary: count and memory.
    pub unneeded: (usize, u64),
    /// App whose memory keeps climbing: name, key, bytes gained.
    pub leak: Option<(String, String, u64)>,
    /// Background app that keeps the processor busy: name and for how many minutes.
    pub hog: Option<(String, u32)>,
    /// Percent of the last week's use spent short of memory.
    pub short: Option<u8>,
    pub junk: u64,
    /// Files waiting in Downloads and the bytes that can go.
    pub messy: usize,
    pub removable: u64,
    /// Second copies of large files: count and bytes.
    pub spares: (usize, u64),
    /// Name of the fastest grower and how much it gained this week.
    pub grower: Option<(String, u64)>,
    /// Drive letter, free bytes, total bytes, days until full.
    pub tight: Option<(char, u64, u64, Option<u32>)>,
    /// Installed programs not opened for months: count and bytes.
    pub forgotten: (usize, u64),
    /// The drive Windows runs from is wearing out: percent of life left.
    pub worn: Option<u8>,
    /// Seconds since Windows really restarted.
    pub uptime: i64,
    pub startup: usize,
    /// Startup entries that took much the last time Windows started, and their processor milliseconds.
    pub slow_start: (usize, u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Topic {
    Background,
    Leak,
    Hog,
    /// More memory is needed than the machine has.
    Short,
    Junk,
    Spares,
    Sort,
    Growth,
    Drive,
    Forgotten,
    Restart,
    Startup,
    /// The drive may fail.
    Backup,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tip {
    pub topic: Topic,
    pub title: String,
    /// Right-aligned figure, may be empty.
    pub value: String,
    pub urgent: bool,
    score: f32,
}

pub fn tips(f: &Facts, limit: usize) -> Vec<Tip> {
    let mut v = Vec::new();
    let mut add = |topic, title: String, value: String, urgent, score| v.push(Tip { topic, title, value, urgent, score });
    let gb = |n: u64| n as f32 / GB as f32;

    if let Some((d, free, total, days)) = f.tight {
        let share = free as f32 / total.max(1) as f32;
        if share < 0.1 || free < 8 * GB {
            add(Topic::Drive, format!("Ổ {d} sắp đầy"), format!("còn {}", fmt::bytes(free)), true, 90.0 + (0.1 - share) * 100.0);
        } else if let Some(n) = days.filter(|n| *n <= 60) {
            add(
                Topic::Drive,
                format!("Ổ {d} đầy sau khoảng {n} ngày"),
                format!("còn {}", fmt::bytes(free)),
                n <= 14,
                60.0 - n as f32 / 2.0,
            );
        }
    }
    if let Some(life) = f.worn {
        add(Topic::Backup, "Ổ SSD yếu, nên sao lưu ngay".into(), format!("còn {life}%"), true, 200.0);
    }
    if let Some((name, _, gain)) = &f.leak {
        add(Topic::Leak, format!("{name} ngốn RAM tăng dần"), format!("+{}", fmt::bytes(*gain)), true, 70.0 + gb(*gain) * 5.0);
    }
    // Trimming cannot make up for memory that is not there.
    if let Some(p) = f.short.filter(|p| *p >= 25) {
        add(Topic::Short, "RAM hay đầy: đóng bớt app hoặc nâng RAM".into(), format!("{p}% thời gian"), false, 44.0 + p as f32 / 4.0);
    }
    if let Some((name, minutes)) = &f.hog {
        add(
            Topic::Hog,
            format!("{name} chạy nền ngốn CPU"),
            fmt::span(*minutes as i64 * 60),
            true,
            72.0 + (*minutes).min(120) as f32 / 12.0,
        );
    }
    if f.unneeded.0 > 0 && f.unneeded.1 >= 80 * MB {
        let busy = f.memory_load >= 75;
        add(
            Topic::Background,
            format!("{} app nền không cần", f.unneeded.0),
            fmt::bytes(f.unneeded.1),
            false,
            if busy { 65.0 } else { 28.0 } + gb(f.unneeded.1) * 10.0,
        );
    }
    if f.junk >= 300 * MB {
        add(Topic::Junk, "Rác an toàn để dọn".into(), fmt::bytes(f.junk), false, 25.0 + gb(f.junk).min(20.0) * 2.0);
    }
    if f.spares.1 >= 200 * MB {
        add(
            Topic::Spares,
            format!("{} file lớn bị trùng", f.spares.0),
            fmt::bytes(f.spares.1),
            false,
            26.0 + gb(f.spares.1).min(20.0) * 2.0,
        );
    }
    if f.messy >= 15 {
        let value = if f.removable >= 50 * MB { format!("bỏ được {}", fmt::bytes(f.removable)) } else { String::new() };
        let score = 24.0 + (f.messy as f32 / 20.0).min(15.0) + gb(f.removable).min(20.0) * 1.5;
        add(Topic::Sort, format!("{} mục lộn xộn trong Downloads", fmt::count(f.messy)), value, false, score);
    }
    if let Some((name, gain)) = f.grower.as_ref().filter(|g| g.1 >= GB) {
        add(Topic::Growth, format!("{name} đang phình"), format!("+{} tuần này", fmt::bytes(*gain)), false, 22.0 + gb(*gain).min(30.0));
    }
    if f.forgotten.0 >= 2 && f.forgotten.1 >= GB {
        add(
            Topic::Forgotten,
            format!("{} app lâu không dùng", f.forgotten.0),
            fmt::bytes(f.forgotten.1),
            false,
            18.0 + gb(f.forgotten.1).min(20.0),
        );
    }
    // Shutting down with Fast Startup does not reset Windows; only a restart does.
    if f.uptime > 10 * fmt::DAY {
        add(Topic::Restart, "Lâu chưa khởi động lại".into(), fmt::span(f.uptime), false, 20.0 + (f.uptime / fmt::DAY).min(40) as f32 / 2.0);
    }
    if f.slow_start.0 > 0 && f.slow_start.1 >= 8_000 {
        let secs = (f.slow_start.1 as f32 / 1000.0).round();
        add(
            Topic::Startup,
            format!("{} app làm chậm khởi động", f.slow_start.0),
            format!("{secs:.0} giây CPU"),
            false,
            27.0 + secs.min(60.0) / 4.0,
        );
    } else if f.startup >= 4 {
        add(Topic::Startup, format!("{} app khởi động thừa", f.startup), String::new(), false, 26.0 + f.startup as f32);
    }

    v.sort_by(|a, b| b.score.total_cmp(&a.score));
    v.truncate(limit);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_healthy_machine_gets_no_advice() {
        let f =
            Facts { memory_load: 45, tight: Some(('C', 120 * GB, 240 * GB, None)), uptime: fmt::DAY, junk: 40 * MB, ..Default::default() };
        assert!(tips(&f, 5).is_empty());
    }

    #[test]
    fn a_full_drive_comes_first() {
        let f = Facts {
            memory_load: 60,
            unneeded: (5, 2 * GB),
            junk: 9 * GB,
            messy: 400,
            removable: 5 * GB,
            tight: Some(('C', 4 * GB, 240 * GB, Some(3))),
            uptime: 30 * fmt::DAY,
            ..Default::default()
        };
        let t = tips(&f, 3);
        assert_eq!(t.len(), 3);
        assert_eq!(t[0].topic, Topic::Drive);
        assert!(t[0].urgent);
    }

    #[test]
    fn a_busy_background_app_is_urgent_but_a_full_drive_more_so() {
        let mut f = Facts { hog: Some(("Foo".into(), 23)), junk: 9 * GB, messy: 300, ..Default::default() };
        let t = tips(&f, 4);
        assert_eq!((t[0].topic, t[0].urgent, t[0].value.as_str()), (Topic::Hog, true, "23 phút"));
        f.tight = Some(('C', 3 * GB, 240 * GB, None));
        assert_eq!(tips(&f, 4)[0].topic, Topic::Drive);
        // Nothing matters more than files about to be lost.
        f.worn = Some(2);
        assert_eq!(tips(&f, 4)[0].topic, Topic::Backup);
    }

    #[test]
    fn a_machine_often_short_of_memory_is_told_so() {
        let of = |short| tips(&Facts { short, ..Default::default() }, 4);
        assert!(of(Some(12)).is_empty() && of(None).is_empty());
        let t = of(Some(41));
        assert_eq!((t[0].topic, t[0].value.as_str()), (Topic::Short, "41% thời gian"));
    }

    #[test]
    fn measured_startup_cost_speaks_only_when_it_is_felt() {
        let of = |slow_start| tips(&Facts { slow_start, ..Default::default() }, 4);
        assert!(of((1, 3_500)).is_empty());
        let t = of((2, 12_400));
        assert_eq!((t[0].topic, t[0].title.as_str(), t[0].value.as_str()), (Topic::Startup, "2 app làm chậm khởi động", "12 giây CPU"));
    }

    #[test]
    fn memory_pressure_raises_background_apps() {
        let mut f = Facts { memory_load: 50, unneeded: (3, GB / 2), messy: 200, removable: 4 * GB, ..Default::default() };
        assert_ne!(tips(&f, 5)[0].topic, Topic::Background);
        f.memory_load = 88;
        assert_eq!(tips(&f, 5)[0].topic, Topic::Background);
    }
}
