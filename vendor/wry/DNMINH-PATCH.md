# WRY 0.54.4 — child webview lifetime fix

## Provenance and license

This directory contains the runtime source of the published `wry` crate version
`0.54.4`, distributed by the Tauri Programme within The Commons Conservancy.
Upstream: <https://github.com/tauri-apps/wry>.

The original crates.io archive SHA-256 is:

```text
e5a8135d8676225e5744de000d4dff5a082501bf7db6a1c1495034f8c314edbc
```

The archive was verified against the pre-patch root and native-smoke Cargo.lock
checksums. Its published VCS metadata names commit
`0b1e2befc0e813c28a2b1094170cfd8f185875d2` and reports `dirty: true`; the archive
checksum above, rather than an assumption of a clean Git checkout, identifies
the exact reviewed source.

The upstream dual license **Apache-2.0 OR MIT** is unchanged. `LICENSE-APACHE`,
`LICENSE-MIT`, `LICENSE.spdx`, source copyright notices, and `Cargo.toml.orig`
are retained. The surrounding application's license does not replace these
third-party licenses.

Only published library sources, the build script, manifests, README, security
guidance, formatting configuration and licenses are included. Registry/cache
metadata, the development lockfile, release tooling and example programs/assets
(including a precompiled example WebAssembly binary) are omitted. The normalized
`Cargo.toml` omits their `[[example]]` declarations. All library code, public APIs,
features and embedded upstream unit tests are retained.

## Bug and minimal patch

On Windows, `InnerWebView::init_webview` installs `parent_subclass_proc` only for
webviews built with `is_child == false`. That subclass routes the containing
window's resize/focus events to its main webview.

Upstream `InnerWebView::drop` nevertheless called `dettach_parent_subclass` for
every webview, including children which never installed it. A child created by
`build_as_child` shares the parent HWND with the Tauri shell. Releasing that
child could remove the shell's resize/focus hook.

`src/webview2/mod.rs` now detaches the parent subclass only when
`!self.is_child`. Every controller is still closed; child container HWNDs are
still destroyed. The existing non-child cleanup and all other platforms are
unchanged. The conditional matches the existing attach and reparent rules.

Both the application workspace and `tests/ai-browser-native` resolve WRY to
this directory through `[patch.crates-io]`, so their controllers exercise the
same lifetime implementation. This is not an upstream version upgrade.

## Regression verification

The Windows native smoke harness should create a full parent WRY shell, create
and release an embedded child, then resize the native parent and assert that
the shell webview resizes and remains functional. A child-only fixture cannot
detect this bug because no main-parent subclass exists in that setup.

Actual run results belong in the build's validation report; this file records
the source-level fix and does not claim a Windows execution on Linux.

When updating WRY, compare the upstream Drop/attach/reparent implementations,
retain the regression test, and remove this patch once the selected upstream
version includes an equivalent fix.
