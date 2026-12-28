# BUSINESS-RULES.md
# Accounting, Invoice and Reconciliation Rule Register
## KiotViet Invoice Audit Software — Vietnam

| Metadata | Value |
|---|---|
| Document | Business Rules & Accounting Control Register |
| Version | 0.1.0 |
| Baseline date | 2026-12-04 |
| Jurisdiction baseline | Vietnam |
| Product scope | KiotViet daily summary + invoice/order-detail Excel audit |
| Status | Draft — legal applicability and accounting semantics require owner approval |
| Owner | Project accounting owner / authorized chief accountant |
| Review cadence | Before each tax/accounting-year release and after each relevant legal update |

> **Important:** This document defines safe software behavior and a controlled register of audit rules. It is not an accounting opinion, tax filing guide, legal opinion, or declaration that the application guarantees legal compliance. The application assists human review; the responsible accounting entity remains accountable for its books, invoices, tax declarations and statutory records.

---

# 1. Purpose and scope

This document establishes the business semantics that the AI agent and software must follow when importing and auditing KiotViet data for financial years 2026–2027.

MVP sources:
- `SRC-01`: KiotViet daily summary report.
- `SRC-02`: KiotViet invoice/order detail report.

MVP objectives:
1. Reconcile summary metrics against recalculated detail data.
2. Identify discount/promotion inconsistencies.
3. Identify payment and receivable inconsistencies in the available POS data.
4. Flag orders that need review under an explicitly approved quick/slow payment policy.
5. Preserve evidence, explain findings and support human review.

Out of MVP unless separately approved:
- Bank statement reconciliation.
- Actual cash count / cash fund verification.
- E-wallet settlement.
- Carrier/COD settlement.
- Tax declaration, bookkeeping journal posting or financial-statement preparation.
- Issuing, amending, replacing, cancelling or transmitting tax invoices.
- OCR verification of printed receipts.

## 1.1 Rule status vocabulary

| Status | Meaning | Production execution |
|---|---|---|
| `CONFIRMED` | Confirmed by authorized accounting owner and supported by evidence | Allowed after tests |
| `PROPOSED` | Candidate rule, not yet approved | Forbidden |
| `PENDING_CONFIRMATION` | Missing source semantics or accounting decision | Forbidden |
| `ACTIVE` | Approved, tested and activated for a defined effective period | Allowed |
| `SUSPENDED` | Temporarily disabled due to legal/data issue | Forbidden |
| `RETIRED` | Superseded; retained for historical reproducibility | Historical sessions only |
| `NOT_APPLICABLE` | Rule does not apply to this entity/source/period | No finding |

A developer cannot change a rule to `CONFIRMED` or `ACTIVE` without the accounting owner's recorded approval.

## 1.2 Applicability profile is mandatory

Before selecting a legal/accounting rule set, the application or deployment must record:

- Legal entity type: enterprise, household business, cooperative, public-sector unit, or other.
- Business sector and any special accounting regime.
- Accounting regime/circular actually adopted.
- Fiscal year start and end.
- Accounting currency and any foreign-currency transactions.
- VAT declaration method and applicable tax treatment, where relevant.
- Whether the imported file is POS operational data, accounting data, or official e-invoice data.
- Source system and export/report version.
- Business timezone.

**Do not assume Circular 99/2025/TT-BTC applies to every KiotViet user.** It is the corporate accounting regime. Confirm the entity is within its scope and the fiscal-year transition rule before applying it. Other entity types or special sectors may follow other regimes.

---

# 2. Legal baseline for 2026–2027

The following is a baseline register as of 2026-12-04. The official legal text and its amendments must be checked again before each production release. This list is deliberately limited to instruments relevant to accounting records, corporate accounting regime and electronic invoices; it is not a complete list of every tax obligation.

## 2.1 Primary legal references

| Reference | Topic | Effective / application note | System implication |
|---|---|---|---|
| Law on Accounting No. 88/2015/QH13, as amended (including Law No. 56/2024/QH15) | Accounting records, vouchers, electronic accounting documents, retention and responsibilities | Verify consolidated text and effective amendments | Preserve original electronic evidence, integrity, access, traceability and retrieval |
| Circular 99/2025/TT-BTC | Corporate accounting regime: vouchers, accounts, books and financial statements | Effective 2026-01-01; applies to fiscal years beginning on or after 2026-01-01 | Use only after confirming entity and fiscal-year applicability; do not treat it as a tax-rate or tax-liability engine |
| Law on Tax Administration No. 108/2025/QH15 | Tax administration framework | Effective 2026-07-01 | Verify applicable tax obligations and invoice rules for transaction dates |
| Decree 254/2026/ND-CP | Electronic invoices and electronic documents under the 2026 Tax Administration Law | Effective 2026-07-01 | Invoice lifecycle, issue timing, required data, registration and electronic-document handling must be versioned |
| Circular 91/2026/TT-BTC | Guidance for Law 108/2025 and Decree 254/2026 on electronic invoices/documents | Effective 2026-07-01 | Apply only to relevant invoice/document processes and effective dates |

### Official sources

1. Circular 99/2025/TT-BTC — Government Gazette:  
   https://congbao.chinhphu.vn/van-ban/thong-tu-so-99-2025-tt-btc-46529/59637.htm
2. Ministry of Finance Q&A on Circular 99 application to fiscal years beginning on/after 2026-01-01:  
   https://portal.mof.gov.vn/hoidapcstc/home/cthoidap/159555
3. Consolidated Accounting Law text published in the Government Gazette (check the latest consolidated version before release):  
   https://cdn.thuvienphapluat.vn/uploads/mst/images/MyDuyen/VBHN-VPQH_luat-ke-toan.pdf
4. Law 108/2025/QH15 — Government legal document portal:  
   https://vanban.chinhphu.vn/?docid=216541&orggroupid=1&pageid=27160
5. Decree 254/2026/ND-CP — Government Gazette:  
   https://congbao.chinhphu.vn/van-ban/nghi-dinh-so-254-2026-nd-cp-469957/66826.htm
6. Circular 91/2026/TT-BTC — Government Gazette:  
   https://congbao.chinhphu.vn/van-ban/thong-tu-so-91-2026-tt-btc-470171.htm
7. Full-text government policy publication for Decree 254/2026/ND-CP:  
   https://xaydungchinhsach.chinhphu.vn/toan-van-nghi-dinh-so-254-2026-nd-cp-ve-hoa-don-dien-tu-chung-tu-dien-tu-119260713164251972.htm

### Legal-source handling rules
- Prefer official `chinhphu.vn`, `vanban.chinhphu.vn`, `congbao.chinhphu.vn` and Ministry of Finance sources.
- Secondary legal databases may be used for discovery, but verify against official text.
- Record document number, article/clause, promulgation date, effective date, expiry/replacement status, applicability and source URL.
- Never rely on a search snippet alone for a legal interpretation.
- Draft bills, press commentary and future proposals are not effective law.
- When a legal text is amended, retain the former version for historical audits and add the new version with its effective period.

## 2.2 Accounting period transition — Circular 99

Circular 99/2025/TT-BTC is effective from 2026-01-01 and applies to fiscal years beginning on or after 2026-01-01.

Consequences:
- An enterprise whose fiscal year is 01/01–31/12 generally begins the new regime with the fiscal year starting 2026-01-01, subject to scope and applicable transition provisions.
- An enterprise whose fiscal year begins 01/07 must not be forced to switch the accounting regime halfway through its fiscal year solely because the calendar date is 2026-01-01. The Ministry of Finance has clarified that the new regime applies from the fiscal year beginning 2026-07-01 in that example.
- The software must store `fiscal_year_start`, `fiscal_year_end` and `accounting_regime_version`; do not infer the regime from transaction calendar year alone.
- Tax invoice and tax declaration rules are separate from the accounting-regime transition. Do not reuse the accounting-regime effective date as the tax rule effective date.

## 2.3 Electronic invoice period transition — 2026-07-01

For transactions and invoice events subject to the 2026 framework, use the applicable provisions of Law 108/2025/QH15, Decree 254/2026/ND-CP and Circular 91/2026/TT-BTC from their effective date, subject to their transitional provisions.

The system must:
- Distinguish an operational POS order/receipt from an official electronic tax invoice.
- Preserve invoice form/template symbol, serial, invoice number, seller and buyer identifiers where present, issue timestamp, signing timestamp, tax authority code where applicable, line items, tax basis, tax rates, tax amounts, discounts and total payable.
- Represent invoice lifecycle events: issued, rejected/failed transmission, adjusted, replaced, cancelled/invalidated, and other legally defined states only where source evidence supports them.
- Link a replacement or adjustment to the original invoice when the official source provides that relationship.
- Never decide that an invoice is legally invalid solely because a POS order is absent or because a number sequence has a gap.
- Never issue, adjust, replace or cancel an invoice. The application only flags review needs.

**Critical source limitation:** the MVP KiotViet daily report and order-detail export may not contain the complete official e-invoice payload or tax-authority status. If these fields are absent, the software must report `INSUFFICIENT_DATA` for legal e-invoice validation. It may still perform internal POS consistency checks.

## 2.4 Retention and integrity

The Accounting Law includes requirements for preserving accounting documents and electronic records. The baseline retention periods include at least 5 years for certain management/operational accounting documents, at least 10 years for documents directly used to record accounting entries and prepare annual financial statements, and permanent retention for certain historically significant materials, subject to the detailed legal classification and applicable amendments.

Software requirements:
- Do not assume every imported Excel file is itself an official accounting voucher.
- Do not delete the original file or its hash/provenance when a user reruns an audit.
- Keep audit evidence and source references according to the data owner's approved retention schedule.
- Preserve electronic records in a form that remains readable, secure and retrievable throughout the required retention period when the application is designated as a record repository.
- The accounting entity must approve retention classification; the software must not autonomously assign the statutory retention class.

---

# 3. Accounting and audit principles

These principles are mandatory product behavior:

1. **Evidence before conclusion:** every finding must be supported by source rows, fields, calculations or an explicit missing-data explanation.
2. **Substance and source semantics:** a column label is not enough; confirm what the source system means by the field.
3. **Correct grain:** invoice header, invoice line, payment, payment allocation, return/refund and daily summary are separate record types.
4. **Period consistency:** compare records within the same approved business period and date basis.
5. **Gross/net/tax separation:** never mix revenue before tax, revenue after tax, VAT and total amount payable.
6. **No silent assumptions:** unknown status, missing amount or ambiguous discount must remain unknown until resolved.
7. **No double counting:** prevent duplicated import, repeated payment, refund, replacement or adjustment records from being counted twice.
8. **Human accountability:** software findings are not journal entries or tax determinations.
9. **Historical reproducibility:** a completed audit retains its original input, mapping, rule and configuration versions.
10. **No unsupported allegation:** findings must not label a person or transaction fraudulent or unlawful.

## 3.1 Source reliability hierarchy (purpose-specific)

There is no single source that is authoritative for every question. Use the following hierarchy by question:

| Question | Strongest evidence | Weaker evidence / limitation |
|---|---|---|
| What tax invoice was legally issued? | Original official e-invoice data and its verifiable status/source | POS order or printed POS receipt does not prove official e-invoice status |
| What did the POS record as sold? | KiotViet transaction/order detail and lifecycle status | Daily aggregate is less granular |
| What money arrived in bank? | Bank statement or trusted bank feed, matched with reference and settlement | POS payment method “bank transfer” does not prove settlement |
| What cash was physically received? | Cash count, cashbook and signed shift-close evidence | POS cash tender/summary does not prove physical cash |
| What was delivered/returned? | Delivery/return evidence from the relevant system | Order status text without documented semantics |
| What was recorded in the accounting books? | Approved accounting ledger and supporting vouchers | Operational sales exports alone |

A source can be authoritative for one question and insufficient for another.

---

# 4. Canonical financial data definitions

These definitions are conceptual. Actual field mapping must be validated against real KiotViet workbooks.

## 4.1 Required conceptual entities

- `Invoice`: transaction/header identity and lifecycle.
- `InvoiceLine`: product/service, quantity, unit price, line discount, tax basis and line total.
- `Payment`: a payment event recorded by the source.
- `PaymentAllocation`: allocation of a payment to one or more invoices.
- `RefundReturn`: return/refund/credit event, linked to the original transaction when evidence exists.
- `DailySummary`: source-provided aggregate metric for a defined period and scope.
- `SourceReference`: original file, sheet, row, column and source identifier.
- `EInvoiceDocument`: official electronic invoice metadata/payload, only when actually supplied by an authorized source.
- `AuditFinding`: immutable result of a versioned rule execution.

Do not collapse these into one generic “bill” row.

## 4.2 Amount vocabulary

The application must distinguish at minimum:

- `unit_price`: source-defined unit price.
- `quantity`: source-defined quantity.
- `gross_line_amount`: line amount before applicable discounts, if source semantics allow calculation.
- `line_discount`: discount applied at line level.
- `invoice_discount`: discount applied at invoice/header level.
- `other_charge`: separately identified additional charge.
- `taxable_amount`: tax base as defined by applicable tax treatment.
- `vat_amount`: VAT amount, when provided or calculated under an approved tax rule.
- `amount_payable`: amount the customer is required to pay under the source/accounting definition.
- `amount_paid_recorded`: payment amount recorded by the POS.
- `amount_refunded_recorded`: refund amount recorded by the POS.
- `outstanding_recorded`: receivable/balance recorded by the source.
- `amount_settled_bank`: amount evidenced by bank settlement; unavailable in MVP.
- `cash_counted`: physical cash count; unavailable in MVP.

Do not use one ambiguous field named `total` for all of these.

## 4.3 Formula status

The following formula patterns are **proposals only** until the exact source fields and accounting semantics are approved:

- Candidate line amount: `quantity × unit_price`.
- Candidate net line amount: `gross_line_amount − line_discount`.
- Candidate payable: `sum(net line amounts) − invoice-level discount + approved additional charges + applicable taxes`.
- Candidate outstanding: `amount_payable − payment allocations − other approved settlement/credit adjustments`.

These are not universal formulas. Tax inclusion, discount allocation, shipping, fees, rounding, returns, deposits, prepayments and payment allocation can change the correct calculation. Do not implement these formulas as active production rules until accounting confirms:
- whether unit price includes tax;
- whether discount is per unit, per line or per invoice;
- whether discount is stored as amount, percentage or already-reduced price;
- how invoice-level discount is allocated across lines;
- which additional charges are included;
- how tax is calculated and rounded;
- how deposits, prepayments, partial payments and refunds are represented.

---

# 5. Rule register

Rule IDs below extend the groups in `spec.md`. A rule is not production-enabled merely because it has an ID. Each rule needs an approved definition, source mapping, effective period, test fixture and accounting owner.

## 5.1 BC — Daily summary reconciliation

| Rule ID | Purpose | Minimum evidence | Safe outcome |
|---|---|---|---|
| BC01 | Reconcile invoice/order count | Stable transaction ID and agreed inclusion statuses | Count difference; do not infer missing invoice identity from aggregate alone |
| BC02 | Reconcile sales/revenue amount | Same period, same sales scope, same gross/net/tax basis | Expected/actual/difference |
| BC03 | Reconcile discount total | Distinguishable line/header discount semantics | Mismatch or insufficient data |
| BC04 | Reconcile amount payable | Approved payable definition and required charge/tax fields | Mismatch or insufficient data |
| BC05 | Reconcile recorded paid amount | Payment records and agreed status/inclusion policy | Recorded-payment mismatch; not proof of actual receipt |
| BC06 | Reconcile outstanding/receivable | Approved receivable definition and payment allocation semantics | Balance mismatch or insufficient data |
| BC07 | Reconcile payment-method totals | Payment method and amount by payment event | Method distribution mismatch; not bank settlement verification |
| BC08 | Reconcile transaction count/quantity metric | Agreed definition of transaction, line, item and quantity | Metric mismatch |
| BC09 | Identify records outside the selected period | Explicit date basis and timezone | Out-of-period candidate; require review |

BC comparison must stop or return `INSUFFICIENT_DATA` when:
- periods or filters differ;
- one source includes cancelled/returned transactions and the other excludes them;
- the metric definitions are not equivalent;
- the currency/tax basis is unknown;
- required columns are missing or ambiguous.

A daily summary mismatch does not identify the responsible invoice unless invoice-level matching evidence exists.

## 5.2 DG — Discount and promotion controls

| Rule ID | Purpose | Guardrail |
|---|---|---|
| DG01 | Detect unexpected line discount | Requires confirmed unit-vs-line discount semantics |
| DG02 | Detect unexpected invoice-level discount | Requires header discount field and approved allocation semantics |
| DG03 | Detect discount exceeding allowed base | Compare against the correct discountable amount, not a guessed gross amount |
| DG04 | Detect SALE-tagged product/keyword mismatch | Keyword matching is case-insensitive and boundary-aware; a substring such as `SALEM` must not match `SALE` |
| DG05 | Compare promotion/discount with approved policy | Requires versioned promotion table, dates, products, channels and eligibility conditions |

Additional requirements:
- A product with a low selling price is not automatically an error.
- A product name containing `SALE` is not sufficient evidence that a discount should have been applied.
- Do not infer an advertised promotion from product title alone.
- Do not double-subtract a discount already embedded in the unit price.
- Store the matched text, normalized token and matching policy version for DG04.
- Do not make DG rules active until the accounting/business owner supplies the approved promotion policy.

## 5.3 TC — Payment and receivable controls

| Rule ID | Purpose | Guardrail |
|---|---|---|
| TC01 | Reconcile recorded payment totals | Use payment events, not just invoice header text |
| TC02 | Check payment method allocation | Support split tender and multiple payment events if source allows |
| TC03 | Check outstanding balance | Use approved receivable formula and payment allocations |
| TC04 | Detect payment greater than payable | Consider deposits, prepayments, refunds, change and overpayment policy |
| TC05 | Detect payment recorded without valid transaction linkage | Require stable IDs and lifecycle handling |
| TC06 | Detect unpaid/partially paid status inconsistency | Confirm source status semantics and as-of timestamp |
| TC07 | Detect refund/return payment inconsistency | Link to original transaction where supported; do not double subtract |
| TC08 | Check payment date versus transaction period | Keep order date, invoice date, payment date and settlement date distinct |

MVP limitations:
- “Paid by bank transfer” means only that the POS recorded that payment method. It does not prove that the bank account received funds.
- “Cash paid” in KiotViet does not prove physical cash was counted.
- If payment allocation data is absent, do not infer how a split payment was allocated.
- A negative outstanding balance may indicate prepayment, overpayment, refund timing or a source issue; it is not automatically an error.

## 5.4 TN / CH — Order payment-speed classification

| Rule ID | Purpose | Guardrail |
|---|---|---|
| TN01 | Flag quick-payment orders outside policy | Requires approved definition of “quick payment” and timestamp basis |
| TN02 | Flag slow-payment orders outside policy | Requires approved due date/settlement window and exception policy |
| CH01 | Cannot classify order | Use when required evidence is absent or contradictory |

Classification precedence, only after approval:
1. Explicit manual classification by an authorized reviewer.
2. Explicit source field with documented semantics.
3. Delivery/COD or channel data from a trusted connected source.
4. Approved mapping from notes/status fields.
5. Otherwise `CH01` — unknown/unclassified.

Do not equate “COD” with slow payment unless the policy explicitly defines it. Do not equate “bank transfer” with quick payment without a defined timestamp and evidence source.

---

# 6. Date, period, status and lifecycle policy

## 6.1 Distinct timestamps

Never conflate:
- order creation time;
- POS invoice/transaction time;
- official e-invoice issue time;
- e-invoice signing time;
- payment recording time;
- bank settlement time;
- delivery/acceptance time;
- return/refund time;
- report export time;
- audit import time.

Every rule must state which timestamp controls period inclusion.

## 6.2 Timezone

- Store timestamps with an explicit timezone or offset.
- Use the business timezone configured for the entity (Vietnam operations commonly use `Asia/Ho_Chi_Minh`, but do not hard-code this for every deployment).
- Do not reinterpret date-only values as UTC timestamps.
- Preserve the original source representation alongside normalized values.

## 6.3 Status and lifecycle

The source profile must map statuses using observed KiotViet documentation and sample files. Do not invent a status mapping.

At minimum, assess whether the source distinguishes:
- draft/unconfirmed;
- completed/paid;
- partially paid;
- unpaid/debt;
- cancelled/voided;
- returned/refunded;
- adjusted/replaced;
- delivery pending/delivered;
- archived/deleted.

A status absent from the source must be `UNKNOWN`, not mapped to a convenient default.

## 6.4 Returns, refunds and replacement invoices

- Keep the original sale and subsequent return/refund as separate linked events when the source provides them.
- Do not erase the original invoice.
- Do not assume every negative line is a refund.
- Do not assume a return in KiotViet is equivalent to a legally adjusted/replaced e-invoice.
- A replacement invoice is not an additional sale merely because it has a new invoice number.
- Require source evidence and approved policy before netting original and replacement records.

---

# 7. Tolerance, rounding and materiality

No universal tolerance is enabled by default.

Every tolerance configuration must include:
- metric and currency;
- fixed or percentage threshold;
- calculation basis;
- rounding mode and stage;
- effective start/end date;
- reason and accounting approver.

Rules:
- Default tolerance is exact equality at the canonical precision unless an approved tolerance exists.
- Do not hide small differences by rounding values for display before comparison.
- Preserve full canonical precision; format only at the UI/export boundary.
- Do not use a tolerance to compensate for missing data, inconsistent periods or incorrect mapping.
- Materiality threshold is a review-priority control, not permission to alter accounting amounts.

---

# 8. Data quality and duplicate handling

The import layer must classify:
- missing required field;
- blank field;
- invalid type;
- invalid date;
- invalid amount;
- unknown enum/status;
- duplicate file;
- duplicate transaction candidate;
- duplicate payment candidate;
- orphan payment/refund;
- ambiguous row grain;
- conflicting source identifiers.

Do not automatically delete duplicates. Produce a candidate duplicate group with matching keys, source references and confidence/explanation. Deduplication policy requires approval.

Approved policy (project owner, 2026-12-28, CR-046 §4), for orders found in more than one file of a combine step:
- identical content: one copy is used, the others are kept as evidence with file, row and reason;
- different content under the same key: never chosen automatically. The step stops for the user to pick a file, or holds every copy out of the main table; results the held copies could affect are insufficient data;
- repeated lines inside one file, and lines with a blank key, are never removed.

This does not approve any accounting treatment, and golden fixtures still need accountant approval.

A file with partial invalid data must not silently proceed as a complete audit. The user must see accepted, rejected, skipped and ambiguous row counts.

---

# 9. Finding severity and review workflow

Suggested severity is an internal prioritization mechanism, not a legal classification.

| Severity | Meaning |
|---|---|
| `INFO` | Informational condition or expected exception |
| `LOW` | Minor mismatch or data-quality issue |
| `MEDIUM` | Needs accounting review before period close |
| `HIGH` | Material discrepancy or potentially incorrect recorded balance |
| `CRITICAL` | Audit run cannot be trusted, source integrity issue or material control failure |

Finding lifecycle:
`OPEN → IN_REVIEW → CONFIRMED_ISSUE / FALSE_POSITIVE / ACCEPTED_EXCEPTION → RESOLVED`

Rules:
- Preserve all state transitions and reviewer notes.
- A false positive is not deleted; it is classified with rationale.
- A finding marked resolved must retain its original evidence and the resolution reference.
- Do not auto-close findings solely because a later run differs; link runs and require an explicit resolution policy.
- Do not expose personal data in finding titles or ordinary logs.

---

# 10. MVP acceptance guardrails

The MVP is not ready for production until the accounting owner approves all rules activated in production.

Mandatory checks:
- Real source workbook samples are collected and profiled.
- Each sheet's grain, filters, date basis and status semantics are documented.
- Field mappings are approved.
- Formula semantics for amount, discount, VAT, payable, payment and debt are approved.
- Cancellation, return, refund and replacement behavior is tested.
- Golden test fixtures contain expected outputs approved by accounting.
- Each active rule has an effective period, version and owner.
- A finding can be traced to original file/sheet/row/column and rule version.
- Incomplete evidence produces `INSUFFICIENT_DATA`, not a guessed conclusion.
- UAT is signed off by the accounting owner.

The formulas in Section 4.3 and all rules marked `PROPOSED`/`PENDING_CONFIRMATION` must remain disabled until these gates are met.

---

# 11. 2027 legal and policy maintenance

At the start of the first 2027 release cycle, and whenever an official legal update is published:

1. Recheck the effective version of the Accounting Law and its amendments.
2. Recheck the applicable accounting regime and any new Ministry of Finance circulars.
3. Recheck the Tax Administration Law and electronic-invoice decree/circular amendments.
4. Recheck VAT, corporate income tax, personal income tax and other tax rules only if the product scope is expanded to those calculations.
5. Confirm transition clauses and effective dates.
6. Update the legal register with source URL and article/clause.
7. Add new effective-dated rule versions and regression fixtures.
8. Obtain accounting-owner approval before activating the updated rules.

Do not carry forward 2026 tax rates, discounts, thresholds, invoice rules or transitional provisions into 2027 without verification. Do not hard-code a rate merely because it was common in the previous year.

---

# 12. Open decisions — must be resolved before financial rules go live

| Decision ID | Question | Required owner | Blocks |
|---|---|---|---|
| BR-DEC-001 | What is the legal entity type and applicable accounting regime? | Owner / chief accountant | Legal profile |
| BR-DEC-002 | What is the fiscal-year start/end? | Accounting owner | Circular 99 applicability and period rules |
| BR-DEC-003 | Which exact KiotViet report/export versions are used? | Operations + accounting | Import schema |
| BR-DEC-004 | What is the grain of each sheet? | BA + accounting | Aggregation |
| BR-DEC-005 | What does each amount/discount column mean? | Accounting | DG/BC formulas |
| BR-DEC-006 | Are prices tax-inclusive or tax-exclusive? | Accounting/tax specialist | VAT and payable |
| BR-DEC-007 | How are shipping, surcharges, deposits and prepayments represented? | Accounting | Payable/receivable |
| BR-DEC-008 | How are split payments and allocations represented? | Accounting | TC rules |
| BR-DEC-009 | How are cancellation, return, refund, adjustment and replacement represented? | Accounting | BC/TC/e-invoice lifecycle |
| BR-DEC-010 | What defines quick/slow payment and the relevant timestamp? | Business owner | TN rules |
| BR-DEC-011 | What is the approved SALE/promotion policy and effective period? | Commercial + accounting | DG rules |
| BR-DEC-012 | What tolerance and materiality thresholds are approved? | Chief accountant | Finding severity/reconciliation |
| BR-DEC-013 | Does MVP receive official e-invoice data or only POS exports? | Product owner | E-invoice validation scope |
| BR-DEC-014 | What retention schedule applies to imported source files and audit evidence? | Accounting + legal/privacy owner | Storage/retention |

---

# 13. Rule change record template

Every change to an active rule must add a record using this template:

```yaml
change_id: BR-CHANGE-YYYY-NNN
rule_ids: []
change_type: new | amend | suspend | retire
reason:
legal_reference:
article_clause:
effective_from:
effective_to:
entity_scope:
source_fields:
calculation_grain:
formula_or_condition:
rounding_policy:
missing_data_behavior:
expected_behavior_change:
backward_compatibility:
golden_fixture_ids: []
accounting_approver:
approved_at:
implementation_task:
```

---

# 14. Release checklist

- [ ] Legal entity and accounting-regime applicability confirmed.
- [ ] Fiscal year and business timezone confirmed.
- [ ] Official legal sources checked for the target release date.
- [ ] All active rules have `CONFIRMED` status and an approver.
- [ ] Source workbook schemas and data dictionaries are approved.
- [ ] Formula definitions and rounding are approved.
- [ ] E-invoice scope is correctly distinguished from POS data.
- [ ] Golden tests pass with accountant-approved expected results.
- [ ] Insufficient-data cases are handled safely.
- [ ] Findings are reproducible and traceable.
- [ ] Retention, access and backup policy are approved.
- [ ] Accounting UAT is signed off.

**Release rule:** If any mandatory item is unchecked, the affected accounting/legal rule must remain disabled or the release must be blocked.
