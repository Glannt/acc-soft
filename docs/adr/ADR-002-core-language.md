# ADR-002 — Core language: Rust

- **Status:** Accepted (baseline; project owner directed implementation per `plan.md` on 2026-12-04)
- **Date:** 2026-12-04
- **Deciders:** Project owner
- **Related:** `plan.md` §3, `tasks.md` FOUND-006

## Context

The product must read untrusted workbooks, preserve exact decimal money, enforce typed domain rules, and produce reproducible audit results. The core must not depend on the UI.

## Decision

Implement the domain, import engine, rule engine, and persistence in Rust. Frontend code must not duplicate financial formulas.

## Consequences

- Strong typing and explicit error handling for money, dates, and rule versions.
- `unsafe_code` is forbidden at workspace level unless an ADR explicitly changes it.
- Rust crates are organized by domain boundary, not by technical layer only.
