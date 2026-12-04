# ADR-005 — Money and currency representation

- **Status:** Accepted (implemented in migration `0001_init.sql`)
- **Date:** 2026-12-04
- **Deciders:** Project owner (schema direction), engineering
- **Related:** `AGENTS.md` §4, `plan.md` §5.3, `tasks.md` AUDIT-001

## Context

Financial correctness is non-negotiable. The MVP serves Vietnamese users, but currency must be explicit data rather than a hard-coded assumption in column names. Binary floating point is forbidden for money.

## Decision

1. Add a `currency` table: `code` (ISO 4217, 3 uppercase letters), `name`, `minor_unit`, `symbol`, `created_at`. Seed `VND` with `minor_unit = 0`.
2. Store every money amount as `INTEGER` in the currency's **minor unit**.
3. Remove the `_vnd` suffix. Every previous `X_vnd` becomes `X` plus `X_currency` referencing `currency.code`.
4. A CHECK constraint requires `X` and `X_currency` to be both NULL or both non-NULL.
5. Store decimal `quantity` as `TEXT` and parse it losslessly in Rust.

## Consequences

- No floating-point money.
- Mixed currencies are representable, but application logic must reject arithmetic across different currencies within one calculation.
- Rounding mode, rounding stage, and precision still require a separate approved policy before audit rules run.
- VAT is never derived from a hard-coded rate; tax treatment remains effective-dated and approved.
- Display formatting belongs in the UI or export layer; storage stays in minor units.

## Alternatives

- Single global currency setting: rejected because it hides currency provenance and prevents future multi-currency data.
- `REAL` amounts: rejected; violates `AGENTS.md`.
- One currency column per table: rejected by the explicit requirement that each money field carries its currency.
