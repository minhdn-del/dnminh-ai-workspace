# AI Browser source tests

This small crate references the actual production models, profile registry,
atomic writer, launcher and Windows window-ownership implementation. It permits
storage and argument tests without compiling the desktop GUI dependency graph.
Only logging and desktop permission-error formatting are replaced by no-op shims.

Run from the repository root:

```sh
cargo test --locked --manifest-path tests/ai-browser-core/Cargo.toml
```

Check Windows API signatures from another platform without a linker:

```sh
rustup target add x86_64-pc-windows-msvc
cargo check --locked --tests --target x86_64-pc-windows-msvc --manifest-path tests/ai-browser-core/Cargo.toml
```

These tests do not establish ChatGPT login, browser-window handoff, or performance
on a real Windows desktop. Complete the manual acceptance steps in
`docs/AI_BROWSER_DESIGN.md` before claiming those behaviors are verified.
