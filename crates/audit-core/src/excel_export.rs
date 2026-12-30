//! CR-042 §5 "Xuất Excel": which rows of which file get which colour and
//! note. The workbooks themselves are written by `import_engine`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use import_engine::workbook_export::{
    ExportError, ListRow, MarkedSource, ResultList, RowMark, join_notes, write_copy, write_report,
};
use serde_json::Value;
use workflow_engine::catalog::{ParamKind, parse_color, spec};
use workflow_engine::{Edge, Node};

use crate::finding::{Finding, Severity};
use crate::user_steps::{FileRef, rows_text};

const DEFAULT_NAME: &str = "Kết quả kiểm tra";

/// Every step whose data can reach `id`.
pub(crate) fn steps_before<'a>(edges: &'a [Edge], id: &'a str) -> BTreeSet<&'a str> {
    let mut seen = BTreeSet::new();
    let mut next = vec![id];
    while let Some(step) = next.pop() {
        for edge in edges.iter().filter(|e| e.to.node == step) {
            if seen.insert(edge.from.node.as_str()) {
                next.push(&edge.from.node);
            }
        }
    }
    seen
}

fn level(node: &Node, severity: Severity) -> (u32, &'static str) {
    let (name, label) = match severity {
        Severity::Error => ("error_color", "Lỗi"),
        Severity::Warning => ("warning_color", "Cảnh báo"),
        Severity::Info => ("info_color", "Thông tin"),
    };
    let picked = node.params.get(name).and_then(Value::as_str);
    let default = || {
        let param = spec(&node.kind)?.params.iter().find(|p| p.name == name)?;
        match param.kind {
            ParamKind::Color { default } => parse_color(default),
            _ => None,
        }
    };
    let fill = picked.and_then(parse_color).or_else(default);
    (fill.unwrap_or(0x00FF_FFFF), label)
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn rows_of(source: &Value) -> Vec<u32> {
    source["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| row.as_u64().and_then(|r| u32::try_from(r).ok()))
        .collect()
}

/// A total is about whole columns, so no single row is marked for it.
fn of_totals(finding: &Finding) -> bool {
    finding.evidence["record_ref"]["totals"] == Value::Bool(true)
}

/// What the results do not cover, or `None`. An empty list without it would
/// read as "nothing to check". `missing`: steps without a result;
/// `undecided`: rows and groups that could not be judged (CR-044 §5), and keys
/// that could not be compared.
/// `keyless`, `undated`: combined lines without an order code or a date.
/// `unread`: files not read that hold data of this run (CR-046 §3.1).
pub(crate) fn notice(
    missing: usize,
    (undecided, keys): (usize, usize),
    (keyless, undated): (usize, usize),
    unread: &[&str],
) -> Option<String> {
    let mut parts = Vec::new();
    if !unread.is_empty() {
        parts.push(format!("không đọc tệp {}", unread.join(", ")));
    }
    if missing > 0 {
        parts.push(format!(
            "{missing} bước Kiểm tra, Đối soát phía trước không cho kết quả"
        ));
    }
    if undecided > 0 {
        parts.push(format!(
            "{undecided} dòng hoặc nhóm chưa đủ dữ liệu để kết luận"
        ));
    }
    if keys > 0 {
        parts.push(format!("{keys} mã chưa đủ dữ liệu để đối soát"));
    }
    if keyless > 0 {
        parts.push(format!("{keyless} dòng trống mã đơn"));
    }
    if undated > 0 {
        parts.push(format!("{undated} dòng trống hoặc sai ngày"));
    }
    (!parts.is_empty()).then(|| format!("Chưa đầy đủ: {}.", parts.join("; ")))
}

/// The code of a finding's record: that of its line, else its group or key.
fn code_of(evidence: &Value) -> &str {
    let record = text(evidence, "record");
    evidence["record_ref"]["code"]
        .as_str()
        .unwrap_or(if record.starts_with("Dòng ") {
            ""
        } else {
            record
        })
}

fn list(node: &Node, findings: &[Finding], notice: Option<String>) -> ResultList {
    let source_text = |finding: &Finding| {
        let sources = finding.evidence["sources"].as_array();
        let parts = sources.into_iter().flatten().map(|source| {
            let rows = rows_of(source);
            if rows.is_empty() || of_totals(finding) {
                return text(source, "file_name").to_string();
            }
            let rows: Vec<String> = rows.iter().map(ToString::to_string).collect();
            format!("{} · dòng {}", text(source, "file_name"), rows.join(", "))
        });
        let parts: Vec<String> = parts.collect();
        join_notes(&parts.iter().map(String::as_str).collect::<Vec<_>>())
    };
    let rows = findings.iter().map(|finding| {
        let (fill, label) = level(node, finding.severity);
        ListRow {
            mark: RowMark {
                fill,
                level: label.to_string(),
                note: join_notes(&[&finding.message]),
            },
            code: code_of(&finding.evidence).to_string(),
            rows: rows_text(&finding.evidence),
            source: source_text(finding),
        }
    });
    ResultList {
        notice,
        rows: rows.collect(),
    }
}

/// The files once each, with their marked rows. The worst severity gives a
/// row its colour; every result on it is in the note.
fn sources(node: &Node, findings: &[Finding], files: &[&(PathBuf, FileRef)]) -> Vec<MarkedSource> {
    type Rows<'a> = BTreeMap<u32, (Severity, Vec<&'a str>)>;
    let mut marked: BTreeMap<(&str, &str), Rows> = BTreeMap::new();
    for finding in findings.iter().filter(|f| !of_totals(f)) {
        // Of a group, only the lines that do not pass; the list names them all.
        // An undecided group has none: all its lines need a look.
        let failing = &finding.evidence["row_group"]["failing_sources"];
        let marks = failing
            .as_array()
            .filter(|failing| !failing.is_empty())
            .or_else(|| finding.evidence["sources"].as_array());
        for source in marks.into_iter().flatten() {
            let rows = marked
                .entry((text(source, "sha256"), text(source, "sheet")))
                .or_default();
            for row in rows_of(source) {
                let (worst, notes) = rows.entry(row).or_insert((finding.severity, Vec::new()));
                *worst = (*worst).min(finding.severity);
                if !notes.contains(&finding.message.as_str()) {
                    notes.push(&finding.message);
                }
            }
        }
    }
    let mut out: Vec<(&str, MarkedSource)> = Vec::new();
    for (path, file) in files {
        let marks = marked
            .get(&(file.sha256.as_str(), file.sheet.as_str()))
            .into_iter()
            .flatten()
            .map(|(row, (worst, notes))| {
                let (fill, label) = level(node, *worst);
                let mark = RowMark {
                    fill,
                    level: label.to_string(),
                    note: join_notes(notes),
                };
                (*row, mark)
            })
            .collect();
        // Two steps may read the same workbook: it is written once.
        if let Some((_, known)) = out.iter_mut().find(|(sha, _)| *sha == file.sha256) {
            known.sheets.insert(file.sheet.clone(), marks);
        } else {
            let source = MarkedSource {
                path: path.clone(),
                file_name: file.file_name.clone(),
                sheets: BTreeMap::from([(file.sheet.clone(), marks)]),
            };
            out.push((&file.sha256, source));
        }
    }
    out.into_iter().map(|(_, source)| source).collect()
}

/// Writes the step's workbooks into `folder`; returns their paths.
///
/// # Errors
///
/// `EXPORT_SOURCE_UNREADABLE` or `EXPORT_WRITE_FAILED`.
pub(crate) fn write(
    node: &Node,
    date: &str,
    folder: &Path,
    findings: &[Finding],
    files: &[&(PathBuf, FileRef)],
    notice: Option<String>,
) -> Result<Vec<PathBuf>, &'static str> {
    let code = |error| match error {
        ExportError::Read => "EXPORT_SOURCE_UNREADABLE",
        ExportError::Write => "EXPORT_WRITE_FAILED",
    };
    let param = |name: &str| node.params.get(name).and_then(Value::as_str);
    let name = format!("{} {date}", param("name").unwrap_or(DEFAULT_NAME).trim());
    let list = list(node, findings, notice);
    let sources = sources(node, findings, files);
    if param("mode") == Some("copy") {
        let copies = sources.iter().map(|source| {
            let stem = Path::new(&source.file_name).file_stem().unwrap_or_default();
            // No dots: a copy must not pass for that day's file in a folder.
            let stem = stem.to_string_lossy().replace('.', "-");
            write_copy(folder, &format!("{name} - {stem}"), &list, source).map_err(code)
        });
        copies.collect()
    } else {
        write_report(folder, &name, &list, &sources)
            .map(|path| vec![path])
            .map_err(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::user_steps::DefRef;
    use serde_json::json;

    /// LNK-002: row 2 of one day's file is not row 2 of another day's.
    #[test]
    fn a_row_is_marked_only_in_its_own_file() {
        let read = |name: &str, sha: &str| {
            let schema = DefRef {
                key: "hdct".into(),
                version: 1,
                sha256: "s".into(),
            };
            let file = FileRef {
                file_name: name.into(),
                sha256: sha.into(),
                sheet: "Sheet1".into(),
                schema,
            };
            (PathBuf::from(name), file)
        };
        let (first, second) = (read("HD 1.12.xlsx", "a"), read("HD 2.12.xlsx", "b"));
        let finding = Finding {
            rule_code: "c".into(),
            severity: Severity::Error,
            title: "T".into(),
            message: "M".into(),
            invoice_code: None,
            daily_rows: Vec::new(),
            detail_rows: Vec::new(),
            product_name: None,
            expected: None,
            actual: None,
            difference: None,
            evidence: json!({ "sources": [
                { "file_name": "HD 2.12.xlsx", "sha256": "b", "sheet": "Sheet1", "rows": [2] }
            ] }),
        };
        let node: Node =
            serde_json::from_value(json!({ "id": "x", "type": "output.excel" })).unwrap();
        let marked = sources(&node, std::slice::from_ref(&finding), &[&first, &second]);
        let rows: Vec<Vec<u32>> = marked
            .iter()
            .map(|s| s.sheets["Sheet1"].keys().copied().collect())
            .collect();
        assert_eq!(rows, [vec![], vec![2]]);
        // A group nobody could decide has no failing line: all are marked.
        let mut undecided = finding.clone();
        undecided.evidence["row_group"] = json!({ "failing_sources": [] });
        let marked = sources(&node, &[undecided], &[&first, &second]);
        assert_eq!(marked[1].sheets["Sheet1"].len(), 1);
    }
}
