//! WF-114 (CR-010 §6.1–6.3): comparisons whose sides are a column, a
//! constant or an arithmetic expression of columns, on exact numbers.
//!
//! Numbers are exact fractions (`i128` numerator / denominator), never
//! binary floating point (AGENTS.md §4). `+ − ×` never round; a division
//! carries the user's [`Rounding`] and rounds right there (CR-010 §6.2.1).
//! An overflow, a division by zero, an invalid cell or a cell of the wrong
//! type makes the comparison unknown, never a wrong number. A blank cell
//! is left to the criterion's `on_missing` (default unknown); it is never
//! read as zero (owner 08/12/2026).
//!
//! Kinds: money with money, number with number, date with date (AGENTS.md
//! §7). A constant takes the kind of the other side. Money × money and
//! number ÷ money are refused. Dates are compared column with column only.

use std::cmp::Ordering;

use chrono::NaiveDateTime;
use import_engine::source_schema::ColumnType;
use import_engine::source_table::CellValue;
use serde::{Deserialize, Serialize};

use crate::operators::{ArithOp, CompareOp, Rounding};

/// Nesting of arithmetic (`(a + b) × c` is 2).
pub const MAX_EXPR_DEPTH: usize = 3;
/// Columns and constants on all sides of one comparison.
pub const MAX_EXPR_LEAVES: usize = 8;
/// Digits of one constant.
const MAX_DIGITS: usize = 30;

/// One side of a comparison.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Operand {
    Column {
        column: String,
    },
    Const {
        #[serde(rename = "const")]
        value: String,
    },
    Arith {
        op: ArithOp,
        left: Box<Operand>,
        /// Absent for `ABS` only.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        right: Option<Box<Operand>>,
        /// Required for `DIV` only.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rounding: Option<Rounding>,
    },
}

/// An exact fraction, reduced, with a positive denominator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Exact {
    n: i128,
    d: i128,
}

const fn gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.abs()
}

impl Exact {
    fn new(n: i128, d: i128) -> Option<Self> {
        if d == 0 {
            return None;
        }
        let g = gcd(n, d).max(1);
        let sign = if d < 0 { -1 } else { 1 };
        Some(Self {
            n: n.checked_div(g)?.checked_mul(sign)?,
            d: d.checked_div(g)?.checked_mul(sign)?,
        })
    }

    /// `125000`, `-12.5`: digits with an optional `-` and one `.`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (negative, digits) = text
            .strip_prefix('-')
            .map_or((false, text), |rest| (true, rest));
        let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
        let plain = |part: &str| part.chars().all(|c| c.is_ascii_digit());
        if whole.is_empty()
            || !plain(whole)
            || !plain(fraction)
            || (digits.contains('.') && fraction.is_empty())
            || whole.len() + fraction.len() > MAX_DIGITS
        {
            return None;
        }
        let mantissa: i128 = format!("{whole}{fraction}").parse().ok()?;
        let scale = 10_i128.checked_pow(u32::try_from(fraction.len()).ok()?)?;
        Self::new(if negative { -mantissa } else { mantissa }, scale)
    }

    #[must_use]
    pub fn plus(self, other: Self) -> Option<Self> {
        Self::new(
            self.n
                .checked_mul(other.d)?
                .checked_add(other.n.checked_mul(self.d)?)?,
            self.d.checked_mul(other.d)?,
        )
    }

    #[must_use]
    pub fn minus(self, other: Self) -> Option<Self> {
        self.plus(Self {
            n: other.n.checked_neg()?,
            d: other.d,
        })
    }

    #[must_use]
    pub fn times(self, other: Self) -> Option<Self> {
        Self::new(self.n.checked_mul(other.n)?, self.d.checked_mul(other.d)?)
    }

    /// `None` when dividing by zero.
    #[must_use]
    pub fn over(self, other: Self) -> Option<Self> {
        Self::new(self.n.checked_mul(other.d)?, self.d.checked_mul(other.n)?)
    }

    #[must_use]
    pub fn abs(self) -> Option<Self> {
        Some(Self {
            n: self.n.checked_abs()?,
            d: self.d,
        })
    }

    /// `DOWN` / `UP` go to the smaller / larger number at `scale` decimals,
    /// negatives included (Excel FLOOR / CEILING, owner 08/12/2026).
    #[must_use]
    pub fn round(self, rounding: Rounding) -> Option<Self> {
        let (scale, up) = match rounding {
            Rounding::None => return Some(self),
            Rounding::Down { scale } => (scale, false),
            Rounding::Up { scale } => (scale, true),
        };
        let p = 10_i128.checked_pow(u32::from(scale))?;
        let scaled = self.n.checked_mul(p)?;
        let floor = |n: i128| n.checked_div_euclid(self.d);
        let whole = if up {
            floor(scaled.checked_neg()?)?.checked_neg()?
        } else {
            floor(scaled)?
        };
        Self::new(whole, p)
    }

    #[must_use]
    pub fn compare(self, other: Self) -> Option<Ordering> {
        Some(
            self.n
                .checked_mul(other.d)?
                .cmp(&other.n.checked_mul(self.d)?),
        )
    }
}

/// What a side gives for one record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Value {
    Num(Exact),
    Date(NaiveDateTime),
}

/// Why a side gave no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoValue {
    /// A cell it reads is blank: the criterion's `on_missing` decides.
    Blank,
    /// Invalid cell, wrong type, overflow or division by zero: unknown.
    Unknown,
}

/// The kind of a side, for type checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Money,
    Number,
    Date,
    /// A constant (or constants only): takes the kind of the other side.
    Literal,
}

const fn kind_of(data_type: ColumnType) -> Option<Kind> {
    match data_type {
        ColumnType::Money => Some(Kind::Money),
        ColumnType::Quantity | ColumnType::Percent => Some(Kind::Number),
        ColumnType::DateTime => Some(Kind::Date),
        ColumnType::Text | ColumnType::Code => None,
    }
}

impl Operand {
    /// Arithmetic levels below and including this one.
    #[must_use]
    pub fn depth(&self) -> usize {
        match self {
            Self::Column { .. } | Self::Const { .. } => 0,
            Self::Arith { left, right, .. } => {
                1 + left.depth().max(right.as_ref().map_or(0, |r| r.depth()))
            }
        }
    }

    /// Columns and constants it reads.
    #[must_use]
    pub fn leaves(&self) -> usize {
        match self {
            Self::Column { .. } | Self::Const { .. } => 1,
            Self::Arith { left, right, .. } => {
                left.leaves() + right.as_ref().map_or(0, |r| r.leaves())
            }
        }
    }

    /// The columns it reads, in order, each once.
    pub fn columns<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Self::Column { column } => {
                if !out.contains(&column.as_str()) {
                    out.push(column);
                }
            }
            Self::Const { .. } => {}
            Self::Arith { left, right, .. } => {
                left.columns(out);
                if let Some(right) = right {
                    right.columns(out);
                }
            }
        }
    }

    /// Checks that need no columns: constants, operand count, rounding.
    ///
    /// # Errors
    ///
    /// A Vietnamese description of the first problem.
    pub fn check_structure(&self) -> Result<(), String> {
        match self {
            Self::Column { column } if column.trim().is_empty() => Err("chưa chọn cột".into()),
            Self::Column { .. } => Ok(()),
            Self::Const { value } => Exact::parse(value).map(|_| ()).ok_or_else(|| {
                format!("số “{value}” viết dạng 125000 hoặc 12.5 (dấu chấm thập phân)")
            }),
            Self::Arith {
                op,
                left,
                right,
                rounding,
            } => {
                left.check_structure()?;
                match (op, right) {
                    (ArithOp::Abs, Some(_)) => return Err("giá trị tuyệt đối chỉ có một vế".into()),
                    (ArithOp::Abs, None) => {}
                    (_, None) => return Err(format!("phép {} cần hai vế", op.info().symbol)),
                    (_, Some(right)) => right.check_structure()?,
                }
                match (op, rounding) {
                    (ArithOp::Div, None) => Err("phép chia cần chọn cách làm tròn".into()),
                    (ArithOp::Div, Some(r)) if !r.is_valid() => {
                        Err("làm tròn tới 0–6 chữ số lẻ".into())
                    }
                    (_, Some(_)) if *op != ArithOp::Div => {
                        Err("chỉ phép chia mới có cách làm tròn".into())
                    }
                    _ => Ok(()),
                }
            }
        }
    }

    fn kind(&self, find: &dyn Fn(&str) -> Option<ColumnType>) -> Result<Kind, String> {
        match self {
            Self::Column { column } => {
                let data_type =
                    find(column).ok_or_else(|| format!("cột “{column}” không có trong bảng"))?;
                kind_of(data_type)
                    .ok_or_else(|| format!("cột “{column}” không phải tiền, số hay ngày"))
            }
            Self::Const { .. } => Ok(Kind::Literal),
            Self::Arith {
                op, left, right, ..
            } => {
                let l = left.kind(find)?;
                let r = match right {
                    Some(right) => right.kind(find)?,
                    None => Kind::Literal,
                };
                if l == Kind::Date || r == Kind::Date {
                    return Err("không tính toán với ngày".into());
                }
                let number = |k: Kind| if k == Kind::Literal { Kind::Number } else { k };
                match op {
                    ArithOp::Abs => Ok(l),
                    ArithOp::Add | ArithOp::Sub => unify(l, r).ok_or_else(|| {
                        "cộng / trừ cần hai vế cùng loại (tiền với tiền, số với số)".into()
                    }),
                    ArithOp::Mul => match (number(l), number(r)) {
                        (Kind::Money, Kind::Money) => Err("không nhân tiền với tiền".into()),
                        (Kind::Money, _) | (_, Kind::Money) => Ok(Kind::Money),
                        _ if l == Kind::Literal && r == Kind::Literal => Ok(Kind::Literal),
                        _ => Ok(Kind::Number),
                    },
                    ArithOp::Div => match (number(l), number(r)) {
                        (Kind::Money, Kind::Money) => Ok(Kind::Number),
                        (Kind::Money, _) => Ok(Kind::Money),
                        (_, Kind::Money) => Err("không chia số cho tiền".into()),
                        _ if l == Kind::Literal && r == Kind::Literal => Ok(Kind::Literal),
                        _ => Ok(Kind::Number),
                    },
                }
            }
        }
    }

    /// The side's value for one record: `keys[i]` is the column of `cells[i]`;
    /// a column not given is blank.
    ///
    /// # Errors
    ///
    /// No value: a blank cell, or unknown (see [`NoValue`]).
    pub fn value(&self, keys: &[&str], cells: &[&CellValue]) -> Result<Value, NoValue> {
        match self {
            Self::Column { column } => match keys
                .iter()
                .position(|k| k == column)
                .and_then(|i| cells.get(i).copied())
                .unwrap_or(&CellValue::Missing)
            {
                CellValue::Missing => Err(NoValue::Blank),
                CellValue::Money(amount) => Ok(Value::Num(
                    Exact::new(i128::from(*amount), 1).ok_or(NoValue::Unknown)?,
                )),
                CellValue::Decimal(text) => {
                    Exact::parse(text).map(Value::Num).ok_or(NoValue::Unknown)
                }
                CellValue::DateTime(at) => Ok(Value::Date(*at)),
                CellValue::Text(_) | CellValue::Invalid(_) => Err(NoValue::Unknown),
            },
            Self::Const { value } => Exact::parse(value).map(Value::Num).ok_or(NoValue::Unknown),
            Self::Arith {
                op,
                left,
                right,
                rounding,
            } => {
                // A blank anywhere wins over unknown, so `on_missing` can apply.
                let l = left.value(keys, cells);
                let r = right.as_ref().map(|r| r.value(keys, cells)).transpose();
                if l == Err(NoValue::Blank) || r == Err(NoValue::Blank) {
                    return Err(NoValue::Blank);
                }
                let Ok(Value::Num(l)) = l else {
                    return Err(NoValue::Unknown);
                };
                let r = match r {
                    Ok(None) => None,
                    Ok(Some(Value::Num(r))) => Some(r),
                    _ => return Err(NoValue::Unknown),
                };
                let result = match (op, r) {
                    (ArithOp::Abs, _) => l.abs(),
                    (ArithOp::Add, Some(r)) => l.plus(r),
                    (ArithOp::Sub, Some(r)) => l.minus(r),
                    (ArithOp::Mul, Some(r)) => l.times(r),
                    (ArithOp::Div, Some(r)) => l
                        .over(r)
                        .and_then(|q| q.round(rounding.unwrap_or(Rounding::None))),
                    (_, None) => None,
                };
                result.map(Value::Num).ok_or(NoValue::Unknown)
            }
        }
    }
}

/// Same kind, or a constant taking the other side's kind (not a date).
fn unify(a: Kind, b: Kind) -> Option<Kind> {
    match (a, b) {
        (Kind::Literal, Kind::Date) | (Kind::Date, Kind::Literal) => None,
        (Kind::Literal, other) | (other, Kind::Literal) => Some(other),
        _ if a == b => Some(a),
        _ => None,
    }
}

/// Type check of a whole comparison: every side is of one kind.
///
/// # Errors
///
/// A Vietnamese description of the first problem.
pub fn check_types(
    op: CompareOp,
    left: &Operand,
    right: &Operand,
    high: Option<&Operand>,
    find: &dyn Fn(&str) -> Option<ColumnType>,
) -> Result<(), String> {
    let mut kind = left.kind(find)?;
    for side in std::iter::once(right).chain(high) {
        kind = unify(kind, side.kind(find)?)
            .ok_or("hai vế cần cùng loại: tiền với tiền, số với số, ngày với ngày")?;
    }
    if kind == Kind::Literal {
        return Err("cần ít nhất một cột".into());
    }
    if matches!(op, CompareOp::SameDay | CompareOp::OtherDay) && kind != Kind::Date {
        return Err("cùng ngày / khác ngày chỉ so hai cột ngày giờ".into());
    }
    Ok(())
}

/// The comparison on values; `None` when they cannot be compared.
#[must_use]
pub fn compare(op: CompareOp, left: Value, right: Value, high: Option<Value>) -> Option<bool> {
    let order = |a: Value, b: Value| match (a, b) {
        (Value::Num(a), Value::Num(b)) => a.compare(b),
        (Value::Date(a), Value::Date(b)) => Some(a.cmp(&b)),
        _ => None,
    };
    let same_day = || match (left, right) {
        (Value::Date(a), Value::Date(b)) => Some(a.date() == b.date()),
        _ => None,
    };
    let o = order(left, right)?;
    Some(match op {
        CompareOp::SameDay => same_day()?,
        CompareOp::OtherDay => !same_day()?,
        CompareOp::Eq => o == Ordering::Equal,
        CompareOp::Ne => o != Ordering::Equal,
        CompareOp::Gt => o == Ordering::Greater,
        CompareOp::Gte => o != Ordering::Less,
        CompareOp::Lt => o == Ordering::Less,
        CompareOp::Lte => o != Ordering::Greater,
        CompareOp::Between => o != Ordering::Less && order(left, high?)? != Ordering::Greater,
    })
}
