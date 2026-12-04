# ADR-004 — Local database: SQLite

- **Status:** Accepted (implemented in `crates/audit-infrastructure`)
- **Date:** 2026-12-04
- **Deciders:** Project owner
- **Related:** `plan.md` §3, §5.3; `tasks.md` FOUND-007

## Context

The MVP is offline-first and single-machine. It stores audit metadata, canonical records, findings, and provenance. A server database is out of scope.

## Decision

Use SQLite. The physical schema lives in `crates/audit-infrastructure/migrations` and is applied by a versioned migration runner. Money is stored as `INTEGER` minor units; decimal quantities as `TEXT`.

## Consequences

- Single-file database, easy backup/restore, no network dependency.
- Foreign keys must be enabled per connection (`PRAGMA foreign_keys = ON`).
- Migrations are append-only; released migrations are never edited.
- Deletion of historical audit sessions/findings must be prevented by application policy even where the schema cascades.
- `rusqlite` (bundled SQLite) is the initial access library. Replacing it with SQLx is allowed by a later ADR without changing the schema.

## Alternatives

- SQLx: acceptable per `plan.md`; deferred to avoid compile-time database coupling in the foundation step.
- Embedded document store: rejected because reconciliation needs relational queries and constraints.
