//! Installed programs, how big they are and when they were last used.

use super::reg::{Key, HKCU, HKLM};
use super::{disk, files, startup, usage::Usage};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::System::Registry::HKEY;

#[derive(Clone, Debug, Default)]
pub struct App {
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub bytes: u64,
    /// Unix seconds, 0 when unknown.
    pub installed: i64,
    pub last_used: Option<i64>,
    /// File to take the icon from.
    pub icon: String,
    pub dir: String,
    pub uninstall: String,
    /// Full package name for Store apps.
    pub package: String,
    /// Drivers, runtimes and other parts nobody opens by hand.
    pub component: bool,
}

const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const UNINSTALL32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

fn is_component(name: &str) -> bool {
    let n = name.to_lowercase();
    [
        "redistributable",
        "runtime",
        "webview2",
        "driver",
        "sdk",
        ".net",
        "directx",
        "vulkan",
        "framework",
        "bonjour",
        "language pack",
        "update helper",
        "health tool",
        "physx",
        "chipset",
        "codec",
        "openal",
        "certificate",
        "maintenance service",
        "host for windows",
        "wsl",
        "windows subsystem",
        "extension",
    ]
    .iter()
    .any(|w| n.contains(w))
}

/// "20260214" -> Unix seconds.
fn parse_date(s: &str) -> i64 {
    if s.len() != 8 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return 0;
    }
    let n = |r: std::ops::Range<usize>| s[r].parse::<i64>().unwrap_or(0);
    let (y, m, d) = (n(0..4), n(4..6), n(6..8));
    if !(1995..2100).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return 0;
    }
    // Days from civil date (Howard Hinnant).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146_097 + doe - 719_468) * 86_400
}

fn from_key(root: HKEY, base: &str, out: &mut Vec<App>) {
    let Some(list) = Key::read(root, base) else { return };
    for id in list.subkeys() {
        let Some(k) = list.sub(&id) else { continue };
        let s = |n: &str| k.string(n).unwrap_or_default().trim().to_owned();
        let name = s("DisplayName");
        let uninstall = s("UninstallString");
        let hidden = k.dword("SystemComponent") == Some(1) || k.string("ParentKeyName").is_some_and(|p| !p.is_empty());
        let patch = matches!(s("ReleaseType").as_str(), "Update" | "Hotfix" | "Security Update");
        if name.is_empty() || uninstall.is_empty() || hidden || patch || k.dword("NoRemove") == Some(1) {
            continue;
        }
        let icon = {
            let i = s("DisplayIcon");
            let i = i.trim_matches('"');
            // "C:\x\app.exe,0"
            match i.rfind(',') {
                Some(c) if i[c + 1..].trim().trim_start_matches('-').bytes().all(|b| b.is_ascii_digit()) => {
                    i[..c].trim_matches('"').to_owned()
                }
                _ => i.to_owned(),
            }
        };
        let mut dir = s("InstallLocation").trim_matches('"').trim_end_matches('\\').to_owned();
        if dir.len() < 4 {
            let from = if icon.to_lowercase().ends_with(".exe") { icon.clone() } else { startup::exe_of(&uninstall) };
            let low = from.to_lowercase();
            dir = if low.contains(r"\windows\") || low.contains("msiexec") || low.contains("package cache") {
                String::new()
            } else {
                from.rsplit_once('\\').map(|x| x.0.to_owned()).filter(|d| d.len() > 3).unwrap_or_default()
            };
        }
        out.push(App {
            component: is_component(&name),
            publisher: s("Publisher"),
            version: s("DisplayVersion"),
            bytes: k.dword("EstimatedSize").unwrap_or(0) as u64 * 1024,
            installed: parse_date(&s("InstallDate")),
            last_used: None,
            package: String::new(),
            name,
            icon,
            dir,
            uninstall,
        });
    }
}

fn from_store(out: &mut Vec<App>) {
    for (family, name, dir, full) in startup::packages() {
        let low = full.to_lowercase();
        // Frameworks, language packs and parts of Windows are not apps to remove.
        let system = dir.to_lowercase().starts_with(&super::windir())
            || low.contains("_neutral_~_")
            || [
                "microsoft.net.",
                "vclibs",
                "ui.xaml",
                "windowsappruntime",
                "microsoft.windowsstore",
                "desktopappinstaller",
                "sechealthui",
                "webexperience",
                "languageexperiencepack",
                "storepurchaseapp",
                "winget",
                "microsoft.services.store",
                "microsoftwindows.",
                "microsoft.windows.",
                "videoextension",
                "imageextension",
                "mediaextension",
                "startexperiences",
                "applicationcompatibility",
            ]
            .iter()
            .any(|w| low.contains(w));
        if system || dir.is_empty() {
            continue;
        }
        out.push(App { name, icon: format!("pkg:{family}"), dir, package: full, ..Default::default() });
    }
}

fn low_dir(d: &str) -> String {
    format!("{}\\", d.to_lowercase().trim_end_matches('\\'))
}

/// Fills in sizes Windows does not know. Programs rarely change size, so the figures are kept.
fn measure_unknown(v: &mut [App]) {
    static KNOWN: Mutex<Option<(Instant, HashMap<String, u64>)>> = Mutex::new(None);
    let mut kept = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    kept.take_if(|k| k.0.elapsed() > Duration::from_secs(12 * 3600));
    let known = &mut kept.get_or_insert_with(|| (Instant::now(), HashMap::new())).1;
    let wants = |a: &App| a.bytes == 0 && a.dir.len() > 3 && !a.component;
    let mut dirs: Vec<String> = v.iter().filter(|a| wants(a)).map(|a| low_dir(&a.dir)).filter(|d| !known.contains_key(d)).collect();
    dirs.sort_unstable();
    dirs.dedup();
    let bytes = disk::sizes_of(dirs.clone());
    known.extend(dirs.into_iter().zip(bytes));
    for a in v.iter_mut().filter(|a| wants(a)) {
        a.bytes = known.get(&low_dir(&a.dir)).copied().unwrap_or(0);
    }
}

/// Lists programs. Sizes that Windows does not know are measured, which can take a few seconds.
pub fn list(usage: &Usage, measure: bool) -> Vec<App> {
    let mut v = Vec::new();
    for (root, base) in [(HKLM, UNINSTALL), (HKLM, UNINSTALL32), (HKCU, UNINSTALL)] {
        from_key(root, base, &mut v);
    }
    let classic: Vec<String> = v.iter().map(|a| a.name.to_lowercase()).collect();
    from_store(&mut v);
    v.retain(|a| a.package.is_empty() || !classic.contains(&a.name.to_lowercase()));
    v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| b.bytes.cmp(&a.bytes)));
    v.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name) && a.version == b.version);
    v.retain(|a| a.name != "DNMINH Care");

    // Windows' own launch history plus ours.
    let mut runs: HashMap<String, i64> = super::usage::explorer_history();
    for (k, s) in &usage.apps {
        let e = runs.entry(k.clone()).or_insert(0);
        *e = (*e).max(s.last);
    }
    if measure {
        measure_unknown(&mut v);
    }
    for a in &mut v {
        a.last_used = if a.package.is_empty() {
            let dir = (a.dir.len() > 3).then(|| low_dir(&a.dir));
            runs.iter().filter(|(p, _)| dir.as_ref().is_some_and(|d| p.starts_with(d.as_str()))).map(|x| *x.1).max()
        } else {
            let family = a.icon.trim_start_matches("pkg:").to_lowercase();
            runs.iter().filter(|(p, _)| p.starts_with(&family)).map(|x| *x.1).max()
        };
    }
    v
}

/// Starts the program's own uninstaller, or removes a Store app after Windows asks.
pub fn uninstall(a: &App) -> bool {
    if !a.package.is_empty() {
        return files::open("ms-settings:appsfeatures");
    }
    let exe = startup::exe_of(&a.uninstall);
    let rest = a.uninstall.trim().trim_start_matches('"');
    let args = rest.get(exe.len()..).unwrap_or("").trim_start_matches('"').trim();
    // MSI entries often say /I (modify); /X removes.
    let args = if exe.to_lowercase().ends_with("msiexec.exe") || exe.eq_ignore_ascii_case("msiexec") {
        args.replace("/I{", "/X{").replace("/i{", "/X{")
    } else {
        args.to_owned()
    };
    super::elevate::start(&exe, &args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(parse_date("19700101"), 0);
        assert_eq!(parse_date("20000101"), 946_684_800);
        assert_eq!(parse_date("20260214"), 1_771_027_200);
        assert_eq!(parse_date("2026021"), 0);
        assert_eq!(parse_date("20261350"), 0);
    }

    #[test]
    fn components_are_recognised() {
        assert!(is_component("Microsoft Visual C++ 2015-2022 Redistributable (x64)"));
        assert!(!is_component("Zalo 24.9.1"));
    }
}
