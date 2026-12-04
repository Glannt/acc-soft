# ADR-001 — Desktop framework: Tauri 2

- **Status:** Accepted (baseline; project owner directed implementation per `plan.md` on 2026-12-04)
- **Date:** 2026-12-04
- **Deciders:** Project owner
- **Related:** `plan.md` §3, `tasks.md` FOUND-004

## Context

The MVP is an offline, single-machine desktop application for accountants. It must be lightweight, work without a server, and package for Windows first.

## Options considered

1. Tauri 2
2. Electron
3. Native WinUI/WPF

## Decision

Use Tauri 2 for the desktop shell. Rust owns data/file work; the webview only presents UI.

## Consequences

- Small installer and low idle memory compared with Electron.
- Requires Rust toolchain and platform webview (WebView2 on Windows).
- Tauri plugin permissions must be reviewed before adding filesystem/shell/network capabilities.
- UI must not perform financial calculations; it calls the Rust core.
