# Windows download API compatibility

This crate includes the actual production embedded browser host, command
boundary, native dispatcher, download manager, profile storage and policy
sources, using real WebView2, WRY, Tauri and opener dependencies. Only unrelated
diagnostic text formatting is stubbed. It does not simulate any COM interface,
native scheduling, download operation or file-opening API.

```sh
cargo check --locked --manifest-path tests/ai-browser-downloads-native/Cargo.toml --target x86_64-pc-windows-msvc
```

It can cross-check types from Linux after installing that Rust target. A
successful check is **not** evidence of a completed file transfer on Windows.
Runtime acceptance must still cover ChatGPT blob/signed downloads, redirected
Downloads folders, duplicate filenames, Save As cancellation, interrupted
downloads/resume, actual Explorer reveal and switching profiles during transfer.
