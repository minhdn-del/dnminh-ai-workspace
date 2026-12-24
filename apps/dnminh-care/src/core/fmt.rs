//! Short Vietnamese formatting for sizes, counts and times.

pub const KB: u64 = 1024;
pub const MB: u64 = 1024 * KB;
pub const GB: u64 = 1024 * MB;
pub const HOUR: i64 = 3600;
pub const DAY: i64 = 24 * HOUR;

fn decimal(v: f64) -> String {
    let s = if v >= 100.0 {
        format!("{v:.0}")
    } else {
        let s = format!("{v:.1}");
        s.strip_suffix(".0").map(str::to_owned).unwrap_or(s)
    };
    s.replace('.', ",")
}

/// "5,9 GB"
pub fn bytes(n: u64) -> String {
    let (v, unit) = split_bytes(n);
    format!("{v} {unit}")
}

/// The unit a size reads best in.
fn unit(n: u64) -> (u64, &'static str) {
    // Switch units slightly early so "1000 MB" reads "1 GB".
    if n >= 1000 * GB {
        (1024 * GB, "TB")
    } else if n >= 1000 * MB {
        (GB, "GB")
    } else if n >= 1000 * KB || n == 0 {
        (MB, "MB")
    } else {
        (KB, "KB")
    }
}

/// ("5,9", "GB") for layouts that style the unit separately.
pub fn split_bytes(n: u64) -> (String, &'static str) {
    let (per, name) = unit(n);
    let v = n as f64 / per as f64;
    (if per >= GB { decimal(v) } else { format!("{:.0}", v.max((n > 0) as u8 as f64)) }, name)
}

/// ("2,3", "MB") for what passes in a second: megabytes keep a decimal, since that is where speeds live.
pub fn split_speed(n: u64) -> (String, &'static str) {
    if n < 1000 {
        return ("0".into(), "KB");
    }
    let (per, name) = unit(n);
    let v = n as f64 / per as f64;
    (if per >= MB && v < 100.0 { decimal(v) } else { format!("{:.0}", v.max(1.0)) }, name)
}

/// "2,3 MB/s".
pub fn speed(n: u64) -> String {
    let (v, unit) = split_speed(n);
    format!("{v} {unit}/s")
}

/// "9,7 / 15,7 GB": both in the unit of the second.
pub fn part_of(part: u64, whole: u64) -> String {
    let (per, name) = unit(whole);
    let n = |x: u64| if per >= GB { decimal(x as f64 / per as f64) } else { format!("{:.0}", x as f64 / per as f64) };
    format!("{} / {} {name}", n(part), n(whole))
}

/// 12.345
pub fn count(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// "3 giờ", "12 ngày"; always a single unit.
pub fn span(secs: i64) -> String {
    let s = secs.max(0);
    if s < 60 {
        "vài giây".into()
    } else if s < HOUR {
        format!("{} phút", s / 60)
    } else if s < 2 * DAY {
        format!("{} giờ", s / HOUR)
    } else if s < 60 * DAY {
        format!("{} ngày", s / DAY)
    } else if s < 730 * DAY {
        format!("{} tháng", s / (30 * DAY))
    } else {
        format!("{} năm", s / (365 * DAY))
    }
}

/// "3 giờ trước", "vừa xong"
pub fn ago(secs: i64) -> String {
    if secs < 60 {
        "vừa xong".into()
    } else {
        format!("{} trước", span(secs))
    }
}

/// "3 giờ 10 phút"
pub fn hours_minutes(secs: i64) -> String {
    let h = secs / HOUR;
    let m = (secs % HOUR) / 60;
    match (h, m) {
        (0, m) => format!("{m} phút"),
        (h, 0) => format!("{h} giờ"),
        (h, m) => format!("{h} giờ {m} phút"),
    }
}

/// One decimal with a comma.
pub fn one(v: f64) -> String {
    decimal(v)
}

pub fn percent(v: f32) -> String {
    format!("{:.0}%", v)
}

/// Shortens a path for display: "C:\Users\x\AppData\Local\Zalo" -> "AppData › Local › Zalo".
pub fn crumbs(path: &str, home: &str) -> String {
    let p = path.strip_prefix(home).unwrap_or(path);
    let parts: Vec<&str> = p.split('\\').filter(|s| !s.is_empty()).collect();
    let shown = if parts.len() > 4 {
        let mut v = vec![parts[0], "…"];
        v.extend_from_slice(&parts[parts.len() - 2..]);
        v
    } else {
        parts
    };
    shown.join(" › ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_speeds() {
        assert_eq!(speed(0), "0 KB/s");
        assert_eq!(speed(180 * KB), "180 KB/s");
        assert_eq!(speed(2400 * KB), "2,3 MB/s");
        assert_eq!(speed(18 * MB), "18 MB/s");
        assert_eq!(speed(350 * MB), "350 MB/s");
        assert_eq!(split_speed(1500 * MB), ("1,5".to_owned(), "GB"));
    }

    #[test]
    fn formats_sizes() {
        assert_eq!(bytes(0), "0 MB");
        assert_eq!(bytes(10), "1 KB");
        assert_eq!(bytes(640 * MB), "640 MB");
        assert_eq!(bytes(1010 * MB), "1 GB");
        assert_eq!(bytes((5.9 * GB as f64) as u64), "5,9 GB");
        assert_eq!(bytes(238 * GB), "238 GB");
        assert_eq!(bytes(1863 * GB), "1,8 TB");
        assert_eq!(part_of(738 * MB, 16 * GB), "0,7 / 16 GB");
        assert_eq!(part_of(300 * GB, 2048 * GB), "0,3 / 2 TB");
    }

    #[test]
    fn formats_times() {
        assert_eq!(ago(5), "vừa xong");
        assert_eq!(ago(3 * HOUR + 10), "3 giờ trước");
        assert_eq!(span(45 * DAY), "45 ngày");
        assert_eq!(span(200 * DAY), "6 tháng");
        assert_eq!(hours_minutes(3 * HOUR + 600), "3 giờ 10 phút");
        assert_eq!(count(1234567), "1.234.567");
    }

    #[test]
    fn shortens_paths() {
        let h = r"C:\Users\an";
        assert_eq!(crumbs(r"C:\Users\an\AppData\Local\Zalo", h), "AppData › Local › Zalo");
        assert_eq!(crumbs(r"C:\Users\an\AppData\Local\a\b\c\d", h), "AppData › … › c › d");
        assert_eq!(crumbs(r"D:\Phim", h), "D: › Phim");
    }
}
