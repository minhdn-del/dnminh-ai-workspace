//! Name handling: Vietnamese-aware folding and tokenising of file names.

/// Lowercases and strips diacritics so "Hóa Đơn" and "hoa don" compare equal.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if ('\u{0300}'..='\u{036F}').contains(&c) {
            continue;
        }
        for l in c.to_lowercase() {
            if ('\u{0300}'..='\u{036F}').contains(&l) {
                continue;
            }
            out.push(base_letter(l));
        }
    }
    out
}

fn base_letter(c: char) -> char {
    match c {
        'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ' | 'ẩ' | 'ẫ' | 'ậ' | 'ä' | 'å' | 'ā' => {
            'a'
        }
        'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' | 'ë' | 'ē' => 'e',
        'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' | 'î' | 'ï' | 'ī' => 'i',
        'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ' | 'ở' | 'ỡ' | 'ợ' | 'ö' | 'ø' | 'ō' => {
            'o'
        }
        'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' | 'û' | 'ü' | 'ū' => 'u',
        'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' | 'ÿ' => 'y',
        'đ' => 'd',
        'ç' => 'c',
        'ñ' => 'n',
        _ => c,
    }
}

/// Splits "name.ext" into a stem and a lowercase extension.
pub fn split_ext(name: &str) -> (&str, String) {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() && name.len() - i <= 16 => {
            let ext = &name[i + 1..];
            if ext.chars().all(|c| c.is_ascii_alphanumeric() || c == '!' || c == '_') {
                (&name[..i], ext.to_ascii_lowercase())
            } else {
                (name, String::new())
            }
        }
        _ => (name, String::new()),
    }
}

/// One word of a file name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    /// Folded form used for comparison.
    pub key: String,
    /// Original spelling, for display.
    pub raw: String,
    /// True when no separator stood between this word and the previous one.
    pub glued: bool,
}

/// Breaks a file stem into words: separators, camelCase and letter/digit runs.
pub fn tokens(stem: &str) -> Vec<Token> {
    #[derive(PartialEq, Clone, Copy)]
    enum K {
        Lower,
        Upper,
        Digit,
    }
    let mut out: Vec<Token> = Vec::new();
    let mut cur = String::new();
    let mut kinds: Vec<K> = Vec::new();
    let mut glued = false;

    fn flush(out: &mut Vec<Token>, cur: &mut String, glued: &mut bool, next_glued: bool) {
        if !cur.is_empty() {
            let raw = std::mem::take(cur);
            out.push(Token { key: fold(&raw), raw, glued: *glued });
        }
        *glued = next_glued;
    }

    let chars: Vec<char> = stem.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if ('\u{0300}'..='\u{036F}').contains(&c) {
            cur.push(c);
            continue;
        }
        if !c.is_alphanumeric() {
            flush(&mut out, &mut cur, &mut glued, false);
            kinds.clear();
            continue;
        }
        let k = if c.is_numeric() {
            K::Digit
        } else if c.is_uppercase() {
            K::Upper
        } else {
            K::Lower
        };
        let run = |want: fn(K) -> bool| kinds.iter().rev().take_while(|k| want(**k)).count();
        let split = match (kinds.last().copied(), k) {
            // fooBar
            (Some(K::Lower), K::Upper) => run(|k| k == K::Lower) >= 2,
            // VSCode -> VS + Code
            (Some(K::Upper), K::Upper) => run(|k| k == K::Upper) >= 2 && chars.get(i + 1).is_some_and(|n| n.is_lowercase()),
            // hopdong2024, but not mp3 or v2
            (Some(K::Lower | K::Upper), K::Digit) => run(|k| k != K::Digit) >= 3,
            // 2024hopdong
            (Some(K::Digit), K::Lower | K::Upper) => run(|k| k == K::Digit) >= 4,
            _ => false,
        };
        if split {
            flush(&mut out, &mut cur, &mut glued, true);
            kinds.clear();
        }
        cur.push(c);
        kinds.push(k);
    }
    flush(&mut out, &mut cur, &mut glued, false);
    out
}

/// Breaks a name into the words the sorting rules look at. Unlike `tokens`, letters and digits
/// always part ("PI10001" is "pi" and "10001"), so a short keyword is found wherever it stands alone.
pub fn words(stem: &str) -> Vec<Token> {
    words_with(stem, true)
}

/// The same, but a capital inside a word does not start a new one: "ChatGPT" and "CapCut" are
/// names, not two words each.
pub fn whole_words(stem: &str) -> Vec<Token> {
    words_with(stem, false)
}

fn words_with(stem: &str, camel: bool) -> Vec<Token> {
    #[derive(PartialEq, Clone, Copy)]
    enum K {
        Lower,
        Upper,
        Digit,
        /// Letters without case, such as Chinese.
        Other,
    }
    let mut out: Vec<Token> = Vec::new();
    let mut cur = String::new();
    let mut last: Option<K> = None;
    let mut uppers = 0usize;
    let mut glued = false;
    let chars: Vec<char> = stem.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if ('\u{0300}'..='\u{036F}').contains(&c) {
            cur.push(c);
            continue;
        }
        if !c.is_alphanumeric() {
            if !cur.is_empty() {
                let raw = std::mem::take(&mut cur);
                out.push(Token { key: fold(&raw), raw, glued });
            }
            (last, uppers, glued) = (None, 0, false);
            continue;
        }
        let k = if c.is_numeric() {
            K::Digit
        } else if c.is_uppercase() {
            K::Upper
        } else if c.is_lowercase() {
            K::Lower
        } else {
            K::Other
        };
        let split = match (last, k) {
            (None, _) => false,
            // HTTPServer -> HTTP + Server
            (Some(K::Upper), K::Upper) => camel && uppers >= 2 && chars.get(i + 1).is_some_and(|n| n.is_lowercase()),
            (Some(K::Upper), K::Lower) => false,
            (Some(K::Lower), K::Upper) => camel,
            (Some(a), b) => a != b,
        };
        if split && !cur.is_empty() {
            let raw = std::mem::take(&mut cur);
            out.push(Token { key: fold(&raw), raw, glued });
            glued = true;
            uppers = 0;
        }
        uppers = if k == K::Upper { uppers + 1 } else { 0 };
        cur.push(c);
        last = Some(k);
    }
    if !cur.is_empty() {
        let raw = cur;
        out.push(Token { key: fold(&raw), raw, glued });
    }
    out
}

/// Copy marks that browsers and Explorer add: "a (1)", "a - Copy", "a - Bản sao (2)".
pub fn strip_copy_mark(stem: &str) -> (&str, bool) {
    let mut s = stem.trim_end();
    let mut hit = false;
    loop {
        let before = s;
        if let Some(open) = s.rfind('(') {
            if s.ends_with(')') && open > 0 {
                let inner = &s[open + 1..s.len() - 1];
                if !inner.is_empty() && inner.len() <= 3 && inner.bytes().all(|b| b.is_ascii_digit()) {
                    s = s[..open].trim_end();
                }
            }
        }
        for mark in [" - copy", " - bản sao", " copy", "_copy", " - sao chép"] {
            // Compare on characters: lowercase Vietnamese may differ in byte length.
            let tail: String = s.chars().rev().take(mark.chars().count()).collect::<Vec<_>>().into_iter().rev().collect();
            if tail.to_lowercase() == mark {
                let cut = s.len() - tail.len();
                if cut > 0 {
                    s = s[..cut].trim_end();
                }
            }
        }
        if s == before {
            return (s, hit);
        }
        hit = true;
    }
}

/// Makes a string usable as a Windows folder name.
pub fn safe_folder_name(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { ' ' } else { c }).collect();
    let joined = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = joined.chars().take(60).collect();
    let t = short.trim_end_matches(['.', ' ']).to_owned();
    const RESERVED: &[&str] = &["con", "prn", "aux", "nul"];
    let low = t.to_lowercase();
    let device = low.len() == 4 && (low.starts_with("com") || low.starts_with("lpt")) && low.as_bytes()[3].is_ascii_digit();
    if RESERVED.contains(&low.as_str()) || device {
        format!("{t}_")
    } else {
        t
    }
}

/// Words that name neither a subject nor a product.
const FILLER: &[&str] = &["the", "and", "for", "from", "with", "of", "to", "in", "on", "by", "a", "an", "my", "your"];

const INSTALLER: &[&str] = &[
    "setup",
    "set",
    "up",
    "install",
    "installer",
    "installation",
    "x64",
    "x86",
    "win",
    "win32",
    "win64",
    "windows",
    "amd64",
    "arm64",
    "amd",
    "arm",
    "64bit",
    "32bit",
    "bit",
    "portable",
    "release",
    "stable",
    "beta",
    "user",
    "system",
    "web",
    "bootstrapper",
    "client",
    "offline",
    "online",
    "official",
    "latest",
    "update",
    "updated",
    "full",
    "free",
    "new",
    "final",
    "copy",
    "signed",
    "vi",
    "en",
    "us",
    "vn",
    "version",
    "ver",
    "exe",
    "msi",
    "standalone",
    "enterprise",
    "community",
];

const TOPIC: &[&str] = &[
    // English
    "new",
    "old",
    "final",
    "copy",
    "file",
    "files",
    "document",
    "documents",
    "doc",
    "docs",
    "untitled",
    "download",
    "downloads",
    "downloaded",
    "image",
    "images",
    "img",
    "photo",
    "photos",
    "pic",
    "picture",
    "screenshot",
    "screen",
    "shot",
    "capture",
    "video",
    "audio",
    "record",
    "recording",
    "scan",
    "scanned",
    "unnamed",
    "edited",
    "edit",
    "draft",
    "version",
    "ver",
    "rev",
    "full",
    "free",
    "latest",
    "update",
    "updated",
    "signed",
    "export",
    "exported",
    "output",
    "result",
    "data",
    "test",
    "sample",
    "demo",
    "example",
    "temp",
    "tmp",
    "backup",
    "part",
    "page",
    "pages",
    "attachment",
    "received",
    "view",
    "print",
    "online",
    "official",
    "hd",
    "fullhd",
    "ok",
    "am",
    "pm",
    "at",
    "no",
    "id",
    "setup",
    "install",
    "installer",
    "x64",
    "x86",
    "win",
    "windows",
    "vi",
    "en",
    "us",
    "vn",
    // Where a file came from is not what it is about.
    "whatsapp",
    "telegram",
    "zalo",
    "messenger",
    "facebook",
    "fb",
    "messages",
    // Vietnamese words that stay neutral on their own
    "va",
    "cua",
    "cho",
    "voi",
    "cac",
    "nhung",
    "mot",
    "so",
    "moi",
    "cu",
    "ve",
    "tep",
    "trang",
    "ngay",
    "thang",
    "nam",
    "gio",
    "luc",
    "nhan",
    "gui",
    "da",
    "dang",
    "chua",
    "lan",
    "phan",
    "la",
];

/// Vietnamese pairs that are neutral together although each syllable can matter elsewhere.
const TOPIC_PAIRS: &[(&str, &str)] = &[
    ("ban", "sao"),
    ("ban", "cuoi"),
    ("cuoi", "cung"),
    ("ban", "moi"),
    ("ban", "goc"),
    ("ban", "in"),
    ("tai", "lieu"),
    ("tai", "ve"),
    ("tep", "tin"),
    ("hinh", "anh"),
    ("anh", "chup"),
    ("chup", "man"),
    ("man", "hinh"),
    ("noi", "dung"),
    ("bo", "sung"),
    ("chinh", "sua"),
    ("hoan", "chinh"),
    ("hoan", "thien"),
    ("da", "ky"),
];

fn is_code(key: &str) -> bool {
    if key.chars().count() <= 1 || key.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    // v1, v23
    let version = key.strip_prefix('v').is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()));
    version || looks_random(key)
}

/// Words that say nothing about what a file is about.
pub fn is_noise(key: &str) -> bool {
    is_code(key) || FILLER.contains(&key) || TOPIC.contains(&key)
}

/// Words that say nothing about which product an installer contains.
pub fn is_installer_noise(key: &str) -> bool {
    is_code(key) || FILLER.contains(&key) || INSTALLER.contains(&key)
}

/// Marks the words of a name that carry meaning, taking neutral pairs into account.
pub fn meaningful(t: &[Token]) -> Vec<bool> {
    let mut keep: Vec<bool> = t.iter().map(|x| !is_noise(&x.key)).collect();
    for i in 1..t.len() {
        if TOPIC_PAIRS.contains(&(t[i - 1].key.as_str(), t[i].key.as_str())) {
            keep[i - 1] = false;
            keep[i] = false;
        }
    }
    keep
}

/// Hashes, UUID pieces, camera serials: long mixes of letters and digits.
pub fn looks_random(key: &str) -> bool {
    let n = key.chars().count();
    let digits = key.chars().filter(|c| c.is_ascii_digit()).count();
    let letters = n - digits;
    if digits == 0 {
        // A long consonant pile is not a word.
        if n < 9 || !key.is_ascii() {
            return false;
        }
        let vowels = key.chars().filter(|c| "aeiouy".contains(*c)).count();
        return vowels * 6 < n;
    }
    if letters == 0 {
        return true;
    }
    if n >= 8 {
        let hex = key.chars().all(|c| c.is_ascii_hexdigit());
        return hex || digits * 5 >= n;
    }
    n >= 5 && digits >= 2 && letters >= 2 && !key.chars().next().unwrap().is_ascii_alphabetic()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(s: &str) -> Vec<String> {
        tokens(s).into_iter().map(|t| t.key).collect()
    }

    #[test]
    fn folds_vietnamese_in_both_unicode_forms() {
        assert_eq!(fold("Hóa Đơn Điện Tử"), "hoa don dien tu");
        assert_eq!(fold("Ho\u{0301}a đơn"), "hoa don");
        assert_eq!(fold("NGUYỄN THỊ ƯỚC"), "nguyen thi uoc");
    }

    #[test]
    fn splits_words() {
        assert_eq!(keys("ZaloSetup-24.7.1"), ["zalo", "setup", "24", "7", "1"]);
        assert_eq!(keys("VSCodeUserSetup-x64"), ["vs", "code", "user", "setup", "x64"]);
        assert_eq!(keys("hopdong2024_ban_cuoi"), ["hopdong", "2024", "ban", "cuoi"]);
        assert_eq!(keys("bài tập lớn (1)"), ["bai", "tap", "lon", "1"]);
        assert_eq!(keys("song.mp3"), ["song", "mp3"]);
        assert_eq!(keys("report v2"), ["report", "v2"]);
    }

    #[test]
    fn rule_words_always_part_letters_from_digits() {
        let w = |s: &str| words(s).into_iter().map(|t| t.key).collect::<Vec<_>>();
        assert_eq!(w("PI_10001-10002 MAU B_1"), ["pi", "10001", "10002", "mau", "b", "1"]);
        assert_eq!(w("PI10001"), ["pi", "10001"]);
        assert_eq!(w("capital"), ["capital"]);
        assert_eq!(w("PackingList HealthCertificate"), ["packing", "list", "health", "certificate"]);
        assert_eq!(w("NWDDocument_V3"), ["nwd", "document", "v", "3"]);
        assert_eq!(w("Hóa đơn Kỳ20"), ["hoa", "don", "ky", "20"]);
        assert_eq!(w("ho\u{0301}a đơn"), ["hoa", "don"]);
        assert_eq!(w("abc0021提单(AL)"), ["abc", "0021", "提单", "al"]);
        let whole = |s: &str| whole_words(s).into_iter().map(|t| t.key).collect::<Vec<_>>();
        assert_eq!(whole("ChatGPT Image CapCut_12 WinRAR"), ["chatgpt", "image", "capcut", "12", "winrar"]);
        // The spelling as written stays available: some keywords only count in capitals.
        assert_eq!(words("Draft CO")[1].raw, "CO");
    }

    #[test]
    fn keeps_combining_marks_with_their_letter() {
        assert_eq!(keys("ba\u{0301}o ca\u{0301}o"), ["bao", "cao"]);
    }

    #[test]
    fn splits_extensions() {
        assert_eq!(split_ext("a.PDF"), ("a", "pdf".into()));
        assert_eq!(split_ext("archive.tar.gz"), ("archive.tar", "gz".into()));
        assert_eq!(split_ext(".gitignore"), (".gitignore", String::new()));
        assert_eq!(split_ext("Báo cáo v1. bản cuối"), ("Báo cáo v1. bản cuối", String::new()));
        assert_eq!(split_ext("noext"), ("noext", String::new()));
    }

    #[test]
    fn recognises_noise() {
        for k in ["1", "2024", "setup", "x64", "final", "v2", "a3f8c91b22de", "9f8e7d6c5b"] {
            assert!(is_noise(k), "{k}");
        }
        for k in ["chrome", "hoasenpos", "luan", "marketing", "python", "mp3"] {
            assert!(!is_noise(k), "{k}");
        }
        // The same word can be a source in one place and a product in another.
        assert!(is_noise("zalo") && !is_installer_noise("zalo"));
    }

    #[test]
    fn neutral_pairs_do_not_ban_their_syllables() {
        let m = |s: &str| meaningful(&tokens(s));
        assert_eq!(m("bản sao"), [false, false]);
        assert_eq!(m("Sao Mai Spa"), [true, true, true]);
    }
}
