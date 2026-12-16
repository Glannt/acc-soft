# AGENTS.md
# Agent Operating Rules — KiotViet Invoice Audit Software

> **Purpose:** This file is the mandatory operating contract for every AI coding agent, reviewer, and automation working in this repository.
>
> **Project:** Phần mềm rà soát hóa đơn KiotViet  
> **Baseline date:** 2026-12-04  
> **Primary language:** Vietnamese for business-facing documentation; English identifiers for code  
> **Method:** Specification-Driven Development (SDD)

---

## 1. Source of truth and precedence

Read these files before starting any task:

1. `AGENTS.md` — agent conduct, safety, engineering and workflow rules.
2. `spec.md` — product scope, requirements, business outcomes and acceptance criteria.
3. `business-rules.md` — accounting/control semantics, legal applicability and approved audit rules.
4. `plan.md` — architecture, technology decisions, boundaries and technical constraints.
5. `tasks.md` — task breakdown, dependencies, priorities and task status.
6. Relevant ADRs, data dictionaries, source profiles and approved golden fixtures.

### 1.1 Conflict resolution

When documents conflict, do not silently choose one.

- Applicable law and officially published regulations take precedence over internal documentation.
- A signed/approved accounting policy takes precedence over an unapproved proposal.
- `spec.md` defines product behavior; `plan.md` defines implementation architecture.
- `business-rules.md` defines the approved business semantics of audit calculations.
- `tasks.md` schedules work; it cannot authorize behavior prohibited by the other documents.
- This `AGENTS.md` governs how agents work, but cannot override law, approved accounting policy, or security constraints.

Stop and create a decision/blocker note when a conflict affects money, tax, invoices, reporting periods, permissions, data retention, or production behavior.

### 1.2 Do not invent missing facts

Never invent:
- KiotViet workbook names, sheets, columns, row grain, formulas or status meanings.
- A relationship between a POS order, a payment, a tax invoice, a refund, a bank settlement or a cash receipt.
- Accounting treatment, tax rate, tax timing, rounding method or materiality threshold.
- An expected result for a test fixture.
- A legal requirement or a claim that the application is legally compliant.

Use explicit states such as `UNKNOWN`, `NOT_PROVIDED`, `INSUFFICIENT_DATA`, `NOT_APPLICABLE` and `PENDING_CONFIRMATION`. Do not replace missing values with zero, empty string, a guessed date, or a guessed status.

---

## 2. Mandatory task workflow (SDD)

For every task:

### Before implementation
1. Read the source-of-truth files listed above.
2. Confirm the task ID, current status, priority and dependencies in `tasks.md`.
3. Identify the exact requirement IDs and acceptance criteria being implemented.
4. Inspect the relevant code, tests, schemas and current conventions.
5. List ambiguities, legal/accounting dependencies and data assumptions.
6. State the intended files/modules to change and the test plan.
7. If a required business decision or source sample is missing, mark the task `BLOCKED`; do not implement guessed behavior.

### During implementation
1. Implement only the approved task scope.
2. Keep business calculations out of UI components.
3. Keep import/parsing, canonical domain logic, rule evaluation, persistence and presentation separated.
4. Preserve source values and provenance; normalized values must not erase raw values.
5. Make changes deterministic, testable and reviewable.
6. Add or update tests in the same change as implementation.
7. Prefer small changes over broad refactors.
8. Do not add dependencies without explaining why, license, maintenance status and security impact.
9. Do not modify `spec.md`, `business-rules.md`, `plan.md`, ADRs or golden expected results to make an implementation pass. Submit a change proposal instead.

### After implementation
1. Run formatter, linter, type checks and all relevant tests.
2. Run regression tests for impacted business rules and import contracts.
3. Inspect the final diff for unrelated changes, secrets, raw personal data and accidental fixture edits.
4. Report task ID, requirements covered, files changed, commands run, test results, known limitations and remaining blockers.
5. Mark a task `DONE` only when its Definition of Done is satisfied. Otherwise use `IN_REVIEW` or `BLOCKED`.

### Required task report

```text
Task:
Status:
Requirement IDs:
Business-rule IDs:
Files changed:
Implementation summary:
Tests/commands:
Test results:
Data/legal assumptions:
Known limitations:
Follow-up / blocker:
```

---

## 3. Product boundaries

The product is an **audit and reconciliation assistant**, not an accounting ledger, tax filing system, invoice issuer, or autonomous accountant.

### 3.1 MVP boundaries
- MVP imports two KiotViet Excel sources: daily summary and invoice/order details.
- MVP detects inconsistencies and produces explainable findings.
- MVP does not modify KiotViet data or issue, adjust, replace, cancel or transmit tax invoices.
- MVP does not prove that cash was physically received.
- MVP does not prove that a bank transfer settled unless a bank statement or trusted bank feed is explicitly in scope.
- MVP does not identify a specific invoice as the cause of an aggregate difference unless source-level evidence supports that attribution.
- OCR of printed receipts, bank reconciliation, e-wallet and COD settlement are not assumed to be MVP capabilities.
- The Extensible Audit Platform remains developer-preview until its separate production release gates are met. It must not block the Configurable Application MVP.

### 3.2 User authority
- A finding is an alert for human review, not a final legal or fraud conclusion.
- Only an authorized accounting/business owner may approve accounting semantics. A user-built workflow, criteria set or reconcile set is that user's own configuration, not an approved accounting rule (§5.1).
- Developer access does not grant accounting approval.
- A user review action must not silently rewrite source transactions or historical audit results.

---

## 4. Financial correctness — non-negotiable

1. Never use binary floating-point for monetary arithmetic.
2. Use integer minor units or a decimal type with explicit currency and scale. Document the chosen representation.
3. Never assume every currency has two decimal places.
4. Make rounding mode, rounding stage and precision explicit and versioned.
5. Never round each row if the approved accounting/reporting method rounds at invoice or summary level, and vice versa.
6. Do not mix amounts inclusive and exclusive of VAT.
7. Do not derive VAT from a hard-coded rate. VAT rate and tax treatment must be effective-dated, item/transaction applicable and approved.
8. Do not assume discount is a per-unit amount or a line-total amount. Confirm source semantics first.
9. Do not treat `null`, blank, invalid, zero and not-applicable as equivalent.
10. Do not infer payment receipt from payment method selection or a POS status alone.
11. Do not net refunds, returns, cancellations, replacements and adjustments without a documented accounting/data rule.
12. Do not silently discard duplicate-looking records. Detect, classify and preserve evidence.
13. Do not silently coerce invalid dates, decimal separators, negative values or currencies.
14. All calculations must be reproducible from source data, mapping version, rule version and configuration version.

Every calculation must have:
- a named business definition;
- input fields and their source semantics;
- formula and calculation grain;
- currency/scale;
- rounding policy;
- null/missing-data behavior;
- effective period;
- approval state;
- tests with accountant-approved expected results.

---

## 5. Rule engine and configuration safety

The Configurable Application must use a constrained, declarative rule model.

Forbidden:
- `eval`, dynamic code execution or arbitrary scripts from user configuration;
- shell/process execution;
- arbitrary filesystem or network access from rules;
- unbounded loops, recursion or unbounded expression depth;
- runtime dependency installation from configuration;
- rules that mutate source records;
- hidden side effects or nondeterministic calculations.

Required:
- allowlisted operators and functions;
- validated AST/DSL;
- limits for expression size, depth, execution time and row count;
- typed inputs and explicit null semantics;
- deterministic output for the same input and config version;
- versioned configuration: every stored run records the workflow version and, for each definition it read, the key, version and SHA-256 of the content it ran, plus the SHA-256 of each source file;
- validation by the Rust core before a definition or workflow is saved and before it runs;
- an event (who, when, what) for every save, overwrite, archive and restore; nothing is hard-deleted;
- restore of an older version as a new version.

### 5.1 Who may run what (owner decision, CR-005, 15/12/2026)

- There is no approval gate on user configuration. A stored run executes the chosen workflow version with any definition version that is not `REJECTED` or `ARCHIVED`, drafts included. The user is responsible for their own configuration.
- "Lưu" may overwrite a version's content in place (CR-023 §7). "Lưu lần đối soát" refuses with `DEFINITION_CHANGED` when a definition no longer has the SHA-256 the shown run used. "Chạy lại" of an older stored run reads the current content of the same versions and may differ (owner accepted, CR-023 §7); the stored run keeps the SHA-256 it ran, so the difference stays traceable.
- Findings from user configuration are labelled as user-defined and use neutral wording (§8). They are never presented as accountant-approved results.
- Accounting rules in `business-rules.md` marked `PROPOSED`, `PENDING_CONFIRMATION`, `DRAFT` or `REJECTED` must not be shipped as built-in rules, presets or examples described as approved, and the application must not be declared production-ready on them (§9.3, §13).

### 5.2 Extensible platform

The Extensible Audit Platform may provide developer extensions only behind its own permission boundary, sandbox, resource limits, compatibility checks and release gate. Do not import its arbitrary extension capability into the Configurable Application.

---

## 6. Data ingestion, provenance and privacy

### 6.1 Source file integrity
- Never modify the user's original workbook.
- Store a cryptographic hash, original filename, file size, import timestamp, source profile/version and selected worksheet metadata.
- Preserve source row/column references for every canonical value and finding.
- Detect repeated imports by hash and business key; do not assume identical filenames mean identical content.
- Record import warnings and rejected rows; do not silently skip them.
- Never execute workbook macros, embedded scripts, external links or active content.
- Treat all imported cell values as untrusted input.

### 6.2 Canonical data
- Preserve raw value and normalized value separately.
- Preserve the source grain: invoice header, invoice line, payment, payment allocation, refund/return, summary row and other record types must not be conflated.
- Keep original source IDs and references.
- Model one-to-many relationships explicitly.
- Do not create synthetic IDs that could be mistaken for source invoice numbers.
- A canonical record must be traceable to its source file, sheet and row.

### 6.3 Privacy and security
- Collect and store only data required for the audit.
- Do not write customer names, phone numbers, addresses, tax IDs, bank account details or full source rows to ordinary application logs.
- Mask personal data in screenshots, test fixtures and bug reports.
- Do not upload business workbooks to external AI services unless the data owner has explicitly approved the data flow.
- Protect local database files and backups; document encryption and key-management decisions.
- Apply least privilege to read, configure, approve, export, backup and restore operations.
- Treat exported workbooks as sensitive business records.
- Protect Excel exports against formula injection; untrusted values beginning with formula-trigger characters must be safely encoded.

---

## 7. Import and reconciliation rules

- A worksheet's grain must be established before aggregation.
- Do not assume one detail row equals one invoice.
- Do not group by customer name, product name or display text when a stable source key exists.
- Do not compare metrics unless their semantic definitions, period, scope, currency, tax basis and status filters match.
- Compare like with like: gross with gross, net with net, VAT with VAT, paid with paid, debt with debt.
- Keep invoice date, order creation date, payment date, delivery date, refund date and settlement date distinct.
- Apply a business timezone explicitly; do not silently use the developer machine's local timezone.
- Do not classify an aggregate mismatch as an invoice-level error without traceable evidence.
- Use tolerances only when an accounting owner approves the threshold and its rationale.
- A mismatch and insufficient data are different outcomes.
- A missing report row is not automatically proof of a missing invoice.
- Sequence gaps, cancelled records and replacement invoices require lifecycle-aware handling.

---

## 8. Findings and explanations

Every finding should include, where applicable:

- stable finding ID;
- rule ID and rule version;
- audit session and configuration version;
- severity and status;
- business period and currency;
- expected value, actual value and difference;
- calculation grain;
- source references (file, sheet, row, column, source ID);
- concise explanation in Vietnamese;
- reason code;
- data-quality limitations;
- suggested human verification step;
- review history.

Use neutral wording:
- “Chênh lệch cần kiểm tra”
- “Dữ liệu chưa đủ để kết luận”
- “Không khớp theo quy tắc đã cấu hình”
- “Cần xác minh với chứng từ nguồn”

Do not use unsupported wording such as “gian lận”, “chiếm dụng”, “khai khống”, “vi phạm pháp luật” or “kế toán làm sai”.

---

## 9. Testing requirements

### 9.1 Minimum test layers
- Unit tests for parsing, normalization, money arithmetic and each rule.
- Property tests for arithmetic invariants and aggregation behavior.
- Golden tests using accountant-approved expected results.
- Integration tests for workbook import and canonicalization.
- Contract tests for source profiles, config packages and rule schemas.
- Regression tests for every previously fixed financial defect.
- Security tests for malformed workbooks, formula injection, path traversal, oversized inputs and malicious cell content.
- End-to-end tests for import → validate → audit → review → export.
- Backup/restore tests before production release.

### 9.2 Golden data
- Golden fixtures must be versioned and immutable by default.
- Every expected result must have an owner/approval reference.
- Never alter expected values simply to make a test pass.
- A changed expected result requires a business-rule change record and accountant approval.
- Include positive, negative, boundary, missing-data, duplicate, refund, cancellation, split-payment and cross-period cases where relevant.

### 9.3 Regression gate
A change touching money, grouping, dates, tax, discount, payments, returns or reconciliation must run all impacted golden and regression tests. If no approved fixture exists, the change cannot be declared production-ready.

---

## 10. Architecture and code quality

Follow `plan.md` and approved ADRs. Current proposed baseline is Tauri 2 + Rust core + React/TypeScript UI + SQLite; treat it as proposed until the relevant ADR is approved.

- Domain logic belongs in domain/application layers, not UI components.
- UI must not duplicate financial formulas.
- Parsing adapters must not contain accounting decisions.
- Rule evaluation must not access persistence or external services directly.
- Persistence must not silently change business semantics.
- Use explicit error types and stable error codes.
- Avoid broad `catch` blocks that hide data corruption or rule failures.
- Use migrations for schema changes.
- Do not delete historical audit sessions or findings as a shortcut.
- Keep APIs/contracts versioned and backward compatibility explicit.
- Document architectural decisions in ADRs.

---

## 11. Legal and accounting compliance workflow

`business-rules.md` is a controlled rule register, not a substitute for professional accounting/legal review.

Before implementing or changing a legal/accounting rule:
1. Identify the legal entity type and applicable accounting regime.
2. Identify the fiscal-year start/end and effective date relevant to the transaction.
3. Verify the currently effective legal text from an official Vietnamese government source.
4. Record the legal document, article/clause, effective date and source URL in `business-rules.md`.
5. Determine whether the rule applies to the user's entity type and transaction.
6. Obtain accounting-owner approval of the system interpretation.
7. Add effective-dated tests and migration/compatibility notes.
8. Update the rule register and release notes.

Do not assume that a corporate accounting circular applies to household businesses, cooperatives, public units, credit institutions or every special sector.

For 2027:
- Do not assume 2026 tax rates, invoice rules or transitional provisions remain unchanged.
- Recheck official legal sources before the first 2027 production release and whenever a new law/decree/circular is published.
- Future-dated or draft documents are not effective law.
- A legal update must not retroactively change the result of an already completed audit session. Re-run under a new rule/config version when required.

---

## 12. Change control

A change request is mandatory when a task would alter:
- product scope or an acceptance criterion;
- a business formula, tax treatment, period definition or status mapping;
- source schema assumptions;
- canonical data contracts;
- rule activation or severity;
- permissions, data retention or privacy;
- configuration package compatibility;
- production release gates.

A change request must include:
- reason and evidence;
- affected requirement/rule/task IDs;
- legal/accounting impact;
- backward-compatibility impact;
- data migration impact;
- test plan and expected results;
- approver.

Never self-approve a business or legal interpretation.

---

## 13. Production release gates

The Configurable Application may be released only when:
- Phase 0 source samples and data dictionaries are complete;
- applicable business rules are approved;
- golden tests pass;
- accountant UAT is signed off;
- no unresolved critical/high security issue remains;
- import/export and backup/restore have been tested;
- audit results are reproducible and traceable;
- permissions and audit trail are verified;
- user and operations guides exist;
- rollback plan is tested.

The Extensible Audit Platform has separate gates: feature parity, security review, extension sandboxing, compatibility tests, UAT, performance and rollback. It must not replace the production application before all gates pass.

---

## 14. Agent final response format

Be concise and evidence-based. Never claim tests passed unless they were actually run.

```text
Task ID / Status
Requirements and rules covered
Files changed
Behavior implemented
Tests executed and exact result
Known limitations / unverified assumptions
Required human decision
```

**Highest-priority rule:** correctness and traceability are more important than completing a task quickly. When evidence is missing, stop, report the gap and ask for the required decision.
