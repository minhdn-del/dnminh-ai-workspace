//! What kind of thing a file is, and which folder that kind lives in.

use super::text::{fold, tokens};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Category {
    Document,
    Image,
    Video,
    Audio,
    Software,
    Archive,
    Design,
    Data,
    Other,
}

pub const ALL: [Category; 9] = [
    Category::Document,
    Category::Image,
    Category::Video,
    Category::Audio,
    Category::Software,
    Category::Archive,
    Category::Design,
    Category::Data,
    Category::Other,
];

impl Category {
    pub fn folder(self) -> &'static str {
        match self {
            Category::Document => "Tài liệu",
            Category::Image => "Hình ảnh",
            Category::Video => "Video",
            Category::Audio => "Âm thanh",
            Category::Software => "Phần mềm",
            Category::Archive => "File nén",
            Category::Design => "Thiết kế",
            Category::Data => "Dữ liệu",
            Category::Other => "Khác",
        }
    }

    pub fn from_folder(name: &str) -> Option<Category> {
        ALL.into_iter().find(|c| c.folder() == name)
    }

    /// `size` settles extensions that mean two things (.ts is video or TypeScript).
    pub fn of(ext: &str, size: u64) -> Category {
        use Category::*;
        match ext {
            "pdf" | "doc" | "docx" | "docm" | "dot" | "dotx" | "rtf" | "odt" | "txt" | "md" | "tex" | "pages" | "wps" | "xls" | "xlsx"
            | "xlsm" | "xlsb" | "xltx" | "csv" | "ods" | "numbers" | "et" | "ppt" | "pptx" | "pptm" | "pps" | "ppsx" | "potx" | "odp"
            | "key" | "dps" | "epub" | "mobi" | "azw3" | "djvu" | "xps" | "oxps" | "chm" | "prc" | "msg" | "eml" | "one" | "ics"
            | "vcf" | "xmind" | "mmap" | "hwp" | "gdoc" | "gsheet" | "gslides" => Document,
            "jpg" | "jpeg" | "jfif" | "png" | "gif" | "bmp" | "webp" | "heic" | "heif" | "avif" | "tif" | "tiff" | "ico" | "raw"
            | "cr2" | "cr3" | "nef" | "arw" | "dng" | "orf" | "rw2" | "raf" => Image,
            "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "mpg" | "mpeg" | "mts" | "m2ts" | "3gp" | "vob" | "ogv"
            | "rmvb" | "srt" | "ass" | "vtt" => Video,
            "ts" if size > 5 * 1024 * 1024 => Video,
            "mp3" | "wav" | "flac" | "m4a" | "aac" | "ogg" | "opus" | "wma" | "aiff" | "mid" | "midi" | "amr" | "ape" | "alac" | "m4b" => {
                Audio
            }
            "exe" | "msi" | "msix" | "msixbundle" | "appx" | "appxbundle" | "appinstaller" | "apk" | "xapk" | "dmg" | "pkg" | "deb"
            | "rpm" | "iso" | "img" | "jar" | "msu" | "msp" | "appimage" => Software,
            "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "cab" | "lzh" | "001" | "z01" | "r00" => Archive,
            "psd" | "psb" | "ai" | "eps" | "svg" | "fig" | "sketch" | "xd" | "indd" | "idml" | "cdr" | "dwg" | "dxf" | "skp" | "3ds"
            | "max" | "blend" | "obj" | "fbx" | "stl" | "step" | "stp" | "c4d" | "aep" | "prproj" | "drp" | "afdesign" | "afphoto"
            | "rvt" | "glb" | "gltf" | "ttf" | "otf" | "woff" | "woff2" | "ttc" | "cube" | "lut" | "atn" | "abr" => Design,
            "json" | "xml" | "yaml" | "yml" | "html" | "htm" | "mhtml" | "css" | "js" | "ts" | "jsx" | "tsx" | "vue" | "py" | "ipynb"
            | "java" | "kt" | "c" | "cpp" | "h" | "hpp" | "cs" | "go" | "rs" | "rb" | "php" | "sql" | "db" | "sqlite" | "sqlite3"
            | "sh" | "ps1" | "bat" | "cmd" | "vbs" | "log" | "ini" | "cfg" | "conf" | "toml" | "env" | "bak" | "dat" | "bin" | "crx"
            | "vsix" | "whl" | "parquet" | "xsd" | "lua" | "dart" | "swift" | "reg" | "pem" | "crt" | "cer" | "p12" | "pfx" => Data,
            _ => Other,
        }
    }
}

/// Interrupted browser or downloader leftovers.
pub fn is_partial(ext: &str) -> bool {
    matches!(ext, "crdownload" | "part" | "partial" | "download" | "opdownload" | "aria2" | "!ut" | "bc!" | "tdownload" | "xltd")
}

pub fn is_installer_ext(ext: &str) -> bool {
    matches!(ext, "exe" | "msi" | "msix" | "msixbundle" | "appx" | "appxbundle" | "appinstaller")
}

/// Themes that deserve their own subfolder once a few files share them.
struct Theme {
    folder: &'static str,
    category: Category,
    /// Folded words or phrases, matched on word boundaries.
    phrases: &'static [&'static str],
}

const THEMES: &[Theme] = &[
    Theme {
        folder: "Hóa đơn",
        category: Category::Document,
        phrases: &[
            "hoa don",
            "hoadon",
            "invoice",
            "invoices",
            "receipt",
            "bien lai",
            "phieu thu",
            "phieu chi",
            "sao ke",
            "saoke",
            "einvoice",
            "e invoice",
            "bank statement",
            "payslip",
            "bang luong",
            "uy nhiem chi",
        ],
    },
    Theme {
        folder: "Báo giá",
        category: Category::Document,
        phrases: &["bao gia", "baogia", "quotation", "bang gia", "price list", "pricelist"],
    },
    Theme {
        folder: "Hợp đồng",
        category: Category::Document,
        phrases: &["hop dong", "hopdong", "contract", "agreement", "phu luc", "thoa thuan", "bien ban", "hdld", "hdkt", "nda"],
    },
    Theme {
        folder: "Hồ sơ cá nhân",
        category: Category::Document,
        phrases: &[
            "cv",
            "resume",
            "ho so",
            "hoso",
            "cccd",
            "cmnd",
            "passport",
            "ho chieu",
            "khai sinh",
            "so yeu ly lich",
            "curriculum vitae",
            "bang tot nghiep",
            "giay kham",
            "don xin",
            "bang diem",
        ],
    },
    Theme {
        folder: "Học tập",
        category: Category::Document,
        phrases: &[
            "bai tap",
            "baitap",
            "giao trinh",
            "giaotrinh",
            "de thi",
            "dethi",
            "luan van",
            "luanvan",
            "do an",
            "bai giang",
            "tieu luan",
            "de cuong",
            "on tap",
            "lecture",
            "homework",
            "assignment",
            "thesis",
            "syllabus",
            "khoa luan",
            "chuong",
        ],
    },
    Theme { folder: "Báo cáo", category: Category::Document, phrases: &["bao cao", "baocao", "report", "reports"] },
    Theme {
        folder: "Ảnh chụp màn hình",
        category: Category::Image,
        phrases: &["screenshot", "screen shot", "anh chup man hinh", "screenshots", "snip", "snipaste", "man hinh"],
    },
];

/// Themes that are obvious enough to use even for a single file.
fn always_grouped(folder: &str) -> bool {
    folder == "Ảnh chụp màn hình"
}

fn ext_theme(ext: &str) -> Option<(&'static str, Category)> {
    Some(match ext {
        "xls" | "xlsx" | "xlsm" | "xlsb" | "xltx" | "csv" | "ods" | "numbers" | "et" => ("Bảng tính", Category::Document),
        "ppt" | "pptx" | "pptm" | "pps" | "ppsx" | "potx" | "odp" | "key" | "dps" => ("Trình chiếu", Category::Document),
        "epub" | "mobi" | "azw3" | "prc" | "djvu" | "chm" => ("Sách", Category::Document),
        "ttf" | "otf" | "woff" | "woff2" | "ttc" => ("Font", Category::Design),
        _ => return None,
    })
}

/// Theme subfolder of a file, if its name or type points at one.
pub struct ThemeHit {
    pub folder: &'static str,
    pub category: Category,
    /// Worth a folder even when nothing else matches.
    pub always: bool,
}

pub fn theme(stem: &str, ext: &str, cat: Category) -> Option<ThemeHit> {
    let words: Vec<String> = tokens(stem).into_iter().map(|t| t.key).collect();
    let line = format!(" {} ", words.join(" "));
    // "HoaDon" splits into two words; "hoadon" does not. Both must match.
    for t in THEMES {
        // Scans of invoices and contracts are often images or XML.
        let fits = t.category == cat || (t.category == Category::Document && cat == Category::Data && ext == "xml");
        if fits && t.phrases.iter().any(|p| line.contains(&format!(" {p} "))) {
            return Some(ThemeHit { folder: t.folder, category: t.category, always: always_grouped(t.folder) });
        }
    }
    let (folder, category) = ext_theme(ext)?;
    (category == cat).then_some(ThemeHit { folder, category, always: false })
}

/// True when the phrase is already covered by a theme, so it should not become a project folder.
pub fn is_theme_phrase(phrase: &str) -> bool {
    let p = fold(phrase);
    let squashed = p.replace(' ', "");
    THEMES.iter().flat_map(|t| t.phrases).any(|x| *x == p || x.replace(' ', "") == squashed)
}

/// Every folder name the organiser may create on its own.
pub fn is_own_folder(name: &str) -> bool {
    Category::from_folder(name).is_some() || matches!(name, "AI" | "Mã nguồn" | "Sao lưu")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typescript_is_not_video() {
        assert_eq!(Category::of("ts", 4_000), Category::Data);
        assert_eq!(Category::of("ts", 90_000_000), Category::Video);
    }

    #[test]
    fn finds_themes_with_or_without_accents() {
        for n in ["Hóa đơn tháng 3", "HoaDon_T3", "hoadon-3", "INVOICE 2231"] {
            assert_eq!(theme(n, "pdf", Category::Document).unwrap().folder, "Hóa đơn", "{n}");
        }
        assert_eq!(theme("Hợp đồng thuê nhà", "docx", Category::Document).unwrap().folder, "Hợp đồng");
        assert_eq!(theme("CV_Nguyen_Van_A", "pdf", Category::Document).unwrap().folder, "Hồ sơ cá nhân");
        assert_eq!(theme("Screenshot 2026-01-02", "png", Category::Image).unwrap().folder, "Ảnh chụp màn hình");
    }

    #[test]
    fn theme_words_match_whole_words_only() {
        // "cv" inside another word is not a CV.
        assert!(theme("recvbuffer notes", "pdf", Category::Document).is_none());
        assert!(theme("contractor list", "pdf", Category::Document).is_none());
    }

    #[test]
    fn invoice_xml_counts_as_a_document() {
        let t = theme("hoadon_1C24TAA", "xml", Category::Data).unwrap();
        assert_eq!((t.folder, t.category), ("Hóa đơn", Category::Document));
        assert!(theme("config", "xml", Category::Data).is_none());
    }

    #[test]
    fn spreadsheets_get_a_type_folder() {
        assert_eq!(theme("dữ liệu thô", "xlsx", Category::Document).unwrap().folder, "Bảng tính");
    }
}
