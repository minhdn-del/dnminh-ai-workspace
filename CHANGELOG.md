# DNMINH AI Workspace changelog

English · [简体中文](CHANGELOG.zh-CN.md)

## [Unreleased]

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
