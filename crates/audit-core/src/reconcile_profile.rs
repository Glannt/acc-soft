//! Which end-of-day field is compared with which invoice-detail field
//! (WF-003). The built-in profile is CR-001 BC02–BC05; the user may switch a
//! pair off, change its fields or add pairs. BC01 (an invoice in only one
//! source) is the join itself and always runs.

use std::collections::HashSet;

use import_engine::profile::ProfileError;
use serde::{Deserialize, Serialize};

use crate::input::{DailyRow, InvoiceInput};

/// Codes of rules that are not comparison pairs; a pair cannot take them.
pub const RESERVED_CODES: [&str; 3] = ["BC01", "DG01", "DG06"];
pub const MAX_PAIRS: usize = 20;
const MAX_TERMS: usize = 5;
const MAX_LABEL_CHARS: usize = 80;

/// An amount of the end-of-day report, summed over the document's rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportField {
    Gross,
    Discount,
    NetRevenue,
    OtherIncome,
    Vat,
    Rounding,
    ReturnFee,
    Paid,
    Debt,
}

impl ReportField {
    pub const ALL: [Self; 9] = [
        Self::Gross,
        Self::Discount,
        Self::NetRevenue,
        Self::OtherIncome,
        Self::Vat,
        Self::Rounding,
        Self::ReturnFee,
        Self::Paid,
        Self::Debt,
    ];

    /// Key used in the stored JSON.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gross => "gross",
            Self::Discount => "discount",
            Self::NetRevenue => "net_revenue",
            Self::OtherIncome => "other_income",
            Self::Vat => "vat",
            Self::Rounding => "rounding",
            Self::ReturnFee => "return_fee",
            Self::Paid => "paid",
            Self::Debt => "debt",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Gross => "Tổng tiền hàng",
            Self::Discount => "Giảm giá",
            Self::NetRevenue => "Doanh thu",
            Self::OtherIncome => "Thu khác",
            Self::Vat => "VAT",
            Self::Rounding => "Làm tròn",
            Self::ReturnFee => "Phí trả hàng",
            Self::Paid => "Thực thu",
            Self::Debt => "Ghi nợ",
        }
    }

    #[must_use]
    pub fn pick(self, row: &DailyRow) -> Option<i64> {
        match self {
            Self::Gross => row.gross,
            Self::Discount => row.discount,
            Self::NetRevenue => row.net_revenue,
            Self::OtherIncome => row.other_income,
            Self::Vat => row.vat,
            Self::Rounding => row.rounding,
            Self::ReturnFee => row.return_fee,
            Self::Paid => row.paid,
            Self::Debt => row.debt,
        }
    }
}

/// An amount of one invoice in the invoice-detail export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetailField {
    Gross,
    Discount,
    OtherIncome,
    Payable,
    Paid,
    /// `Khách cần trả − Khách đã trả`.
    Debt,
}

impl DetailField {
    pub const ALL: [Self; 6] = [
        Self::Gross,
        Self::Discount,
        Self::OtherIncome,
        Self::Payable,
        Self::Paid,
        Self::Debt,
    ];

    /// Key used in the stored JSON.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gross => "gross",
            Self::Discount => "discount",
            Self::OtherIncome => "other_income",
            Self::Payable => "payable",
            Self::Paid => "paid",
            Self::Debt => "debt",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Gross => "Tổng tiền hàng",
            Self::Discount => "Giảm giá hóa đơn",
            Self::OtherIncome => "Thu khác",
            Self::Payable => "Khách cần trả",
            Self::Paid => "Khách đã trả",
            Self::Debt => "Còn nợ (cần trả − đã trả)",
        }
    }

    #[must_use]
    pub fn pick(self, invoice: &InvoiceInput) -> Option<i64> {
        match self {
            Self::Gross => invoice.gross,
            Self::Discount => invoice.discount,
            Self::OtherIncome => invoice.other_income,
            Self::Payable => invoice.payable,
            Self::Paid => invoice.paid,
            Self::Debt => invoice.debt,
        }
    }
}

/// One report amount in a sum; `negate` flips its sign (the report prints
/// discounts negative while the detail export prints them positive).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportTerm {
    pub field: ReportField,
    #[serde(default)]
    pub negate: bool,
}

/// “Σ report terms must equal the detail field”, per invoice code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComparisonPair {
    /// Rule code stored on findings (`BC02`, or the user's own such as `NO01`).
    pub code: String,
    pub label: String,
    pub enabled: bool,
    pub report: Vec<ReportTerm>,
    pub detail: DetailField,
}

/// Stored in `mapping_profile` with kind `RECONCILE`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconcileProfile {
    pub pairs: Vec<ComparisonPair>,
}

fn pair(
    code: &str,
    label: &str,
    report: &[(ReportField, bool)],
    detail: DetailField,
) -> ComparisonPair {
    ComparisonPair {
        code: code.to_string(),
        label: label.to_string(),
        enabled: true,
        report: report
            .iter()
            .map(|&(field, negate)| ReportTerm { field, negate })
            .collect(),
        detail,
    }
}

impl Default for ReconcileProfile {
    /// CR-001 BC02–BC05.
    fn default() -> Self {
        Self {
            pairs: vec![
                pair(
                    "BC02",
                    "Tổng tiền hàng",
                    &[(ReportField::Gross, false)],
                    DetailField::Gross,
                ),
                pair(
                    "BC03",
                    "Giảm giá hóa đơn",
                    &[(ReportField::Discount, true)],
                    DetailField::Discount,
                ),
                pair(
                    "BC04",
                    "Khách cần trả (Doanh thu + Thu khác)",
                    &[
                        (ReportField::NetRevenue, false),
                        (ReportField::OtherIncome, false),
                    ],
                    DetailField::Payable,
                ),
                pair(
                    "BC05",
                    "Thực thu / Khách đã trả",
                    &[(ReportField::Paid, false)],
                    DetailField::Paid,
                ),
            ],
        }
    }
}

fn valid_code(code: &str) -> bool {
    let mut chars = code.chars();
    matches!(chars.next(), Some(first) if first.is_ascii_uppercase())
        && (2..=10).contains(&code.len())
        && chars.all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit())
}

impl ComparisonPair {
    /// Σ of the report terms over the document's rows, or `None` when any
    /// term has no value on any row (a blank is never taken as 0).
    #[must_use]
    pub fn report_total(&self, rows: &[DailyRow]) -> Option<i64> {
        self.report.iter().try_fold(0_i64, |total, term| {
            let amount = rows
                .iter()
                .filter_map(|row| term.field.pick(row))
                .fold(None, |sum: Option<i64>, value| {
                    Some(sum.unwrap_or(0) + value)
                })?;
            Some(total + if term.negate { -amount } else { amount })
        })
    }
}

impl ReconcileProfile {
    /// Checks codes, labels and terms.
    ///
    /// # Errors
    ///
    /// Every problem found, each with a stable code.
    pub fn validate(&self) -> Result<(), Vec<ProfileError>> {
        let mut errors = Vec::new();
        if self.pairs.len() > MAX_PAIRS {
            errors.push(ProfileError::new(
                "PAIRS_TOO_MANY",
                format!("Tối đa {MAX_PAIRS} cặp đối soát."),
            ));
        }
        let mut codes = HashSet::new();
        for (index, pair) in self.pairs.iter().enumerate() {
            let at = format!("Cặp thứ {} ({})", index + 1, pair.code);
            if !valid_code(&pair.code) {
                errors.push(ProfileError::new(
                    "PAIR_CODE_INVALID",
                    format!(
                        "{at}: mã phải gồm 2–10 chữ in hoa hoặc số, bắt đầu bằng chữ (vd. NO01)."
                    ),
                ));
            } else if RESERVED_CODES.contains(&pair.code.as_str()) {
                errors.push(ProfileError::new(
                    "PAIR_CODE_RESERVED",
                    format!("{at}: mã {} đã dùng cho quy tắc khác.", pair.code),
                ));
            }
            if !codes.insert(pair.code.as_str()) {
                errors.push(ProfileError::new(
                    "PAIR_CODE_DUPLICATE",
                    format!("{at}: mã {} bị trùng.", pair.code),
                ));
            }
            let label = pair.label.trim();
            if label.is_empty() {
                errors.push(ProfileError::new(
                    "PAIR_LABEL_BLANK",
                    format!("{at}: chưa đặt tên."),
                ));
            } else if label.chars().count() > MAX_LABEL_CHARS {
                errors.push(ProfileError::new(
                    "PAIR_LABEL_TOO_LONG",
                    format!("{at}: tên dài quá {MAX_LABEL_CHARS} ký tự."),
                ));
            }
            if pair.report.is_empty() {
                errors.push(ProfileError::new(
                    "PAIR_TERMS_EMPTY",
                    format!("{at}: chưa chọn trường nào của báo cáo cuối ngày."),
                ));
            } else if pair.report.len() > MAX_TERMS {
                errors.push(ProfileError::new(
                    "PAIR_TERMS_TOO_MANY",
                    format!("{at}: tối đa {MAX_TERMS} trường cộng lại."),
                ));
            }
            let mut fields = HashSet::new();
            if pair.report.iter().any(|term| !fields.insert(term.field)) {
                errors.push(ProfileError::new(
                    "PAIR_TERM_DUPLICATE",
                    format!("{at}: một trường của báo cáo được chọn hai lần."),
                ));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}
