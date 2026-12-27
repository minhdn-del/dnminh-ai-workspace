//! Runs only when this file changes. The interface, the checkout and the app's version
//! are the business of src-tauri/build.rs; watching any of them here would compile the
//! whole core again for a change that never touches it.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let target = std::env::var("TARGET").expect("TARGET is required");
    println!("cargo:rustc-env=COCKPIT_RUST_TARGET={target}");
}
