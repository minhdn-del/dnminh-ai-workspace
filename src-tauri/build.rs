#[cfg(target_os = "macos")]
use swift_rs::SwiftLinker;

use std::path::PathBuf;
mod build_frontend;

#[cfg(target_os = "macos")]
fn link_macos_swift_runtime_rpaths() {
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}

#[cfg(target_os = "macos")]
fn link_swift_package_products(package_name: &str) {
    // Use the same DEBUG value as swift-rs when choosing SwiftPM configuration.
    let configuration = if std::env::var("DEBUG").ok().as_deref() == Some("true") {
        "Debug"
    } else {
        "Release"
    };
    let products_dir = PathBuf::from(
        std::env::var("OUT_DIR").expect("OUT_DIR is required for Swift package linking"),
    )
    .join("swift-rs")
    .join(package_name)
    .join("out/Products")
    .join(configuration);
    // Xcode 27 / Swift 6.4 writes here. Keep swift-rs's original search path
    // as well, since older SwiftPM versions still use the target triple path.
    println!("cargo:rustc-link-search=native={}", products_dir.display());
}

/// Label recorded when neither CI nor a git checkout can name the commit.
const UNKNOWN_SOURCE_COMMIT: &str = "khong-ro";

/// Choose the commit recorded in the binary: CI's GITHUB_SHA first, then the
/// local checkout, then a fixed label. Keep in step with pickSourceCommit in
/// scripts/source-commit.ts, which stamps the frontend the same way.
fn pick_commit(github_sha: Option<&str>, git: Option<&str>) -> String {
    [github_sha, git]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|value| value.len() >= 7 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .map(|value| value[..7].to_ascii_lowercase())
        .unwrap_or_else(|| UNKNOWN_SOURCE_COMMIT.to_string())
}

/// Run git in the package directory. Any failure (git not installed, not a
/// checkout, refused ownership) yields None instead of failing the build.
fn git_output(arguments: &[&str]) -> Option<String> {
    let output = std::process::Command::new("git")
        .args(arguments)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let text = text.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

fn emit_source_commit() {
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
    // In an ordinary clone these are ../.git/HEAD and ../.git/logs/HEAD; the
    // reflog also changes on a commit, which leaves HEAD itself untouched. A
    // linked worktree keeps both elsewhere, and Cargo reruns this script on
    // every build when a watched path is missing, so ask git where they are
    // and skip the ones that do not exist.
    for name in ["HEAD", "logs/HEAD"] {
        if let Some(path) = git_output(&["rev-parse", "--git-path", name]) {
            if std::path::Path::new(&path).is_file() {
                println!("cargo:rerun-if-changed={path}");
            }
        }
    }
    let github_sha = std::env::var("GITHUB_SHA").ok();
    let git = git_output(&["rev-parse", "--short=7", "HEAD"]);
    println!(
        "cargo:rustc-env=DNMINH_SOURCE_COMMIT={}",
        pick_commit(github_sha.as_deref(), git.as_deref())
    );
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // Build-script cfg describes the host, not the binary being linked. Reserve
    // 8 MiB for the Windows MSVC host application even when cross-compiling.
    // Scope the flag to the application binary, not the library or sidecars.
    let target = std::env::var("TARGET").expect("TARGET is required");
    if target.ends_with("-windows-msvc") {
        println!("cargo:rustc-link-arg-bin=cockpit-tools=/STACK:8388608");
    }
    build_frontend::verify_production_frontend(&target);
    println!("cargo:rustc-env=COCKPIT_RUST_TARGET={target}");
    emit_source_commit();

    // The cfg gate selects the build host. Only link Swift for a macOS target,
    // otherwise macOS-to-Windows builds inherit Darwin-only linker arguments.
    #[cfg(target_os = "macos")]
    if target.ends_with("-apple-darwin") {
        SwiftLinker::new("12.0")
            .with_package("MacosNativeMenuSwift", "native/macos-native-menu")
            .link();
        link_swift_package_products("MacosNativeMenuSwift");
        link_macos_swift_runtime_rpaths();
    }

    tauri_build::build()
}
