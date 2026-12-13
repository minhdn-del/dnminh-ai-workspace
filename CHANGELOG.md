# DNMINH AI Workspace changelog

English · [简体中文](CHANGELOG.zh-CN.md)

## [Unreleased]

## [1.1.1] - 2026-12-14

### Fixed

- Protect active Codex Desktop and CLI work during account changes: cancellable wait for a confirmed idle profile, bounded probes, a final pre-stop recheck, and refusal on unknown activity. Observe both runtime types sharing the same profile. This is not live transfer of an active turn between accounts.
- Allow approved ChatGPT attachment/blob redirects to reach native download handling and display the actual attachment origin.
- Add a bounded Downloads panel with native progress, actual save paths, folder reveal, cancel/resume and clear-history actions. Keep native Save As and collision handling; prevent releasing a profile with a retained download.

### Performance

- Apply WebView2 low-memory targets to hidden profiles and restore Normal on display, preserving scripts, network and renderer state.
- LightSession 2 tracks changed turns, avoids full-history scans during streaming, limits layout work per frame and cleans up across page lifecycle. Preserve DOM, drafts, editing, media and the latest 12 turns.
- Replace fixed refresh polling with one deadline timer. Mount the API dashboard on first visit and pause its background UI reads when hidden. Load Chinese translations on demand.
- Add measured 1,200-turn Chromium regressions and a Windows cross-check using the production browser host and real native dependencies.

See [the detailed optimization report](docs/OPTIMIZATION-1.1.1.md). Real-account Windows compatibility and RAM/FPS still require target-machine acceptance.

## [1.1.0] - 2026-11-30

### Added

- Windows preview: display the real ChatGPT website in a native child WebView2 inside the Workspace window, using isolated persistent profile directories.
- Keep initialized sessions warm during account switches; preserve browser state without unconditional navigation. Release a session only through an explicit user action.
- Embedded navigation, zoom, native download UI, restricted same-profile authentication popups and a clear external Chrome/Edge fallback.
- Per-profile LightSession safe rendering toggle: reversible presentation-only optimization written by DNMINH. This is not the upstream Chrome extension and does not intercept ChatGPT API responses.
- Windows native fixture checks for storage isolation, restart persistence, warm switching, resize, and disabled native bridges; reproducible Windows acceptance and performance procedures.

### Changed

- Match the live DNMINH reference palette at hosonhapkhau.web.app and default new configurations to Vietnamese and a light theme.
- Scope desktop capabilities to trusted shell webviews and keep remote ChatGPT outside Tauri's IPC runtime.
- Compile Windows installers alongside checks, and publish their artifacts only after the checks pass, with source commit metadata, SHA-256, notices and test evidence.
- Exercise the installed release itself in Windows CI: two synthetic profiles, warm switches, modal round trips, release/reopen, normal application exit and uninstall. Include the process measurement script with the installer artifact.

### Fixed

- Dispatch cold WebView2 and authentication-popup construction outside Tao's active event callback so the native message pump can service warm switches and shell actions.
- Keep warm switches out of the cold-creation queue while excluding profiles with a pending release; cancel queued construction when its shell is destroyed.
- Retry a failed warm activation by showing the existing page, preserving its draft without an unnecessary reload.
- Reconcile native viewport bounds after a pending activation so sidebar or window changes cannot leave stale geometry.
- Hide the native ChatGPT surface while the application's close confirmation is open, and restore the same session when the dialog is canceled.
- Invalidate the native display state immediately on Ctrl+K so closing the command palette before the next animation frame cannot leave ChatGPT hidden.

This is a preview build pending real-account Windows acceptance. CI fixtures do not establish ChatGPT authentication compatibility, voice support or performance parity with Chrome.

## [1.0.0] - 2026-11-30

### Added

- AI Browser manages dedicated Chrome and Edge profiles for ChatGPT on Windows, with profile names, colors, pinned links, and archive/restore.
- Existing profile windows can be reused when ownership is verified; ChatGPT connects directly through the browser.
- Independent DNMINH AI Workspace installer identity, local browser data, and Windows CI packaging.

### Changed

- Updates are manual while Windows installers remain unsigned. Download builds from the DNMINH AI Workspace repository.
- Register only the product-owned `dnminh-ai-workspace` import protocol. ZCode OAuth retains its embedded callback handling and manual callback input.
- Preserve the inherited AI providers, Codex and GitHub sign-in features. Google OAuth clients for inherited modules are deployment configuration.

The inherited Cockpit Tools history is preserved in [the upstream changelog](docs/upstream/CHANGELOG.md). Native Windows account/session compatibility and performance require testing on the target machine.
