# Golden expected results

Expected outputs approved by the accountant (`AGENTS.md` §9.2, `plan.md` §12.2, task DISC-012).

- One directory per case: `tests/golden/<case-id>/` with a `manifest.json` (same format as `tests/fixtures/`) plus:
  - `status`: `DRAFT` or `APPROVED`;
  - for `APPROVED`: `owner`, `approval_ref` (decision or change-record id) and `approved_at` (`YYYY-MM-DD`).
- Only `APPROVED` cases may be used as acceptance criteria. Unlabelled data is never a golden result.
- Never edit an expected value to make a test pass. A changed expected result needs a business-rule change record and accountant approval, then a new `version`.
- No golden case exists yet: they depend on DISC-012.
