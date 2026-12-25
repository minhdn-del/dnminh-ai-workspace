//! User preferences.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Look {
    Auto,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub look: Look,
    /// Stay in the notification area after the window closes.
    pub stay: bool,
    /// Trim idle apps when memory use passes `ram_limit` percent.
    pub auto_ram: bool,
    pub ram_limit: u8,
    /// None compares all local drives. Both copies must belong to the selected scope.
    pub duplicate_drive: Option<char>,
    /// Run idle background apps on low power.
    pub eco: bool,
    /// Tidy the watched folders once a week. Only moves, never removes.
    pub auto_sort: bool,
    /// Speak up, now and then, about what happens while the window is closed.
    pub notify: bool,
    /// Leave files younger than this many hours alone.
    pub fresh_hours: u32,
    /// Extra folders to organise, besides Downloads and Desktop.
    pub folders: Vec<String>,
    /// App keys the user wants left alone.
    pub keep: Vec<String>,
    /// Paths hidden from the growth list.
    pub ignore_growth: Vec<String>,
    /// Junk categories switched on.
    pub junk_on: Vec<String>,
    /// Junk categories switched off.
    pub junk_off: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            look: Look::Auto,
            stay: true,
            auto_ram: true,
            ram_limit: 80,
            duplicate_drive: None,
            eco: true,
            auto_sort: false,
            notify: true,
            fresh_hours: 24,
            folders: Vec::new(),
            keep: Vec::new(),
            ignore_growth: Vec::new(),
            junk_on: Vec::new(),
            junk_off: Vec::new(),
        }
    }
}

impl Settings {
    /// Repairs values a hand-edited or older file may contain.
    pub fn sane(mut self) -> Self {
        self.ram_limit = self.ram_limit.clamp(50, 95);
        self.fresh_hours = self.fresh_hours.min(24 * 30);
        self
    }

    pub fn is_kept(&self, key: &str) -> bool {
        self.keep.iter().any(|k| k.eq_ignore_ascii_case(key))
    }

    pub fn toggle_keep(&mut self, key: &str) -> bool {
        if self.is_kept(key) {
            self.keep.retain(|k| !k.eq_ignore_ascii_case(key));
            false
        } else {
            self.keep.push(key.to_owned());
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_and_missing_fields_are_fine() {
        let s: Settings = serde_json::from_str(r#"{"auto_ram":false,"future":1,"ram_limit":255}"#).unwrap();
        let s = s.sane();
        assert!(!s.auto_ram);
        assert!(s.stay);
        assert_eq!(s.ram_limit, 95);
    }

    #[test]
    fn keep_list_toggles_without_case() {
        let mut s = Settings::default();
        assert!(s.toggle_keep("Zalo"));
        assert!(s.is_kept("zalo"));
        assert!(!s.toggle_keep("ZALO"));
        assert!(s.keep.is_empty());
    }
}
