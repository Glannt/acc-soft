# ADR-011 — Audit workflow engine with a closed node catalog

- **Status:** Proposed
- **Date:** 2026-12-04
- **Deciders:** Project owner (pending)
- **Related:** `docs/workflow/audit-workflow-spec.md`, `docs/workflow/audit-workflow-plan.md`, `plan.md` §2.3, §4.2, §10, ADR-006, ADR-007, ADR-008

## Context

The project owner wants an n8n-like, node-based way to assemble the reconciliation work (sources → validation → rules → outputs) for this application only. `spec.md` §10.1 lists "Workflow nghiệp vụ được hệ thống hỗ trợ" as configurable in the production application, while `plan.md` §4.2 places a general Workflow Builder with code extensions in the developer-only Extensible Audit Platform behind a sandbox (ADR-008).

## Options considered

1. **Embed n8n or another general workflow tool.** Needs a Node.js server and network-oriented nodes; allows arbitrary code; breaks offline and "no arbitrary code" rules.
2. **General plugin runtime in the desktop app.** Matches the Extensible Platform, but that platform is dev/test only until its release gates pass.
3. **Closed node catalog in the Rust core.** Nodes are a fixed Rust enum wrapping existing import/audit functions; workflows are declarative JSON DAGs (ADR-006) with typed ports and allowlisted parameters (ADR-007).

## Decision (proposed)

Option 3. A new `crates/workflow-engine` validates and executes declarative workflows whose nodes come only from a built-in catalog. No code, HTTP or plugin nodes. Each run records the workflow version, configuration versions and source file hashes.

## Consequences

- Stays offline and deterministic; fits the production boundary without the ADR-008 sandbox.
- Adding a new kind of step (for example the returns file) still needs a code change and review, which is intended.
- The Extensible Platform can later import these workflows one-way (`plan.md` §11), since they use the shared canonical contracts.
- Needs versioned source profiles (DATA-001/006) before workflows can swap sources safely.
