//! WF-113 (CR-010 §6.4): the operators a criteria set may use, as closed
//! enums. No database table: each value carries its own catalog entry
//! (symbol, Vietnamese name, operand count, column types, blank default),
//! and the UI reads the list through `list_operators`. A definition names an
//! operator by its JSON code (`"GTE"`, `"ADD"`); an unknown code fails to
//! parse, so configuration cannot add an operator (AGENTS.md §5).
//!
//! How each operator evaluates is WF-109 (text) and WF-114 (comparison,
//! arithmetic); this module only names them.

use import_engine::source_schema::ColumnType;
use serde::{Deserialize, Serialize};

use crate::criteria::OnMissing;

/// Most decimal places a rounded division may keep (CR-010 §6.2.1).
pub const MAX_ROUNDING_SCALE: u8 = 6;

const NUMBERS: &[ColumnType] = &[ColumnType::Money, ColumnType::Quantity, ColumnType::Percent];
const ORDERED: &[ColumnType] = &[
    ColumnType::Money,
    ColumnType::Quantity,
    ColumnType::Percent,
    ColumnType::DateTime,
];
const DATES: &[ColumnType] = &[ColumnType::DateTime];
const TEXTS: &[ColumnType] = &[ColumnType::Text, ColumnType::Code];
const ALL: &[ColumnType] = &[
    ColumnType::Text,
    ColumnType::Code,
    ColumnType::Money,
    ColumnType::Quantity,
    ColumnType::Percent,
    ColumnType::DateTime,
];

/// Comparison (CR-010 §6.1). Both sides are of one kind: money with money,
/// number with number, date with date (AGENTS.md §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CompareOp {
    Eq,
    Ne,
    Gt,
    Gte,
    Lt,
    Lte,
    /// Inclusive at both ends.
    Between,
    /// CR-044 §5.1: two date-times of the same calendar day.
    SameDay,
    OtherDay,
}

/// Arithmetic on exact numbers (CR-010 §6.2). A division carries its
/// [`Rounding`] beside it in the expression, not in the operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ArithOp {
    Add,
    Sub,
    Mul,
    Div,
    Abs,
}

/// Text matching (CR-010 §5.1). Case-insensitive and trimmed by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TextOp {
    TextEq,
    TextNe,
    StartsWith,
    EndsWith,
    Contains,
    NotContains,
    InList,
    ContainsKeyword,
    /// `*` any run of characters, `?` one character, `\` escapes.
    Matches,
}

/// Whether a cell has a value; any column type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PresenceOp {
    HasValue,
    IsEmpty,
}

/// How a division rounds, chosen by the user (CR-010 §6.2.1, owner
/// 08/12/2026). `None` keeps the exact quotient. `Down` / `Up` go to the
/// smaller / larger number at `scale` decimals, negatives included, like
/// Excel FLOOR / CEILING.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Rounding {
    None,
    Down { scale: u8 },
    Up { scale: u8 },
}

impl Rounding {
    /// The decimal places are within `0..=MAX_ROUNDING_SCALE`.
    #[must_use]
    pub fn is_valid(self) -> bool {
        match self {
            Self::None => true,
            Self::Down { scale } | Self::Up { scale } => scale <= MAX_ROUNDING_SCALE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Family {
    Comparison,
    Arithmetic,
    TextMatch,
    Presence,
}

/// One catalog entry, as `list_operators` returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperatorInfo {
    /// The JSON code a definition uses.
    pub code: &'static str,
    pub family: Family,
    pub symbol: &'static str,
    pub name: &'static str,
    /// Operands besides the column (`BETWEEN`: 2; `ABS`, presence: 0).
    pub operands: u8,
    /// Column types it applies to.
    pub types: &'static [ColumnType],
    /// What a blank cell gives when the author chose nothing (CR-010 §5.3).
    pub blank: OnMissing,
}

const fn info(
    code: &'static str,
    family: Family,
    symbol: &'static str,
    name: &'static str,
    operands: u8,
    types: &'static [ColumnType],
    blank: OnMissing,
) -> OperatorInfo {
    OperatorInfo {
        code,
        family,
        symbol,
        name,
        operands,
        types,
        blank,
    }
}

impl CompareOp {
    pub const ALL: [Self; 9] = [
        Self::Eq,
        Self::Ne,
        Self::Gt,
        Self::Gte,
        Self::Lt,
        Self::Lte,
        Self::Between,
        Self::SameDay,
        Self::OtherDay,
    ];

    #[must_use]
    pub const fn info(self) -> OperatorInfo {
        use Family::Comparison as F;
        use OnMissing::Unknown as U;
        match self {
            Self::Eq => info("EQ", F, "=", "bằng", 1, ORDERED, U),
            Self::Ne => info("NE", F, "≠", "khác", 1, ORDERED, U),
            Self::Gt => info("GT", F, ">", "lớn hơn", 1, ORDERED, U),
            Self::Gte => info("GTE", F, "≥", "lớn hơn hoặc bằng", 1, ORDERED, U),
            Self::Lt => info("LT", F, "<", "nhỏ hơn", 1, ORDERED, U),
            Self::Lte => info("LTE", F, "≤", "nhỏ hơn hoặc bằng", 1, ORDERED, U),
            Self::Between => info(
                "BETWEEN",
                F,
                "[a, b]",
                "trong khoảng (gồm hai đầu)",
                2,
                ORDERED,
                U,
            ),
            Self::SameDay => info("SAME_DAY", F, "cùng ngày", "cùng ngày", 1, DATES, U),
            Self::OtherDay => info("OTHER_DAY", F, "khác ngày", "khác ngày", 1, DATES, U),
        }
    }
}

impl ArithOp {
    pub const ALL: [Self; 5] = [Self::Add, Self::Sub, Self::Mul, Self::Div, Self::Abs];

    #[must_use]
    pub const fn info(self) -> OperatorInfo {
        use Family::Arithmetic as F;
        use OnMissing::Unknown as U;
        match self {
            Self::Add => info("ADD", F, "+", "cộng", 1, NUMBERS, U),
            Self::Sub => info("SUB", F, "−", "trừ", 1, NUMBERS, U),
            Self::Mul => info("MUL", F, "×", "nhân", 1, NUMBERS, U),
            Self::Div => info("DIV", F, "÷", "chia", 1, NUMBERS, U),
            Self::Abs => info("ABS", F, "|x|", "giá trị tuyệt đối", 0, NUMBERS, U),
        }
    }
}

impl TextOp {
    pub const ALL: [Self; 9] = [
        Self::TextEq,
        Self::TextNe,
        Self::StartsWith,
        Self::EndsWith,
        Self::Contains,
        Self::NotContains,
        Self::InList,
        Self::ContainsKeyword,
        Self::Matches,
    ];

    #[must_use]
    pub const fn info(self) -> OperatorInfo {
        use Family::TextMatch as F;
        use OnMissing::Unknown as U;
        match self {
            Self::TextEq => info("TEXT_EQ", F, "=", "bằng", 1, TEXTS, U),
            Self::TextNe => info("TEXT_NE", F, "≠", "khác", 1, TEXTS, U),
            Self::StartsWith => info("STARTS_WITH", F, "bắt đầu", "bắt đầu bằng", 1, TEXTS, U),
            Self::EndsWith => info("ENDS_WITH", F, "kết thúc", "kết thúc bằng", 1, TEXTS, U),
            Self::Contains => info("CONTAINS", F, "chứa", "có chứa", 1, TEXTS, U),
            Self::NotContains => info("NOT_CONTAINS", F, "không chứa", "không chứa", 1, TEXTS, U),
            Self::InList => info("IN_LIST", F, "∈", "là một trong", 1, TEXTS, U),
            Self::ContainsKeyword => info(
                "CONTAINS_KEYWORD",
                F,
                "từ khóa",
                "chứa từ khóa (nguyên từ)",
                1,
                TEXTS,
                U,
            ),
            Self::Matches => info("MATCHES", F, "mẫu", "khớp mẫu (* và ?)", 1, TEXTS, U),
        }
    }
}

impl PresenceOp {
    pub const ALL: [Self; 2] = [Self::HasValue, Self::IsEmpty];

    #[must_use]
    pub const fn info(self) -> OperatorInfo {
        use Family::Presence as F;
        match self {
            Self::HasValue => info("HAS_VALUE", F, "có", "có giá trị", 0, ALL, OnMissing::False),
            Self::IsEmpty => info("IS_EMPTY", F, "trống", "trống", 0, ALL, OnMissing::True),
        }
    }
}

/// Every operator, in the order the UI lists them.
#[must_use]
pub fn catalog() -> Vec<OperatorInfo> {
    CompareOp::ALL
        .iter()
        .map(|op| op.info())
        .chain(ArithOp::ALL.iter().map(|op| op.info()))
        .chain(TextOp::ALL.iter().map(|op| op.info()))
        .chain(PresenceOp::ALL.iter().map(|op| op.info()))
        .collect()
}

/// WF-109 (CR-010 §5.1): most values in one text-match cell, and most
/// characters in one value.
pub const MAX_MATCH_VALUES: usize = 20;
pub const MAX_MATCH_CHARS: usize = 40;

/// One element of a `MATCHES` pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token {
    Char(char),
    /// `?`: exactly one character.
    One,
    /// `*`: any run of characters, empty included.
    Run,
}

/// A `MATCHES` pattern could not be read: a `\` not followed by `*`, `?`
/// or `\`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatternError;

fn tokens(pattern: &str) -> Result<Vec<Token>, PatternError> {
    let mut out = Vec::new();
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        out.push(match c {
            '*' => Token::Run,
            '?' => Token::One,
            '\\' => match chars.next() {
                Some(escaped @ ('*' | '?' | '\\')) => Token::Char(escaped),
                _ => return Err(PatternError),
            },
            other => Token::Char(other),
        });
    }
    Ok(out)
}

/// Checks a `MATCHES` pattern (escapes only).
///
/// # Errors
///
/// A `\` not followed by `*`, `?` or `\`.
pub fn check_pattern(pattern: &str) -> Result<(), PatternError> {
    tokens(pattern).map(|_| ())
}

/// Wildcard match without backtracking blow-up: at most
/// `text.len() × pattern.len()` steps (AGENTS.md §5).
fn wildcard(pattern: &[Token], text: &[char]) -> bool {
    let (mut p, mut t) = (0, 0);
    // Last `*` seen and the text position it was tried at.
    let mut star: Option<(usize, usize)> = None;
    while t < text.len() {
        match pattern.get(p) {
            Some(Token::Char(c)) if *c == text[t] => (p, t) = (p + 1, t + 1),
            Some(Token::One) => (p, t) = (p + 1, t + 1),
            Some(Token::Run) => {
                star = Some((p, t));
                p += 1;
            }
            _ => match star {
                Some((sp, st)) => {
                    star = Some((sp, st + 1));
                    (p, t) = (sp + 1, st + 1);
                }
                None => return false,
            },
        }
    }
    pattern[p..].iter().all(|token| *token == Token::Run)
}

/// Spaces trimmed and collapsed; lower case unless `case_sensitive`.
fn fold(text: &str, case_sensitive: bool) -> String {
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if case_sensitive {
        joined
    } else {
        joined.to_lowercase()
    }
}

/// WF-109 (CR-010 §5.1): whether a text cell passes `op` with `values`.
/// The positive operators hold when one value matches; `TEXT_NE` and
/// `NOT_CONTAINS` hold when none does. `criteria` keeps its own tests for
/// `IN_LIST` and `CONTAINS_KEYWORD` (whole words); here they are plain
/// equality and substring.
///
/// # Errors
///
/// A value of `MATCHES` is not a valid pattern (checked when saving).
pub fn text_matches(
    op: TextOp,
    values: &[String],
    case_sensitive: bool,
    cell: &str,
) -> Result<bool, PatternError> {
    let cell = fold(cell, case_sensitive);
    let mut any = false;
    for value in values {
        let value = fold(value, case_sensitive);
        let hit = match op {
            TextOp::TextEq | TextOp::TextNe | TextOp::InList => cell == value,
            TextOp::StartsWith => cell.starts_with(&value),
            TextOp::EndsWith => cell.ends_with(&value),
            TextOp::Contains | TextOp::NotContains | TextOp::ContainsKeyword => {
                cell.contains(&value)
            }
            TextOp::Matches => {
                let text: Vec<char> = cell.chars().collect();
                wildcard(&tokens(&value)?, &text)
            }
        };
        any |= hit;
    }
    Ok(match op {
        TextOp::TextNe | TextOp::NotContains => !any,
        _ => any,
    })
}
