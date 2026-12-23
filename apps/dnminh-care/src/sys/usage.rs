//! Remembers when each app was last in front, starting from what Windows already recorded.

use super::files;
use super::reg::{Key, HKCU};
use super::ticks_to_unix;
use crate::core::store;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Last launch per program, from the list Explorer keeps for the Start menu.
/// Keys are lowercase paths or app ids.
pub fn explorer_history() -> HashMap<String, i64> {
    let mut out: HashMap<String, i64> = HashMap::new();
    let base = r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist";
    let Some(root) = Key::read(HKCU, base) else { return out };
    let mut folders: HashMap<String, Option<String>> = HashMap::new();
    for g in root.subkeys() {
        let Some(k) = root.sub(&format!(r"{g}\Count")) else { continue };
        for name in k.names() {
            let Some(when) = k.binary(&name).and_then(|b| last_run(&b)) else { continue };
            let mut p = rot13(&name);
            // Paths start with a known-folder id: {6D809377-...}\Zalo\Zalo.exe
            if let Some(end) = p.strip_prefix('{').and_then(|r| r.find('}')) {
                let id = p[..end + 2].to_owned();
                match folders.entry(id.clone()).or_insert_with(|| files::known_by_guid(&id)) {
                    Some(dir) => p = format!("{dir}{}", &p[id.len()..]),
                    None => continue,
                }
            }
            let e = out.entry(p.to_lowercase()).or_insert(0);
            *e = (*e).max(when);
        }
    }
    out
}

fn last_run(b: &[u8]) -> Option<i64> {
    let t = u64::from_le_bytes(b.get(60..68)?.try_into().ok()?);
    let u = ticks_to_unix(t);
    // Skip empty and nonsense dates.
    (u > 1_000_000_000 && u < super::now() + 86_400).then_some(u)
}

pub fn rot13(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'a'..='z' => (((c as u8 - b'a' + 13) % 26) + b'a') as char,
            'A'..='Z' => (((c as u8 - b'A' + 13) % 26) + b'A') as char,
            _ => c,
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Seen {
    /// Last time in front, Unix seconds.
    pub last: i64,
    /// Minutes in front, fading slowly so old habits weigh less.
    pub minutes: f32,
}

/// Our own record, keyed like `apps::Group::key`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Usage {
    pub apps: HashMap<String, Seen>,
    /// When we started watching.
    pub since: i64,
    #[serde(skip)]
    dirty: bool,
}

fn path() -> PathBuf {
    super::data_dir().join("usage.json")
}

impl Usage {
    pub fn load() -> Usage {
        let mut u: Usage = store::load_json(&path());
        if u.since == 0 {
            u.since = super::now();
            for (k, t) in explorer_history() {
                if k.ends_with(".exe") {
                    u.apps.insert(k, Seen { last: t, minutes: 0.0 });
                }
            }
            u.dirty = true;
        }
        u
    }

    pub fn touch(&mut self, key: &str, seconds: i64, now: i64) {
        let s = self.apps.entry(key.to_owned()).or_default();
        s.last = now;
        s.minutes += seconds.clamp(0, 3600) as f32 / 60.0;
        self.dirty = true;
    }

    pub fn unused(&self, key: &str, now: i64) -> Option<i64> {
        self.apps.get(key).map(|s| (now - s.last).max(0))
    }

    /// Writes when something changed.
    pub fn save(&mut self) {
        if !self.dirty {
            return;
        }
        let old = super::now() - 400 * 86_400;
        self.apps.retain(|_, s| s.last > old);
        self.dirty = store::save_json(&path(), self).is_err();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_names_and_dates() {
        assert_eq!(rot13("Mnyb.rkr"), "Zalo.exe");
        let mut b = vec![0u8; 72];
        let t = (1_760_000_000u64 + 11_644_473_600) * 10_000_000;
        b[60..68].copy_from_slice(&t.to_le_bytes());
        assert_eq!(last_run(&b), Some(1_760_000_000));
        assert_eq!(last_run(&[0u8; 72]), None);
        assert_eq!(last_run(&[0u8; 16]), None);
    }
}
