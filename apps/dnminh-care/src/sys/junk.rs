//! Finds and removes files that programs recreate on their own.

use super::files::{self, each, Item};
use super::{env, long, now, recycle, Handle, W};
use windows::Win32::Storage::FileSystem::*;

/// A group shown as one line in the interface.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Kind {
    pub id: &'static str,
    pub name: &'static str,
    pub on: bool,
    /// Needs administrator rights.
    pub admin: bool,
}

pub const KINDS: [Kind; 9] = [
    Kind { id: "temp", name: "File tạm", on: true, admin: false },
    Kind { id: "browser", name: "Cache trình duyệt", on: true, admin: false },
    Kind { id: "apps", name: "Cache ứng dụng", on: true, admin: false },
    Kind { id: "shader", name: "Cache đồ họa", on: true, admin: false },
    Kind { id: "reports", name: "Báo cáo lỗi", on: true, admin: false },
    Kind { id: "dev", name: "Cache lập trình", on: false, admin: false },
    Kind { id: "recycle", name: "Thùng rác", on: false, admin: false },
    Kind { id: "windows", name: "File tạm Windows", on: false, admin: true },
    Kind { id: "update", name: "Bản cập nhật đã tải", on: false, admin: true },
];

/// A folder whose contents can go. The folder itself stays.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub dir: String,
    /// Only files untouched for this long.
    pub min_age: i64,
}

fn t(dir: String, days: i64) -> Target {
    Target { dir, min_age: days * 86_400 }
}

/// Folders inside a Chromium profile that hold nothing but caches.
const CHROMIUM: &[&str] = &["Cache", "Code Cache", "GPUCache", "DawnCache", "DawnGraphiteCache", "DawnWebGPUCache"];

/// Is the program that owns this cache running? Chromium keeps its index file open.
fn in_use(dir: &str) -> bool {
    ["index", r"Cache_Data\index", r"Cache_Data\data_0", "data_0", r"js\index"].iter().any(|f| {
        let p = format!(r"{dir}\{f}");
        // SAFETY: handle is closed by the guard.
        let r = unsafe {
            CreateFileW(W::new(&long(&p)).p(), FILE_GENERIC_READ.0, FILE_SHARE_NONE, None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None)
        };
        match r {
            Ok(h) => {
                drop(Handle(h));
                false
            }
            Err(e) => e.code() == windows::Win32::Foundation::ERROR_SHARING_VIOLATION.to_hresult(),
        }
    })
}

fn chromium_profile(dir: &str, out: &mut Vec<Target>) {
    let found: Vec<String> = CHROMIUM.iter().map(|c| format!(r"{dir}\{c}")).filter(|p| files::exists(p)).collect();
    if !found.iter().any(|p| in_use(p)) {
        out.extend(found.into_iter().map(|p| t(p, 0)));
    }
}

fn subdirs(dir: &str) -> Vec<String> {
    let mut v = Vec::new();
    each(dir, |i: Item| {
        if i.is_dir() && !i.is_link() && !i.is_online() {
            v.push(i.name);
        }
    });
    v
}

pub fn targets(id: &str) -> Vec<Target> {
    let (local, roaming) = (files::local(), files::roaming());
    let mut v = Vec::new();
    match id {
        "temp" => {
            v.push(t(format!(r"{local}\Temp"), 1));
            let tmp = env("TEMP");
            let own = tmp.to_lowercase().starts_with(&files::home().to_lowercase()) && tmp.to_lowercase().contains("temp");
            if own && !tmp.eq_ignore_ascii_case(&v[0].dir) && !tmp.contains('~') {
                v.push(t(tmp, 1));
            }
        }
        "browser" => {
            for b in [
                r"Google\Chrome\User Data",
                r"Microsoft\Edge\User Data",
                r"CocCoc\Browser\User Data",
                r"BraveSoftware\Brave-Browser\User Data",
                r"Vivaldi\User Data",
                r"Chromium\User Data",
                r"Yandex\YandexBrowser\User Data",
            ] {
                let base = format!(r"{local}\{b}");
                for p in subdirs(&base) {
                    if p == "Default" || p.starts_with("Profile ") || p == "Guest Profile" {
                        chromium_profile(&format!(r"{base}\{p}"), &mut v);
                    }
                }
            }
            for p in subdirs(&format!(r"{local}\Opera Software")) {
                chromium_profile(&format!(r"{local}\Opera Software\{p}"), &mut v);
            }
            let ff = format!(r"{local}\Mozilla\Firefox\Profiles");
            for p in subdirs(&ff) {
                let c = format!(r"{ff}\{p}\cache2");
                if files::exists(&c) && !files::is_locked(&format!(r"{c}\index")) {
                    v.push(t(c, 0));
                }
            }
            v.push(t(format!(r"{local}\Microsoft\Windows\INetCache\IE"), 1));
        }
        "apps" => {
            // Any Electron or CEF program gives itself away by its folder layout.
            let browsers = [
                "google",
                "microsoft",
                "coccoc",
                "bravesoftware",
                "vivaldi",
                "chromium",
                "yandex",
                "opera software",
                "mozilla",
                "packages",
                "temp",
            ];
            for base in [&roaming, &local] {
                for a in subdirs(base) {
                    if browsers.contains(&a.to_lowercase().as_str()) {
                        continue;
                    }
                    let app = format!(r"{base}\{a}");
                    let mut dirs = vec![app.clone()];
                    dirs.extend(subdirs(&app).into_iter().take(40).map(|s| format!(r"{app}\{s}")));
                    for d in dirs {
                        let chromium = files::exists(&format!(r"{d}\Cache\Cache_Data"))
                            || files::exists(&format!(r"{d}\GPUCache")) && files::exists(&format!(r"{d}\Code Cache"));
                        if chromium {
                            chromium_profile(&d, &mut v);
                        }
                    }
                }
            }
            // Previews that Premiere and After Effects make again when a project needs them.
            v.extend(["Media Cache Files", "Peak Files"].map(|d| t(format!(r"{roaming}\Adobe\Common\{d}"), 14)));
            let teams = format!(r"{local}\Packages\MSTeams_8wekyb3d8bbwe\LocalCache\Microsoft\MSTeams\EBWebView");
            for p in subdirs(&teams) {
                if p == "Default" || p.starts_with("WV2Profile") {
                    chromium_profile(&format!(r"{teams}\{p}"), &mut v);
                }
            }
        }
        "shader" => {
            let low = files::local_low();
            v.extend(
                [
                    format!(r"{local}\D3DSCache"),
                    format!(r"{local}\NVIDIA\DXCache"),
                    format!(r"{local}\NVIDIA\GLCache"),
                    format!(r"{low}\NVIDIA\PerDriverVersion\DXCache"),
                    format!(r"{local}\AMD\DxCache"),
                    format!(r"{local}\AMD\DxcCache"),
                    format!(r"{local}\AMD\GLCache"),
                    format!(r"{low}\Intel\ShaderCache"),
                ]
                .map(|d| t(d, 14)),
            );
        }
        "reports" => {
            v.push(t(format!(r"{local}\CrashDumps"), 1));
            v.push(t(format!(r"{local}\Microsoft\Windows\WER\ReportArchive"), 1));
            v.push(t(format!(r"{local}\Microsoft\Windows\WER\ReportQueue"), 1));
        }
        "dev" => {
            let home = files::home();
            v.extend(
                [
                    format!(r"{local}\npm-cache\_cacache"),
                    format!(r"{roaming}\npm-cache\_cacache"),
                    format!(r"{local}\pip\cache"),
                    format!(r"{local}\Yarn\Cache"),
                    format!(r"{local}\uv\cache"),
                    format!(r"{local}\NuGet\v3-cache"),
                    format!(r"{local}\go-build"),
                    format!(r"{home}\.gradle\caches"),
                    format!(r"{home}\.cargo\registry\cache"),
                ]
                .map(|d| t(d, 0)),
            );
        }
        "windows" => {
            let w = env("SystemRoot");
            let pd = files::program_data();
            v.extend([
                t(format!(r"{w}\Temp"), 1),
                t(format!(r"{w}\Logs\CBS"), 14),
                t(format!(r"{w}\LiveKernelReports"), 7),
                t(format!(r"{w}\Minidump"), 7),
                t(format!(r"{pd}\Microsoft\Windows\WER\ReportArchive"), 1),
                t(format!(r"{pd}\Microsoft\Windows\WER\ReportQueue"), 1),
            ]);
        }
        "update" => {
            let w = env("SystemRoot");
            v.extend([
                t(format!(r"{w}\SoftwareDistribution\Download"), 10),
                t(format!(r"{w}\ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache"), 3),
            ]);
        }
        _ => {}
    }
    v.retain(|x| files::exists(&x.dir));
    v
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub bytes: u64,
    pub files: u64,
}

fn is_old(i: &Item, before: i64) -> bool {
    i.modified.max(i.created) < before
}

fn weigh(dir: &str, before: i64, sum: &mut Tally, depth: u32) {
    if depth > 60 {
        return;
    }
    let mut subs = Vec::new();
    each(dir, |i| {
        if i.is_link() || i.is_online() {
        } else if i.is_dir() {
            subs.push(i.name);
        } else if is_old(&i, before) {
            sum.bytes += i.size;
            sum.files += 1;
        }
    });
    for s in subs {
        weigh(&format!(r"{dir}\{s}"), before, sum, depth + 1);
    }
}

/// How much a kind of junk would give back.
pub fn measure(id: &str) -> Tally {
    if id == "recycle" {
        let (files, bytes) = recycle::info();
        return Tally { bytes, files };
    }
    let mut sum = Tally::default();
    for x in targets(id) {
        weigh(&x.dir, now() - x.min_age, &mut sum, 0);
    }
    sum
}

/// Holds a folder open so it cannot be swapped for a link while we work inside it.
fn pin(dir: &str) -> Option<Handle> {
    // SAFETY: handle is owned; the info struct matches the requested class.
    unsafe {
        let h = Handle::ok(CreateFileW(
            W::new(&long(dir)).p(),
            FILE_LIST_DIRECTORY.0 | FILE_READ_ATTRIBUTES.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            None,
        ))?;
        let mut a = FILE_ATTRIBUTE_TAG_INFO::default();
        GetFileInformationByHandleEx(h.0, FileAttributeTagInfo, &mut a as *mut _ as *mut _, size_of_val(&a) as u32).ok()?;
        let plain = a.FileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0 && a.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0;
        plain.then_some(h)
    }
}

fn purge(dir: &str, before: i64, sum: &mut Tally, depth: u32) {
    if depth > 60 {
        return;
    }
    let Some(_held) = pin(dir) else { return };
    let mut subs = Vec::new();
    let mut old = Vec::new();
    each(dir, |i| {
        if i.is_link() || i.is_online() {
        } else if i.is_dir() {
            subs.push(i);
        } else if is_old(&i, before) {
            old.push(i);
        }
    });
    for i in old {
        let p = W::new(&long(&format!(r"{dir}\{}", i.name)));
        // SAFETY: valid string pointer. Files in use simply fail.
        unsafe {
            if i.attrs & FILE_ATTRIBUTE_READONLY.0 != 0 {
                let _ = SetFileAttributesW(p.p(), FILE_ATTRIBUTE_NORMAL);
            }
            if DeleteFileW(p.p()).is_ok() {
                sum.bytes += i.size;
                sum.files += 1;
            }
        }
    }
    for s in subs {
        let sub = format!(r"{dir}\{}", s.name);
        purge(&sub, before, sum, depth + 1);
        // A folder made moments ago may be waiting for its files; leave it.
        if is_old(&s, before) {
            // SAFETY: valid string pointer. Only succeeds once the folder is empty.
            unsafe {
                let _ = RemoveDirectoryW(W::new(&long(&sub)).p());
            }
        }
    }
}

pub fn purge_targets(list: &[Target]) -> Tally {
    let mut sum = Tally::default();
    for x in list {
        purge(&x.dir, now() - x.min_age, &mut sum, 0);
    }
    sum
}

/// Removes one kind of junk and reports what was really freed.
pub fn clean(id: &str) -> Tally {
    if id == "recycle" {
        let (files, bytes) = recycle::info();
        return if files > 0 && recycle::empty() { Tally { bytes, files } } else { Tally::default() };
    }
    purge_targets(&targets(id))
}
