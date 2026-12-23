//! DNMINH Care: keeps a Windows laptop light and tidy.

pub mod core;
#[cfg(windows)]
pub mod sys;
#[cfg(windows)]
pub mod ui;
