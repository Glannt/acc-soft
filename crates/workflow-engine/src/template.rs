//! Built-in workflows.

/// "Đối soát ngày": steps 1, 2 and 4 of the owner's workflow (04/12/2026),
/// the same checks as `audit_core::repository::run_audit`. Step 3 (returns
/// file) is added when its source exists.
pub const DAILY_AUDIT: &str = include_str!("../templates/daily-audit.json");

/// "Đối soát ngày từ dữ liệu đã nhập": what the Đối soát tab runs (WF-014).
/// Same steps, reading the batches already imported for the day.
pub const DAILY_AUDIT_LEDGER: &str = include_str!("../templates/daily-audit-ledger.json");

/// Built-in workflows: stable key and definition.
pub const BUILTIN: [(&str, &str); 2] = [
    ("daily-audit-ledger", DAILY_AUDIT_LEDGER),
    ("daily-audit-files", DAILY_AUDIT),
];
