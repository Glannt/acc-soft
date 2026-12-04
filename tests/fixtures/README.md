# Test fixtures

Input data for automated tests. Policy: `AGENTS.md` §6.3, §9.2 and [`docs/testing.md`](../../docs/testing.md).

- One directory per case: `tests/fixtures/<case-id>/`.
- Each case has a `manifest.json` pinning every file by SHA-256:

  ```json
  {
    "id": "invoice-detail-basic",
    "version": 1,
    "description": "Một hóa đơn, một dòng hàng, trả tiền mặt",
    "personal_data": "none",
    "files": [{ "path": "HOA DON NGAY 3.12.26.xlsx", "sha256": "…" }]
  }
  ```

- `personal_data` must be `none` or `masked`. Real KiotViet exports stay in `samples/local/` (gitignored) and are never committed here.
- Fixtures are immutable: to change one, add a new case or bump `version` in a reviewed change. `fixture_policy_test` fails on any edited, missing or unlisted file.
- Most current tests build small workbooks in code (`crates/import-engine/tests/common`), so this directory may stay empty until DISC-001/002 provide anonymised samples.
