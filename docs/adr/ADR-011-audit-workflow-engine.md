# ADR-011 — Audit workflow engine with a closed node catalog

- **Status:** Proposed
- **Date:** 2026-12-04
- **Deciders:** Project owner (pending)
- **Related:** `docs/history.md` §0, §2 (spec / plan quy trình cũ đã gộp vào đây 15/12/2026), `plan.md` §2.3, §4.2, §10, ADR-006, ADR-007, ADR-008

## Context

The project owner wants an n8n-like, node-based way to assemble the reconciliation work (sources → validation → rules → outputs) for this application only. `spec.md` §10.1 lists "Workflow nghiệp vụ được hệ thống hỗ trợ" as configurable in the production application, while `plan.md` §4.2 places a general Workflow Builder with code extensions in the developer-only Extensible Audit Platform behind a sandbox (ADR-008).

## Options considered

1. **Embed n8n or another general workflow tool.** Needs a Node.js server and network-oriented nodes; allows arbitrary code; breaks offline and "no arbitrary code" rules.
2. **General plugin runtime in the desktop app.** Matches the Extensible Platform, but that platform is dev/test only until its release gates pass.
3. **Closed node catalog in the Rust core.** Nodes are a fixed Rust enum wrapping existing import/audit functions; workflows are declarative JSON DAGs (ADR-006) with typed ports and allowlisted parameters (ADR-007).

## Decision (proposed)

Option 3. A new `crates/workflow-engine` validates and executes declarative workflows whose nodes come only from a built-in catalog. No code, HTTP or plugin nodes. Each run records the workflow version, configuration versions and source file hashes.

## Amendment 24/12/2026 — outputs worked out from parameters (CR-044 §5.1, LNK-004)

CR-044 (approved by the project owner 24/12/2026) needs a step whose outputs depend on the classes the user makes. The catalog stays closed and declarative:

- Inputs stay fixed. Outputs are the fixed ones plus one per class of the step's `classes` parameter (`catalog::outputs_of`), at most 12. Validation, execution and the diagram all use this one function; the UI mirrors it (`outputsOf`).
- The port of a class is `class:<id>`, never its name. Renaming or reordering classes keeps their wires. A wire from a removed class is a validation error (`EDGE_PORT_UNKNOWN`) and is never moved to another class.
- All class outputs carry `SOURCE_TABLE`, so edge types are still checked before a run.
- No step kind is special in the engine: the outputs follow from the parameter kind `classes`.

## Amendment 28/12/2026 — reading files and combining them are two steps (CR-046)

CR-046 (approved by the project owner 28/12/2026). The catalog stays closed and declarative:

- `source.files` outputs a new data type, the set of files read, which only `table.combine` accepts. `SOURCE_FILE` is one workbook and is not reused.
- `table.combine` outputs the combined table and the duplicate orders, both `SOURCE_TABLE`. Orders held out travel with the combined table, so later steps report insufficient data instead of a partial number.
- "One run per day" moves to the trigger. The files are read and combined once for a batch; the graph then runs once per day on that day's rows. The graph itself has no loop.
- `source.folder` becomes legacy: it opens and runs as before and cannot be added.
- Power Query (M) is not embedded as a step: it can read any file or network address and loses source rows.

## Consequences

- Stays offline and deterministic; fits the production boundary without the ADR-008 sandbox.
- Adding a new kind of step (for example the returns file) still needs a code change and review, which is intended.
- The Extensible Platform can later import these workflows one-way (`plan.md` §11), since they use the shared canonical contracts.
- Needs versioned source profiles (DATA-001/006) before workflows can swap sources safely.
