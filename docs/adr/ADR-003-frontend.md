# ADR-003 — Frontend: React + TypeScript

- **Status:** Accepted (baseline; project owner directed implementation per `plan.md` on 2026-12-04)
- **Date:** 2026-12-04
- **Deciders:** Project owner
- **Related:** `plan.md` §3, `tasks.md` FOUND-005

## Context

The application needs import wizards, mapping screens, finding lists, and review workflows. These screens require a component ecosystem and strong typing across the Tauri boundary.

## Decision

Use React + TypeScript for the frontend, inside the Tauri webview. Styling library will be selected during the UI prototype spike.

## Consequences

- Shared types with Rust must be generated or explicitly versioned; do not hand-maintain divergent contracts.
- The UI may format and display money, but must not compute audit amounts.
- Component tests and one end-to-end journey are required before release.
