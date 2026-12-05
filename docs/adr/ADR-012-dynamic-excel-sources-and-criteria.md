# ADR-012 — User-defined Excel sources, reconciliation and criteria checks

- **Status:** Accepted (project owner, 05/12/2026). Q-1 to Q-5 answered the same day
- **Date:** 2026-12-05
- **Deciders:** Project owner
- **Change request:** [`CR-002`](../change-requests/CR-002-dynamic-excel-sources.md)
- **Related:** ADR-005 (money), ADR-011 (closed node catalog), `docs/workflow/audit-workflow-spec.md` WF-FR-008..010, `AGENTS.md` §4, §5, §6, §7, §12

## Context

The app knows three fixed KiotViet exports: end-of-day report (BC), invoice detail (HDCT) and returns (HDTH). Each has its own Rust parser and field list. Its rules are also written in Rust: SALE keyword (DG06), double discount (DG01), invoice ↔ report (BC01–BC05) and return pairing (RT01). Supporting a new file or a new check therefore needs a code change.

On 05/12/2026 the owner asked for a dynamic design. The workflow should no longer talk about "báo cáo cuối ngày / hóa đơn chi tiết / hóa đơn trả hàng". It should work with **Excel files** instead:

1. The user drops an Excel file into a **file component** on the canvas and declares its columns.
2. Connecting two file components to a **reconcile component** produces a **reconciliation table**, configured in a modal.
3. **Check components** test columns. Examples: a keyword in a column ("SALE" in the product name), or "column has a value" for columns the user picks from the file. The picker offers options such as "Giảm giá: có giá trị", "Giảm giá %: có giá trị".
4. Results of independent criteria are classified as Full / Partial / No Match.
5. Short codes such as BC / HDCT / HDTH are labels the user creates and types. The app ships no built-in file types.

The owner confirmed four constraints:

- Files are read by header label **or** by column position. The end-of-day report has no standard header row and is read by letters B, C, H, ….
- The comparison grain must be declared. Either lines are summed per key before comparing, or each line is compared. The motivating case is checking **per invoice** whether a discount was applied twice.
- Built-in rules are not migrated automatically. Users create their own sources, codes and checks.
- User-created criteria must go through Draft → Approved before a production run, and the scope change needs this ADR plus a change request.

## Options considered

1. **Keep fixed sources and add more Rust rules.** Safe and simple, but every new file or check needs a release. Rejected: it does not meet the request.
2. **Free formulas or scripts per column** (Excel-like expressions, JavaScript, SQL). Maximum flexibility, but it breaks `AGENTS.md` §5 (no eval, no arbitrary code). It is also hard to explain to an accountant. Rejected.
3. **Declarative, allowlisted model** (proposed):
   - user-defined **source schemas**;
   - a generic **reconcile** node;
   - a generic **criteria check** node, built from a fixed list of operators, a bounded boolean expression and explicit grain;
   - every definition is versioned JSON with an approval lifecycle;
   - the engine stays in Rust, and the node catalog stays closed (ADR-011). Only three generic node kinds are added; users configure them but cannot add new kinds.

## Decision

Option 3.

### 1. Source schema ("Tệp Excel")

A versioned definition, created by the user:

| Part | Content |
|---|---|
| Identity | `schema_key`, display name, user-typed short code (1–10 chars, A–Z/0–9, unique), e.g. `BC`, `HDCT`, `HDTH` |
| Sheet | first sheet, or a named sheet |
| Layout | `HEADER` (find the header row; each column is matched by its label), `POSITION` (each column is a letter; data rows from a start row), or the fixed preset `KIOTVIET_DAILY_REPORT` (Q-2) |
| Row filter | optional, allowlisted: keep rows whose key column matches a list of prefixes (e.g. `HD`, `CHHD`, `TH`), or is non-empty. Needed for `POSITION` sheets that mix document rows with total rows |
| Columns | `key` (English identifier), label or letter, **type** (`TEXT`, `MONEY`, `QUANTITY`, `PERCENT`, `DATE_TIME`, `CODE`), required flag, empty-cell policy |
| Record grain | `ROW` (each row is a record) plus optional **group key** columns (e.g. invoice code). Values that describe the group (invoice total, invoice discount) are marked `GROUP_VALUE` and must be identical on every row of the group; otherwise the group is `INSUFFICIENT_DATA` with a data-quality issue |

Rules:

- Types are declared by the user, never guessed.
- `MONEY` uses integer minor units with an explicit currency (ADR-005; VND scale 0). A value that does not parse, or has a fraction where none is allowed, is **invalid**: not zero, not blank.
- Raw and normalised values are both kept, with file hash, sheet, row and column provenance (`AGENTS.md` §6).
- Source-specific quirks of the end-of-day report (merging wrapped rows, one invoice listed under several payment methods) are handled by the `KIOTVIET_DAILY_REPORT` preset, not by generic options (Q-2).

### 2. Reconcile node (`reconcile.tables`)

Inputs: two tables (left, right). Configuration:

- **Match keys**: pairs of columns (left ↔ right) with allowlisted normalisation (trim, case-insensitive).
- **Aggregation per side**, chosen explicitly: `NONE` or `SUM_BY_KEY` (sum `MONEY`/`QUANTITY` columns per key). With `NONE`, a key that repeats is reported as a duplicate. Rows are never silently collapsed.
- **Comparisons**: left terms (±columns) vs right terms (±columns), equality in minor units. Tolerance is 0. Any other tolerance needs an approved threshold and rationale.
- **Output, the reconciliation table**: one row per key with
  - presence (`BOTH`, `LEFT_ONLY`, `RIGHT_ONLY`);
  - each comparison as `TRUE` / `FALSE` / `UNKNOWN` (`UNKNOWN` when a side is missing or invalid);
  - a classification (below);
  - expected, actual and difference, with source rows on both sides.

### 3. Criteria check node (`check.criteria`)

Input: one table: a source table, or a reconciliation table, read-only (Q-3). Configuration:

- **Grain**: `ROW`, or `GROUP` by a key column. In a group, a criterion on a line column uses a quantifier (`ANY_LINE`, `ALL_LINES`); a criterion on a `GROUP_VALUE` column reads the group's value.
- **Criteria**: each one is column + operator + operand + missing-value behaviour. Operators (allowlist, filtered by column type):

  | Operator | Column types | Meaning |
  |---|---|---|
  | `CONTAINS_KEYWORD` | TEXT, CODE | one of the keywords, whole word, case-insensitive (DG04 matching policy) |
  | `EQUALS`, `IN_LIST` | TEXT, CODE | exact value(s) after normalisation |
  | `HAS_VALUE` | any | value present and, for numbers, ≠ 0 (the "Giảm giá: có giá trị" option) |
  | `IS_EMPTY` | any | no value |
  | `GT`, `LT`, `BETWEEN` | MONEY, QUANTITY, PERCENT | numeric comparison in minor units / exact decimal |
  | `PREFIX_IN` | CODE | starts with one of the prefixes |

- **Combination**, one of:
  - `EXPRESSION`: AND / OR / NOT tree over criterion ids, depth ≤ 5. The record is flagged when the expression is true.
  - `CLASSIFY`: the record is classified by how many independent criteria hold.
- **Outcome → severity map**: set by the author, approved with the definition. There is no default severity.
- **Finding text**: a template with neutral wording only (`AGENTS.md` §8).

Worked examples. They are illustrations, not built-in rules:

- *SALE line discount* (grain `ROW`): `c1` Tên hàng `CONTAINS_KEYWORD` "SALE"; `c2` Giảm giá `HAS_VALUE`; `c3` Giảm giá % `HAS_VALUE`. Expression `c1 AND (c2 OR c3)`.
- *Discount applied twice on one invoice* (grain `GROUP` by Mã hóa đơn): `c1` `ANY_LINE`(Giảm giá `HAS_VALUE`); `c2` `ANY_LINE`(Giảm giá % `HAS_VALUE`); `c3` Giảm giá hóa đơn (`GROUP_VALUE`) `HAS_VALUE`. Expression `(c1 OR c2) AND c3`.

### 4. Outcome classification

Four outcomes, not three:

| Outcome | Condition |
|---|---|
| `FULL_MATCH` | every criterion / comparison is `TRUE` |
| `PARTIAL_MATCH` | at least one `TRUE` and at least one `FALSE`, none `UNKNOWN` |
| `NO_MATCH` | every one is `FALSE` |
| `INSUFFICIENT_DATA` | at least one is `UNKNOWN` (missing, invalid or not applicable value) |

A blank or invalid cell is never counted as "not satisfied" (`AGENTS.md` §1.2, §4.9). `PARTIAL_MATCH` is not an error by itself; its severity comes from the approved map.

### 5. Storage

Definitions are stored as **validated JSON in one append-only, versioned table**, like `mapping_profile`. A run snapshots exactly the versions it used, by version and SHA-256. Results are stored row by row for traceability.

```sql
CREATE TABLE config_definition (
    kind            TEXT NOT NULL CHECK (kind IN ('SOURCE_SCHEMA','RECONCILE_SET','CRITERIA_SET')),
    def_key         TEXT NOT NULL,
    version         INTEGER NOT NULL CHECK (version >= 1),
    definition_json TEXT NOT NULL CHECK (json_valid(definition_json)),
    sha256          TEXT NOT NULL,
    author          TEXT NOT NULL,
    change_reason   TEXT,
    created_at      TEXT NOT NULL,
    PRIMARY KEY (kind, def_key, version)
) STRICT;                                   -- no UPDATE / DELETE (triggers)

CREATE TABLE config_status_event (          -- lifecycle, append-only
    kind TEXT NOT NULL, def_key TEXT NOT NULL, version INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN
        ('DRAFT','VALIDATED','APPROVED','ACTIVE','DEPRECATED','ARCHIVED','REJECTED')),
    actor TEXT NOT NULL, reason TEXT, at TEXT NOT NULL,
    FOREIGN KEY (kind, def_key, version) REFERENCES config_definition
) STRICT;

CREATE TABLE criterion_result (             -- one per record × criterion
    audit_run_id TEXT NOT NULL, def_key TEXT NOT NULL, def_version INTEGER NOT NULL,
    record_ref TEXT NOT NULL,               -- file sha256 + sheet + row(s) or group key
    criterion_id TEXT NOT NULL,
    outcome TEXT NOT NULL CHECK (outcome IN ('TRUE','FALSE','UNKNOWN'))
) STRICT;

CREATE TABLE record_outcome (               -- one per record per check / reconcile node
    audit_run_id TEXT NOT NULL, node_id TEXT NOT NULL,
    def_key TEXT NOT NULL, def_version INTEGER NOT NULL, record_ref TEXT NOT NULL,
    outcome TEXT NOT NULL CHECK (outcome IN
        ('FULL_MATCH','PARTIAL_MATCH','NO_MATCH','INSUFFICIENT_DATA')),
    severity TEXT, finding_id TEXT
) STRICT;
```

The current status of a version is its latest status event. The run gate executes only `ACTIVE` versions in a production run. Draft or validated versions may run only in a clearly labelled **trial run**, whose findings are not stored as audit results.

### 6. Limits (validated before save)

| Limit | Value |
|---|---|
| Columns per schema | ≤ 200 |
| Criteria per set | ≤ 50 |
| Expression depth | ≤ 5 |
| Keywords per criterion | ≤ 100 |
| Match keys | ≤ 5 |
| Comparisons | ≤ 20 |
| Rows | existing import limits |

No loops, no recursion beyond the expression tree, no file or network access from definitions.

### 7. Coexistence with what exists

- No built-in source schemas or criteria are seeded. Users create their own, including the codes BC / HDCT / HDTH.
- The current fixed parsers and rules (CR-001: DG06, DG01, BC01–BC05; RT01) and the built-in "Đối soát ngày" workflow keep working unchanged. Their golden and regression tests stay.
- Retiring them, or moving the three old tabs onto the canvas (WF-049), is a separate owner decision.

## Consequences

- New Excel files and new checks no longer need a code change; only new **operators** or **layouts** do. That stays reviewed code, as ADR-011 intends.
- More responsibility moves to the person who configures. Wrong column types or a wrong grain give wrong results, so the approval step, previews and trial runs matter.
- The engine is generic, so it is tested with property tests (aggregation, null semantics, classification) and fixtures per operator.
- User-defined checks are personal settings checked by the user (Q-4); they carry no accountant-approved golden results, and their findings say so. Built-in rules keep their golden tests.
- The legacy and generic paths will coexist for a while, which means two ways to do the same check. The UI must label which one produced a finding.

## Owner decisions (05/12/2026)

- **Q-1, decided:** the user approves their own definitions. This is personal reconciliation, and the user checks the results themselves. The status event records the local user as actor, an optional reason and the time. Revisit when accounts exist (ADR-010).
- **Q-2, accepted as proposed:** a fixed layout preset `KIOTVIET_DAILY_REPORT` sits beside `HEADER` and `POSITION`. It reuses the proven Rust parser: wrapped rows merged; document, total and payment-method rows kept apart. It is selectable for a source schema. Its column keys are fixed, and the user names and codes the schema.
- **Q-3, decided: yes, read-only.** A check node accepts either a source table or a reconciliation table. On a reconciliation table it filters and assigns severities using that table's columns (difference, presence, key, per-comparison results). It never changes the reconciliation table.
- **Q-4, decided: not required for now.** Approval does not need a sample file with expected outcomes; the user checks the run results. A **result preview** on a sample file is noted as a later feature. User-defined checks are personal reconciliation settings, **not** accounting rules with accountant-approved golden results (`AGENTS.md` §9.2). Findings they produce are labelled "Quy tắc do bạn tạo", and no production-readiness claim is made for them.
- **Q-5, decided:** the editor has a **"Gợi ý mức độ"** switch. Off: severity fields stay empty and the user must choose. On: the fields are filled from the table below, and the user can still change them. The stored severity is always the user's explicit choice; nothing is applied implicitly at run time.

### Suggested severities (Q-5), only when the switch is on

| Node | Outcome | Suggestion |
|---|---|---|
| Reconcile | `FULL_MATCH` | (no finding) |
| Reconcile | `PARTIAL_MATCH`, `NO_MATCH` | Lỗi |
| Reconcile | present on one side only | Lỗi |
| Reconcile | `INSUFFICIENT_DATA` | Thông tin |
| Check, `EXPRESSION` | expression true | Lỗi |
| Check, `EXPRESSION` | `INSUFFICIENT_DATA` | Thông tin |
| Check, `CLASSIFY` | `FULL_MATCH` | (no finding) |
| Check, `CLASSIFY` | `PARTIAL_MATCH` | Cảnh báo |
| Check, `CLASSIFY` | `NO_MATCH` | Lỗi |
| Check, `CLASSIFY` | `INSUFFICIENT_DATA` | Thông tin |

These are UI suggestions, not accounting judgements. The finding text stays neutral ("Chênh lệch cần kiểm tra", "Dữ liệu chưa đủ để kết luận").
