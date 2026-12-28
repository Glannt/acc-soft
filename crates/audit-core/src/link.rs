//! CR-044 §4 "Ghép bảng" (`table.link`): each left record with every right
//! record that meets the user's conditions. It joins data only: it never
//! picks one match and never says right or wrong.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::NaiveDateTime;
use import_engine::profile::ProfileError;
use import_engine::source_schema::{ColumnSpec, ColumnType};
use import_engine::source_table::{CellValue, SourceRow, SourceTable, TableIssue, TableRecord};
use serde::{Deserialize, Serialize};

use crate::compare::Exact;
use crate::user_steps::{FileRef, TotalSide as Side, UserTable, made};

pub const MAX_LINK_KEYS: usize = 5;
/// Records a step may give; more stops it, nothing is cut.
pub const MAX_LINK_ROWS: usize = 50_000;
/// Pairs with equal keys a step may compare: a key most records share (walk-in
/// customers) would otherwise run for minutes.
pub const MAX_LINK_PAIRS: usize = 1_000_000;
/// What a preview returns.
pub const MAX_PREVIEW_LINES: usize = 200;
pub const MAX_PREVIEW_CANDIDATES: usize = 20;

/// The values of the added "Kết quả ghép" column.
pub const FOUND: &str = "Có khớp";
pub const NOT_FOUND: &str = "Không tìm thấy";
pub const NOT_LINKED: &str = "Không ghép được";

/// The step's `link` parameter.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct TableLink {
    /// Prefix of the keys of the added columns; stays when the name changes.
    pub id: String,
    /// What the right records are to a left one ("Đơn mua mới").
    pub name: String,
    pub keys: Vec<LinkKey>,
    #[serde(default)]
    pub conditions: Vec<LinkCondition>,
    #[serde(default)]
    pub time: Option<LinkTime>,
    pub columns: Vec<LinkColumn>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LinkKey {
    pub left: String,
    pub right: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LinkCondition {
    pub left: String,
    pub op: LinkOp,
    pub right: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LinkOp {
    Eq,
    Ne,
    Gt,
    Lt,
}

impl LinkOp {
    fn label(self) -> &'static str {
        match self {
            Self::Eq => "bằng",
            Self::Ne => "khác",
            Self::Gt => "lớn hơn",
            Self::Lt => "nhỏ hơn",
        }
    }
}

/// How far the right time may be from the left one, both ends included;
/// absent = no limit on that side.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LinkTime {
    pub left: String,
    pub right: String,
    #[serde(default)]
    pub before_minutes: Option<u32>,
    #[serde(default)]
    pub after_minutes: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LinkColumn {
    pub side: Side,
    pub column: String,
    /// Key and name in the output.
    pub key: String,
    pub name: String,
}

/// Columns of these types can be compared with one another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Money,
    Number,
    Date,
}

const fn kind_of(data_type: ColumnType) -> Kind {
    match data_type {
        ColumnType::Text | ColumnType::Code => Kind::Text,
        ColumnType::Money => Kind::Money,
        ColumnType::Quantity | ColumnType::Percent => Kind::Number,
        ColumnType::DateTime => Kind::Date,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Val {
    /// Without outer spaces and case.
    Text(String),
    Num(Exact),
    Date(NaiveDateTime),
}

/// The value to compare; `None` when the cell is blank or not valid.
fn val(record: &TableRecord, key: &str) -> Option<Val> {
    match &record.cells.get(key)?.value {
        CellValue::Text(text) => {
            let text = text.trim();
            (!text.is_empty()).then(|| Val::Text(text.to_uppercase()))
        }
        CellValue::Money(amount) => Exact::parse(&amount.to_string()).map(Val::Num),
        CellValue::Decimal(text) => Exact::parse(text).map(Val::Num),
        CellValue::DateTime(at) => Some(Val::Date(*at)),
        CellValue::Missing | CellValue::Invalid(_) => None,
    }
}

fn holds(op: LinkOp, left: &Val, right: &Val) -> Option<bool> {
    let order = match (left, right) {
        (Val::Text(a), Val::Text(b)) => a.cmp(b),
        (Val::Num(a), Val::Num(b)) => a.compare(*b)?,
        (Val::Date(a), Val::Date(b)) => a.cmp(b),
        _ => return None,
    };
    Some(match op {
        LinkOp::Eq => order == Ordering::Equal,
        LinkOp::Ne => order != Ordering::Equal,
        LinkOp::Gt => order == Ordering::Greater,
        LinkOp::Lt => order == Ordering::Less,
    })
}

/// Seconds from the left to the right time.
fn seconds_between(left: Option<&Val>, right: Option<&Val>) -> Option<i64> {
    match (left?, right?) {
        (Val::Date(l), Val::Date(r)) => Some((*r - *l).num_seconds()),
        _ => None,
    }
}

impl LinkTime {
    fn allows(&self, seconds: i64) -> bool {
        self.before_minutes
            .is_none_or(|m| seconds >= -60 * i64::from(m))
            && self
                .after_minutes
                .is_none_or(|m| seconds <= 60 * i64::from(m))
    }
}

/// The cells of one record the link reads, in the order of the link.
struct Read {
    /// `None` when a key cell is blank or not valid.
    key: Option<Vec<Val>>,
    conditions: Vec<Option<Val>>,
    time: Option<Val>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Verdict {
    Match,
    /// A compared cell is blank or not valid, and nothing else says no.
    Undecided,
    No,
}

/// Every pair of records with equal keys, judged.
struct Pairs {
    left: Vec<Read>,
    right: Vec<Read>,
    by_key: HashMap<Vec<Val>, Vec<usize>>,
}

fn error(code: &'static str, message: String) -> ProfileError {
    ProfileError::new(code, message)
}

impl TableLink {
    /// The keys and names of the three added columns.
    fn added(&self) -> [(String, String, ColumnType); 3] {
        let column = |key: &str, name: &str, data_type| {
            (
                format!("{}_{key}", self.id),
                format!("{} · {name}", self.name),
                data_type,
            )
        };
        [
            column("result", "Kết quả ghép", ColumnType::Text),
            column("matches", "Số dòng khớp", ColumnType::Quantity),
            column("uses", "Số lần dùng", ColumnType::Quantity),
        ]
    }

    /// Checks the step against its two tables.
    ///
    /// # Errors
    ///
    /// Every problem found, each with a stable code.
    pub fn validate(&self, left: &UserTable, right: &UserTable) -> Result<(), Vec<ProfileError>> {
        let mut errors = Vec::new();
        if self.keys.is_empty() || self.keys.len() > MAX_LINK_KEYS {
            errors.push(error(
                "LINK_KEYS_INVALID",
                format!("Chọn 1–{MAX_LINK_KEYS} cặp cột phải bằng nhau."),
            ));
        }
        let find = |side: Side, key: &str, errors: &mut Vec<ProfileError>| {
            let (table, name) = match side {
                Side::Left => (left, "trái"),
                Side::Right => (right, "phải"),
            };
            let found = table.columns.iter().find(|c| c.key == key);
            if found.is_none() {
                errors.push(error(
                    "LINK_COLUMN_UNKNOWN",
                    format!("Bảng {name} không có cột “{key}”."),
                ));
            }
            found.map(|c| kind_of(c.data_type))
        };
        let keys = self.keys.iter().map(|k| (&k.left, &k.right, None));
        let conditions = self
            .conditions
            .iter()
            .map(|c| (&c.left, &c.right, Some(c.op)));
        for (l, r, op) in keys.chain(conditions) {
            let kinds = (
                find(Side::Left, l, &mut errors),
                find(Side::Right, r, &mut errors),
            );
            let (Some(a), Some(b)) = kinds else {
                continue;
            };
            let ordered = matches!(op, Some(LinkOp::Gt | LinkOp::Lt));
            if a != b || (ordered && a == Kind::Text) {
                errors.push(error(
                    "LINK_TYPE_MISMATCH",
                    format!(
                        "Cột “{l}” và cột “{r}” không so được: cần cùng loại, và chỉ số hoặc ngày mới có lớn hơn, nhỏ hơn."
                    ),
                ));
            }
        }
        if let Some(time) = &self.time {
            for (side, key) in [(Side::Left, &time.left), (Side::Right, &time.right)] {
                if find(side, key, &mut errors).is_some_and(|kind| kind != Kind::Date) {
                    errors.push(error(
                        "LINK_TYPE_MISMATCH",
                        format!("Lệch giờ: cột “{key}” không phải Ngày giờ."),
                    ));
                }
            }
        }
        let added = self.added();
        let mut keys = HashSet::new();
        let mut names = HashSet::new();
        let columns = self.columns.iter().map(|c| (&c.key, &c.name));
        for (key, name) in columns.chain(added.iter().map(|(key, name, _)| (key, name))) {
            if !keys.insert(key.clone()) || !names.insert(name.trim().to_lowercase()) {
                errors.push(error(
                    "LINK_COLUMN_DUPLICATE",
                    format!("Hai cột lấy ra cùng tên “{name}”."),
                ));
            }
        }
        for c in &self.columns {
            find(c.side, &c.column, &mut errors);
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn read(&self, table: &UserTable, side: Side) -> Vec<Read> {
        let pick = |l: &'_ String, r: &'_ String| match side {
            Side::Left => l.clone(),
            Side::Right => r.clone(),
        };
        let keys: Vec<String> = self.keys.iter().map(|k| pick(&k.left, &k.right)).collect();
        let conditions: Vec<String> = self
            .conditions
            .iter()
            .map(|c| pick(&c.left, &c.right))
            .collect();
        let time = self.time.as_ref().map(|t| pick(&t.left, &t.right));
        table
            .table
            .records
            .iter()
            .map(|record| Read {
                key: keys.iter().map(|key| val(record, key)).collect(),
                conditions: conditions.iter().map(|key| val(record, key)).collect(),
                time: time.as_ref().and_then(|key| val(record, key)),
            })
            .collect()
    }

    fn pairs(&self, left: &UserTable, right: &UserTable) -> Pairs {
        let right = self.read(right, Side::Right);
        let mut by_key: HashMap<Vec<Val>, Vec<usize>> = HashMap::new();
        for (index, read) in right.iter().enumerate() {
            if let Some(key) = &read.key {
                by_key.entry(key.clone()).or_default().push(index);
            }
        }
        Pairs {
            left: self.read(left, Side::Left),
            right,
            by_key,
        }
    }

    /// Each check of a pair, the conditions in order, then the time.
    fn checks<'a>(
        &'a self,
        left: &'a Read,
        right: &'a Read,
    ) -> impl Iterator<Item = Option<bool>> + 'a {
        let conditions = self
            .conditions
            .iter()
            .zip(left.conditions.iter().zip(&right.conditions))
            .map(|(c, (l, r))| holds(c.op, l.as_ref()?, r.as_ref()?));
        let time = self.time.iter().map(|time| {
            seconds_between(left.time.as_ref(), right.time.as_ref()).map(|s| time.allows(s))
        });
        conditions.chain(time)
    }

    fn judge(&self, left: &Read, right: &Read) -> Verdict {
        let mut verdict = Verdict::Match;
        for check in self.checks(left, right) {
            match check {
                Some(true) => {}
                Some(false) => return Verdict::No,
                None => verdict = Verdict::Undecided,
            }
        }
        verdict
    }
}

impl Pairs {
    /// The right records with the left one's key; none for a blank key.
    fn candidates(&self, left: &Read) -> &[usize] {
        left.key
            .as_ref()
            .and_then(|key| self.by_key.get(key))
            .map_or(&[], Vec::as_slice)
    }

    fn verdicts(&self, link: &TableLink, left: &Read) -> Vec<(usize, Verdict)> {
        self.candidates(left)
            .iter()
            .map(|&index| (index, link.judge(left, &self.right[index])))
            .collect()
    }
}

/// The matches of one left record.
struct Found {
    matches: Vec<usize>,
    /// Some candidates cannot be told.
    undecided: bool,
    /// No match, but files of the right table were not read (CR-046 §3.1).
    unread: bool,
    result: &'static str,
}

impl Found {
    fn new(left: &Read, verdicts: &[(usize, Verdict)]) -> Self {
        let matches: Vec<usize> = verdicts
            .iter()
            .filter(|(_, v)| *v == Verdict::Match)
            .map(|(index, _)| *index)
            .collect();
        let undecided = verdicts.iter().any(|(_, v)| *v == Verdict::Undecided);
        let result = if !matches.is_empty() {
            FOUND
        } else if left.key.is_none() || undecided {
            NOT_LINKED
        } else {
            NOT_FOUND
        };
        Self {
            matches,
            undecided,
            unread: false,
            result,
        }
    }
}

fn count(n: usize, undecided: bool) -> CellValue {
    if undecided {
        CellValue::Invalid("LINK_UNDECIDED")
    } else {
        CellValue::Decimal(n.to_string())
    }
}

/// The files of both tables, each once, and the new number of each right one.
fn join_files(left: &[FileRef], right: &[FileRef]) -> Option<(Vec<FileRef>, Vec<u16>)> {
    let mut files = left.to_vec();
    let mut numbers = Vec::new();
    for file in right {
        let same = |f: &FileRef| {
            f.sha256 == file.sha256 && f.sheet == file.sheet && f.schema == file.schema
        };
        let index = files.iter().position(same).unwrap_or_else(|| {
            files.push(file.clone());
            files.len() - 1
        });
        numbers.push(u16::try_from(index).ok()?);
    }
    Some((files, numbers))
}

/// The rows a record comes from, repeats kept, and the length of each part.
fn parts_of(record: &TableRecord) -> (Vec<SourceRow>, Vec<u32>) {
    let rows = if record.group_rows.is_empty() && record.parts.is_empty() {
        vec![record.row]
    } else {
        record.group_rows.clone()
    };
    let parts = if record.parts.is_empty() {
        vec![u32::try_from(rows.len()).unwrap_or(u32::MAX)]
    } else {
        record.parts.clone()
    };
    (rows, parts)
}

/// The right table's records with the file numbers of the output.
fn renumbered(table: &SourceTable, numbers: &[u16]) -> SourceTable {
    let mut table = table.clone();
    let fix = |row: &mut SourceRow| {
        if let Some(number) = numbers.get(usize::from(row.file)) {
            row.file = *number;
        }
    };
    for record in &mut table.records {
        fix(&mut record.row);
        record.group_rows.iter_mut().for_each(fix);
        for cell in record.cells.values_mut() {
            // In the output the record's own row is the left one.
            let mut row = cell.row.unwrap_or(record.row);
            if cell.row.is_some() {
                fix(&mut row);
            }
            cell.row = Some(row);
        }
    }
    for issue in &mut table.issues {
        issue.rows.iter_mut().for_each(fix);
    }
    table
}

fn first_rows<'a>(records: impl Iterator<Item = &'a TableRecord>) -> Vec<SourceRow> {
    records.map(|record| record.row).collect()
}

/// Every left record judged, and how often each right record is matched
/// (with whether some pair of it cannot be told).
struct Judged {
    found: Vec<Found>,
    uses: Vec<(usize, bool)>,
    /// Records of the output.
    total: usize,
}

fn judge_all(link: &TableLink, pairs: &Pairs) -> Judged {
    let mut uses = vec![(0_usize, false); pairs.right.len()];
    let mut total = 0;
    let found = pairs
        .left
        .iter()
        .map(|l| {
            let verdicts = pairs.verdicts(link, l);
            for (index, verdict) in &verdicts {
                match verdict {
                    Verdict::Match => uses[*index].0 += 1,
                    Verdict::Undecided => uses[*index].1 = true,
                    Verdict::No => {}
                }
            }
            let found = Found::new(l, &verdicts);
            total += found.matches.len().max(1);
            found
        })
        .collect();
    Judged { found, uses, total }
}

/// One record of the output: a left record with one match, or with none.
fn linked_record(
    link: &TableLink,
    left: &TableRecord,
    right: Option<&TableRecord>,
    right_parts: usize,
    added: [CellValue; 3],
) -> TableRecord {
    let mut cells: BTreeMap<_, _> = link
        .columns
        .iter()
        .map(|c| {
            let from = match c.side {
                Side::Left => Some(left),
                Side::Right => right,
            };
            let cell = from.and_then(|r| r.cells.get(&c.column)).cloned();
            let cell = cell.unwrap_or_else(|| made(CellValue::Missing));
            (c.key.clone(), cell)
        })
        .collect();
    for ((key, _, _), value) in link.added().into_iter().zip(added) {
        cells.insert(key, made(value));
    }
    let (mut group_rows, mut parts) = parts_of(left);
    if let Some(right) = right {
        let (rows, lengths) = parts_of(right);
        group_rows.extend(rows);
        parts.extend(lengths);
    } else {
        parts.extend(vec![0; right_parts]);
    }
    TableRecord {
        row: left.row,
        cells,
        group_rows,
        parts,
    }
}

/// The rows that could not be joined, or not told, as issues of the table.
fn link_issues(
    pairs: &Pairs,
    found: &[Found],
    left: &[TableRecord],
    right: &[TableRecord],
) -> Vec<TableIssue> {
    let keyless = |reads: &[Read], records: &[TableRecord]| {
        first_rows(
            reads
                .iter()
                .zip(records)
                .filter(|(read, _)| read.key.is_none())
                .map(|(_, record)| record),
        )
    };
    let left_where = |test: fn(&Found) -> bool| {
        let rows = left.iter().zip(found);
        first_rows(rows.filter(|(_, f)| test(f)).map(|(record, _)| record))
    };
    [
        (
            "LINK_KEY_MISSING",
            keyless(&pairs.left, left),
            "Dòng bảng trái có ô khóa trống hoặc không hợp lệ: không ghép được.",
        ),
        (
            "LINK_KEY_MISSING",
            keyless(&pairs.right, right),
            "Dòng bảng phải có ô khóa trống hoặc không hợp lệ: không dòng nào ghép tới được.",
        ),
        (
            "LINK_UNDECIDED",
            left_where(|f| f.undecided),
            "Dòng bảng trái có dòng cùng khóa nhưng ô để so điều kiện hoặc giờ trống hoặc không hợp lệ: chưa đủ dữ liệu để biết có khớp không.",
        ),
        (
            "SOURCE_NOT_READ",
            left_where(|f| f.unread),
            "Không thấy dòng khớp trong các tệp đã đọc, và còn tệp của bảng phải chưa đọc: chưa đủ dữ liệu để biết có khớp không.",
        ),
    ]
    .into_iter()
    .filter(|(_, rows, _)| !rows.is_empty())
    .map(|(code, rows, message)| TableIssue {
        code,
        blocking: false,
        column: None,
        rows,
        message: message.to_string(),
        values: Vec::new(),
    })
    .collect()
}

/// Applies a "Ghép bảng" step: one record per matching pair; a left record
/// without a match is kept once with blank right cells. A record lists the
/// source rows of both tables (`group_rows`, cut into `parts`). With
/// `right_unread` a left record without a match is not "not found": the match
/// may be in a file the run did not read.
///
/// # Errors
///
/// The step does not fit its tables, or `LINK_TOO_MANY_ROWS`.
pub fn link_table(
    left: &UserTable,
    right: &UserTable,
    link: &TableLink,
    right_unread: bool,
) -> Result<UserTable, Vec<ProfileError>> {
    link.validate(left, right)?;
    let pairs = link.pairs(left, right);
    let too_many = || {
        vec![error(
            "LINK_TOO_MANY_ROWS",
            "Ghép ra quá nhiều dòng: thêm cặp cột khóa hoặc điều kiện, hoặc Gom dòng trước."
                .to_string(),
        )]
    };
    let compared: usize = pairs.left.iter().map(|l| pairs.candidates(l).len()).sum();
    if compared > MAX_LINK_PAIRS {
        return Err(too_many());
    }
    let Judged {
        mut found,
        uses,
        total,
    } = judge_all(link, &pairs);
    for one in found.iter_mut().filter(|_| right_unread) {
        if one.result == NOT_FOUND {
            one.result = NOT_LINKED;
            one.unread = true;
        }
    }
    if total > MAX_LINK_ROWS {
        return Err(too_many());
    }
    let (files, numbers) = join_files(&left.files, &right.files).ok_or_else(too_many)?;
    let right_table = renumbered(&right.table, &numbers);

    let right_parts = right.parts.len().max(1);
    let mut records = Vec::with_capacity(total);
    for (record, found) in left.table.records.iter().zip(&found) {
        let result = CellValue::Text(found.result.to_string());
        // Without a usable key or compared cell there is no number to give.
        let matches = if found.result == NOT_LINKED {
            CellValue::Missing
        } else {
            count(found.matches.len(), found.undecided)
        };
        if found.matches.is_empty() {
            let added = [result, matches, CellValue::Missing];
            records.push(linked_record(link, record, None, right_parts, added));
            continue;
        }
        for &index in &found.matches {
            let (times, undecided) = uses[index];
            let added = [result.clone(), matches.clone(), count(times, undecided)];
            let other = &right_table.records[index];
            records.push(linked_record(link, record, Some(other), right_parts, added));
        }
    }

    let mut issues = left.table.issues.clone();
    issues.extend(right_table.issues.iter().cloned());
    issues.extend(link_issues(
        &pairs,
        &found,
        &left.table.records,
        &right_table.records,
    ));
    let mut schema = left.schema.clone();
    schema.name = format!("{} + {}", left.schema.name, right.schema.name);
    Ok(UserTable {
        files,
        schema,
        columns: output_columns(link, left, right),
        group_by: names_after(link, &left.group_by),
        parts: part_names(link, left, right),
        table: SourceTable {
            sheet: left.table.sheet.clone(),
            header_row: left.table.header_row,
            records,
            blank_rows: left.table.blank_rows + right.table.blank_rows,
            filtered_rows: left.table.filtered_rows + right.table.filtered_rows,
            issues,
        },
    })
}

fn output_columns(link: &TableLink, left: &UserTable, right: &UserTable) -> Vec<ColumnSpec> {
    let taken = link.columns.iter().filter_map(|c| {
        let table = match c.side {
            Side::Left => left,
            Side::Right => right,
        };
        let spec = table.columns.iter().find(|s| s.key == c.column)?;
        Some(ColumnSpec {
            key: c.key.clone(),
            label: Some(c.name.trim().to_string()),
            ..spec.clone()
        })
    });
    let added = link
        .added()
        .into_iter()
        .map(|(key, label, data_type)| ColumnSpec {
            key,
            label: Some(label),
            letter: None,
            data_type,
            required: false,
        });
    taken.chain(added).collect()
}

/// The left table's group columns under their output keys, so a record keeps
/// its name; none when one of them is not taken.
fn names_after(link: &TableLink, group_by: &[String]) -> Vec<String> {
    group_by
        .iter()
        .map(|key| {
            link.columns
                .iter()
                .find(|c| c.side == Side::Left && c.column == *key)
                .map(|c| c.key.clone())
        })
        .collect::<Option<_>>()
        .unwrap_or_default()
}

fn part_names(link: &TableLink, left: &UserTable, right: &UserTable) -> Vec<String> {
    let mut names = if left.parts.is_empty() {
        vec![left.schema.name.clone()]
    } else {
        left.parts.clone()
    };
    if right.parts.is_empty() {
        names.push(link.name.clone());
    } else {
        names.extend(right.parts.iter().map(|p| format!("{} · {p}", link.name)));
    }
    names
}

/// The preview of a "Ghép bảng" step.
#[derive(Debug, Clone, Serialize)]
pub struct LinkPreview {
    pub left_columns: Vec<ColumnSpec>,
    pub right_columns: Vec<ColumnSpec>,
    /// Left records the search finds.
    pub total: usize,
    /// The first [`MAX_PREVIEW_LINES`] of them.
    pub lines: Vec<PreviewLine>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PreviewLine {
    pub record: TableRecord,
    pub result: &'static str,
    pub matches: usize,
    /// Right records with the same key: matches first, then the others with
    /// the reasons; the first [`MAX_PREVIEW_CANDIDATES`].
    pub candidates: Vec<Candidate>,
    pub candidate_total: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    pub record: TableRecord,
    pub matched: bool,
    /// One per check that does not hold; empty for a match.
    pub reasons: Vec<String>,
}

fn label<'a>(table: &'a UserTable, key: &'a str) -> &'a str {
    table
        .columns
        .iter()
        .find(|c| c.key == key)
        .and_then(|c| c.label.as_deref())
        .unwrap_or(key)
}

fn reasons(
    link: &TableLink,
    tables: (&UserTable, &UserTable),
    left: &Read,
    right: &Read,
) -> Vec<String> {
    let conditions = link.conditions.iter().map(|c| {
        format!(
            "{} {} {}",
            label(tables.0, &c.left),
            c.op.label(),
            label(tables.1, &c.right)
        )
    });
    let time = link.time.iter().map(|_| "Lệch giờ".to_string());
    conditions
        .chain(time)
        .enumerate()
        .zip(link.checks(left, right))
        .filter_map(|((index, what), check)| match check {
            Some(true) => None,
            None => Some(format!("Chưa đủ dữ liệu: {what}")),
            Some(false) if index < link.conditions.len() => Some(format!("Không đạt: {what}")),
            Some(false) => {
                let s = seconds_between(left.time.as_ref(), right.time.as_ref()).unwrap_or(0);
                let side = if s < 0 { "trước" } else { "sau" };
                let s = s.abs();
                Some(format!("{what}: {side} {} phút {} giây", s / 60, s % 60))
            }
        })
        .collect()
}

/// What the step would do with each left record and why each right record of
/// the same key is left out. `query` keeps the left records with a cell that
/// contains it.
///
/// # Errors
///
/// As [`link_table`].
pub fn explain(
    left: &UserTable,
    right: &UserTable,
    link: &TableLink,
    query: &str,
) -> Result<LinkPreview, Vec<ProfileError>> {
    link.validate(left, right)?;
    let pairs = link.pairs(left, right);
    let needle = query.trim().to_lowercase();
    let wanted: Vec<_> = left
        .table
        .records
        .iter()
        .zip(&pairs.left)
        .filter(|(record, _)| needle.is_empty() || record.contains(&needle))
        .collect();
    let lines = wanted
        .iter()
        .take(MAX_PREVIEW_LINES)
        .map(|(record, l)| {
            let mut verdicts = pairs.verdicts(link, l);
            let found = Found::new(l, &verdicts);
            verdicts.sort_by_key(|(_, verdict)| *verdict);
            PreviewLine {
                record: (*record).clone(),
                result: found.result,
                matches: found.matches.len(),
                candidate_total: verdicts.len(),
                candidates: verdicts
                    .iter()
                    .take(MAX_PREVIEW_CANDIDATES)
                    .map(|&(index, verdict)| Candidate {
                        record: right.table.records[index].clone(),
                        matched: verdict == Verdict::Match,
                        reasons: reasons(link, (left, right), l, &pairs.right[index]),
                    })
                    .collect(),
            }
        })
        .collect();
    Ok(LinkPreview {
        left_columns: left.columns.clone(),
        right_columns: right.columns.clone(),
        total: wanted.len(),
        lines,
    })
}
