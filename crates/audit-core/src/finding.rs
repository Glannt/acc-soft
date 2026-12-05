//! Audit findings: alerts for human review, not conclusions (AGENTS.md §4).

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "ERROR",
            Self::Warning => "WARNING",
            Self::Info => "INFO",
        }
    }
}

/// One finding. Amounts are VND. `expected` is the end-of-day report value,
/// `actual` the value recomputed from the invoice detail, and
/// `difference = actual - expected`.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub rule_code: String,
    pub severity: Severity,
    pub title: String,
    pub message: String,
    pub invoice_code: Option<String>,
    /// 1-based Excel rows in the end-of-day report.
    pub daily_rows: Vec<i64>,
    /// 1-based Excel rows in the invoice-detail export.
    pub detail_rows: Vec<i64>,
    pub product_name: Option<String>,
    pub expected: Option<i64>,
    pub actual: Option<i64>,
    pub difference: Option<i64>,
    /// Extra facts kept for review (matched text, policy version, fields).
    pub evidence: Value,
}
