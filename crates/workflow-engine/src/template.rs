//! Built-in workflows.

/// "Đối soát ngày": steps 1, 2 and 4 of the owner's workflow (04/12/2026),
/// the same checks as `audit_core::repository::run_audit`. Step 3 (returns
/// file) is added when its source exists.
pub const DAILY_AUDIT: &str = include_str!("../templates/daily-audit.json");
