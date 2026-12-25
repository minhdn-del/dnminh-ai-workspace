//! A stand-in for Lụa Dock, for the tests only. It answers the Dock's command line the way the
//! real program does and keeps what it "is doing" in a small text file beside itself, so a test
//! can set a scene and look at what the app asked for. It never shows a window.
//!
//! `--state <file>`, `--set <name> <value>`, `--panel`, `--exit`, and no words at all to "start".
//! Beside it: `gia.txt` holds the state, `cham.txt` a number of milliseconds to dawdle before
//! answering, `song.txt` a number of milliseconds a started Dock stays alive.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

const NAMES: [(&str, i32, i32); 5] =
    [("kinh-start", 0, 1), ("o-cpu-ram", 0, 1), ("tong-kinh", 0, 7), ("do-dam-kinh", 10, 99), ("tu-lan", 0, 1)];

fn beside(name: &str) -> PathBuf {
    std::env::current_exe().unwrap().parent().unwrap().join(name)
}

fn load() -> BTreeMap<String, String> {
    let mut m: BTreeMap<String, String> = [
        ("chay", "1"),
        ("kinh-start", "1"),
        ("tinh-trang", "dang-bat"),
        ("o-cpu-ram", "1"),
        ("tong-kinh", "0"),
        ("do-dam-kinh", "62"),
        ("tu-lan", "0"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    for line in std::fs::read_to_string(beside("gia.txt")).unwrap_or_default().lines() {
        if let Some((k, v)) = line.split_once('=') {
            m.insert(k.trim().to_owned(), v.trim().to_owned());
        }
    }
    m
}

fn save(m: &BTreeMap<String, String>) {
    let text: String = m.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
    std::fs::write(beside("gia.txt"), text).unwrap();
}

fn pause(file: &str) {
    if let Some(ms) = std::fs::read_to_string(beside(file)).ok().and_then(|t| t.trim().parse::<u64>().ok()) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

fn note(file: &str, text: &str) {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(beside(file)).unwrap();
    writeln!(f, "{text}").unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let word = |i: usize| args.get(i).map(String::as_str);
    let mut m = load();
    let running = m["chay"] == "1";
    let code = match word(0) {
        Some("--state") => {
            pause("cham.txt");
            let Some(out) = word(1) else { std::process::exit(2) };
            let json = format!(
                "{{\"phien_ban\":\"1.5.0\",\"dang_chay\":{},\"kinh_start\":{},\"kinh_tinh_trang\":\"{}\",\"o_cpu_ram\":{},\"tong_kinh\":{},\"do_dam_kinh\":{},\"tu_lan\":{},\"ram_mb\":{}}}\n",
                running,
                m["kinh-start"],
                m["tinh-trang"],
                m["o-cpu-ram"],
                m["tong-kinh"],
                m["do-dam-kinh"],
                m["tu-lan"],
                if running { "38.4" } else { "0.0" }
            );
            match std::fs::write(Path::new(out), json) {
                Err(_) => 1,
                Ok(()) if running => 0,
                Ok(()) => 3,
            }
        }
        Some("--set") => {
            pause("cham.txt");
            let ok = match (word(1), word(2).and_then(|v| v.trim().parse::<i32>().ok())) {
                (Some(name), Some(value)) => NAMES.iter().find(|n| n.0 == name && (n.1..=n.2).contains(&value)).map(|n| (n.0, value)),
                _ => None,
            };
            match ok {
                None => 2,
                Some(_) if !running => 3,
                Some((name, value)) => {
                    m.insert(name.to_owned(), value.to_string());
                    if name == "kinh-start" {
                        m.insert("tinh-trang".to_owned(), if value == 1 { "dang-bat" } else { "da-tat" }.to_owned());
                    }
                    save(&m);
                    note("lenh.txt", &format!("{name} {value}"));
                    0
                }
            }
        }
        Some("--panel") if running => {
            note("lenh.txt", "panel");
            0
        }
        Some("--panel") => 3,
        Some("--exit") => {
            m.insert("chay".to_owned(), "0".to_owned());
            save(&m);
            note("lenh.txt", "exit");
            0
        }
        // Started the way a user or the sign-in task starts it.
        None | Some("--auto") => {
            m.insert("chay".to_owned(), "1".to_owned());
            save(&m);
            note("lenh.txt", "start");
            pause("song.txt");
            0
        }
        Some(_) => 2,
    };
    std::process::exit(code);
}
