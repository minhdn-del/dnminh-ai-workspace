//! Small facts the app remembers between runs.

use crate::core::boot::Boot;
use crate::core::settings::Settings;
use crate::core::store;
use crate::core::watch::{Met, Pressure, Said};
use crate::sys::data_dir;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct State {
    /// Unix seconds of the last scheduled tidy-up.
    pub auto_sorted: i64,
    /// The "still running here" note was shown once.
    pub welcomed: bool,
    /// Outer window rectangle in pixels: left, top, right, bottom.
    pub window: Option<[i32; 4]>,
    pub maximized: bool,
    /// Day number and bytes handed back automatically on that day.
    pub freed_day: i64,
    pub freed: u64,
    /// What notifications were about, and when.
    pub said: Said,
    /// Startup entries met so far; None before the first look.
    pub met: Option<Met>,
    /// What apps cost the last time Windows started.
    pub boot: Boot,
    /// How often memory ran short.
    pub pressure: Pressure,
}

fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}
fn state_path() -> PathBuf {
    data_dir().join("state.json")
}

pub fn load_settings() -> Settings {
    store::load_json::<Settings>(&settings_path()).sane()
}
/// The settings as they are on disk, read without ever touching the file.
pub fn peek_settings() -> Settings {
    std::fs::read(settings_path()).ok().and_then(|d| serde_json::from_slice::<Settings>(&d).ok()).unwrap_or_default().sane()
}
pub fn save_settings(s: &Settings) {
    let _ = store::save_json(&settings_path(), s);
}
pub fn load() -> State {
    store::load_json(&state_path())
}
/// Reads, changes and writes in one go; the monitor and the window both keep facts here.
pub fn update(f: impl FnOnce(&mut State)) {
    use std::sync::Mutex;
    static ONE: Mutex<()> = Mutex::new(());
    let _held = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = load();
    let before = s.clone();
    f(&mut s);
    if s != before {
        let _ = store::save_json(&state_path(), &s);
    }
}
