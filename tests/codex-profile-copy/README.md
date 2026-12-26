# Codex profile copy regression tests

This standalone Rust test crate compiles the host `codex_profile_copy.rs` directly. It covers SQLite WAL snapshots, session paths and local project mapping, paginated history and index boundaries, source protection, overlapping targets and retry after a cancel.

Run it from the repository root:

```powershell
cargo test --manifest-path tests/codex-profile-copy/Cargo.toml --locked --lib
```

Windows path spelling is covered by its own conditional tests. The host creation flow, registry-lock concurrency and cancellation are covered by `codex_instance_profile_copy_tests.rs`. The tests only touch isolated temporary fixtures and never start a client or drive the UI.
