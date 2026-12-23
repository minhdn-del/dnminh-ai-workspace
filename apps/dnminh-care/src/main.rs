#![cfg_attr(not(test), windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    care::start();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("DNMINH Care only runs on Windows.");
}
