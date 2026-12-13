//! Compile the actual production WebView2 host, command boundary and download
//! manager with real Windows, WRY, Tauri and opener types. No account is started.
//! This checks API compatibility; it does not replace a Windows runtime test.
#![allow(dead_code)]

#[cfg(not(target_os = "windows"))]
compile_error!("Use cargo check --target x86_64-pc-windows-msvc (or run on Windows).");

#[cfg(target_os = "windows")]
pub mod modules;
#[cfg(target_os = "windows")]
pub mod models;
#[cfg(target_os = "windows")]
#[path = "../../../src-tauri/src/commands/ai_browser_embedded.rs"]
pub mod commands;
