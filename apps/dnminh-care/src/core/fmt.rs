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

/// ("5,9", "GB") for layouts that style the unit separately.
pub fn split_bytes(n: u64) -> (String, &'static str) {
    let f = n as f64;
    // Switch units slightly early so "1000 MB" reads "1 GB".
    if f >= 1000.0 * GB as f64 {
        (decimal(f / (1024.0 * GB as f64)), "TB")
    } else if f >= 1000.0 * MB as f64 {
        (decimal(f / GB as f64), "GB")
    } else if f >= 1000.0 * KB as f64 {
        (format!("{:.0}", f / MB as f64), "MB")
    } else if n == 0 {
        ("0".into(), "MB")
    } else {
        (format!("{:.0}", (f / KB as f64).max(1.0)), "KB")
    }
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
    fn formats_sizes() {
        assert_eq!(bytes(0), "0 MB");
        assert_eq!(bytes(10), "1 KB");
        assert_eq!(bytes(640 * MB), "640 MB");
        assert_eq!(bytes(1010 * MB), "1 GB");
        assert_eq!(bytes((5.9 * GB as f64) as u64), "5,9 GB");
        assert_eq!(bytes(238 * GB), "238 GB");
        assert_eq!(bytes(1863 * GB), "1,8 TB");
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
