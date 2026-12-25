//! What apps cost while Windows starts, measured on this machine.

use serde::{Deserialize, Serialize};

/// How long after the desktop comes up apps are watched, in seconds.
pub const WATCH: i64 = 180;

/// One app's share of a startup.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cost {
    /// Its program, lower case.
    pub path: String,
    /// Processor time in milliseconds.
    pub cpu: u32,
    /// Bytes read and written.
    pub io: u64,
}

/// The last startup that was watched.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Boot {
    /// Unix seconds; 0 when none was watched yet.
    pub at: i64,
    pub costs: Vec<Cost>,
}

/// Folders that hold many unrelated programs: sharing one says nothing.
const SHARED: &[&str] = &[
    "windows",
    "system32",
    "syswow64",
    "program files",
    "program files (x86)",
    "common files",
    "programdata",
    "appdata",
    "local",
    "locallow",
    "roaming",
    "programs",
    "microsoft",
    "windowsapps",
    "bin",
    "users",
    "desktop",
    "downloads",
    "temp",
];

impl Boot {
    /// Keeps what is worth remembering, the dearest first.
    pub fn new(at: i64, mut costs: Vec<Cost>) -> Boot {
        costs.retain(|c| c.cpu >= 100 || c.io >= 16 << 20);
        costs.sort_by(|a, b| b.cpu.cmp(&a.cpu).then_with(|| a.path.cmp(&b.path)));
        costs.truncate(48);
        Boot { at, costs }
    }

    /// Processor milliseconds and bytes moved by the app that a startup entry runs.
    pub fn cost(&self, program: &str) -> Option<(u32, u64)> {
        let p = program.to_lowercase();
        if let Some(c) = self.costs.iter().find(|c| c.path == p) {
            return Some((c.cpu, c.io));
        }
        // A launcher that hands over to the real program in a folder below, as Discord and Teams do.
        let (dir, _) = p.rsplit_once('\\')?;
        let (_, last) = dir.rsplit_once('\\')?;
        if SHARED.contains(&last) || dir.matches('\\').count() < 2 {
            return None;
        }
        let under = format!("{dir}\\");
        let mut sum = None;
        for c in self.costs.iter().filter(|c| c.path.starts_with(&under)) {
            let s = sum.get_or_insert((0u32, 0u64));
            *s = (s.0.saturating_add(c.cpu), s.1 + c.io);
        }
        sum
    }
}

/// Enough to feel while the machine starts.
pub fn is_heavy(cpu: u32, io: u64) -> bool {
    cpu >= 3_000 || io >= 500 << 20
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(path: &str, cpu: u32, io: u64) -> Cost {
        Cost { path: path.into(), cpu, io }
    }

    #[test]
    fn keeps_what_matters_dearest_first() {
        let b = Boot::new(9, vec![c(r"c:\a\small.exe", 40, 1 << 20), c(r"c:\a\reader.exe", 20, 64 << 20), c(r"c:\a\big.exe", 9_000, 0)]);
        assert_eq!(b.costs.iter().map(|c| c.path.as_str()).collect::<Vec<_>>(), [r"c:\a\big.exe", r"c:\a\reader.exe"]);
        assert!(is_heavy(3_200, 0) && is_heavy(10, 600 << 20) && !is_heavy(900, 80 << 20));
    }

    #[test]
    fn an_entry_finds_its_app() {
        let b = Boot::new(
            1,
            vec![
                c(r"c:\program files\zalo\zalo.exe", 6_400, 300 << 20),
                c(r"c:\users\an\appdata\local\discord\app-1.0.9\discord.exe", 5_000, 100 << 20),
                c(r"c:\users\an\appdata\local\programs\other\other.exe", 700, 0),
                c(r"c:\windows\system32\cmd.exe", 300, 0),
            ],
        );
        assert_eq!(b.cost(r"C:\Program Files\Zalo\Zalo.exe"), Some((6_400, 300 << 20)));
        // Started through an updater that has long gone.
        assert_eq!(b.cost(r"C:\Users\An\AppData\Local\Discord\Update.exe"), Some((5_000, 100 << 20)));
        // Neighbours in a folder everyone installs into are strangers.
        assert_eq!(b.cost(r"C:\Users\An\AppData\Local\Programs\setup-helper.exe"), None);
        assert_eq!(b.cost(r"C:\Windows\System32\rundll32.exe"), None);
        assert_eq!(b.cost(r"C:\Tools\thing.exe"), None);
        assert_eq!(Boot::default().cost(r"C:\Program Files\Zalo\Zalo.exe"), None);
    }
}
