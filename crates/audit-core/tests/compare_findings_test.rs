//! CR-022 §3.4: a reconcile set may report, per comparison, the keys on both
//! sides whose comparison does not hold or lacks data. Synthetic tables; the
//! counts follow the CR, not an accounting rule.

use std::collections::BTreeMap;

use audit_core::Severity;
use audit_core::reconcile_tables::{
    Aggregation, BlankAs, Comparison, KeyPair, MissingReport, ReconcileSet, Side, Term, reconcile,
};
use audit_core::user_steps::{DefRef, FileRef, UserReconciled, missing_findings};
use import_engine::source_schema::{ColumnSpec, ColumnType};
use import_engine::source_table::{CellValue, TableCell, TableRecord};

fn column(key: &str, label: &str, data_type: ColumnType) -> ColumnSpec {
    ColumnSpec {
        key: key.into(),
        label: Some(label.into()),
        letter: None,
        data_type,
        required: false,
    }
}

fn cell(value: CellValue) -> TableCell {
    TableCell {
        raw: match &value {
            CellValue::Text(text) => Some(text.clone()),
            CellValue::Money(amount) => Some(amount.to_string()),
            _ => None,
        },
        value,
        column: "A".into(),
        row: None,
    }
}

fn record(row: u32, code: &str, amount: Option<i64>) -> TableRecord {
    let amount = amount.map_or(CellValue::Missing, CellValue::Money);
    TableRecord {
        row: row.into(),
        cells: BTreeMap::from([
            ("code".to_string(), cell(CellValue::Text(code.into()))),
            ("amount".to_string(), cell(amount)),
        ]),
        group_rows: Vec::new(),
        parts: Vec::new(),
    }
}

fn file(name: &str) -> FileRef {
    FileRef {
        file_name: name.into(),
        sha256: "a".repeat(64),
        sheet: "Sheet1".into(),
        schema: DefRef {
            key: name.into(),
            version: 1,
            sha256: "b".repeat(64),
        },
    }
}

fn term(column: &str) -> Vec<Term> {
    vec![Term {
        column: column.into(),
        negate: false,
    }]
}

/// HD1 100 = 100; HD2 100 ≠ 90; HD3 left amount blank; HD4 left only.
fn reconciled(report: Option<Severity>) -> UserReconciled {
    reconciled_with(report, Vec::new())
}

fn reconciled_with(
    report: Option<Severity>,
    groups: Vec<audit_core::reconcile_tables::ComparisonGroup>,
) -> UserReconciled {
    let columns = vec![
        column("code", "Mã", ColumnType::Code),
        column("amount", "Tổng tiền", ColumnType::Money),
    ];
    let left = vec![
        record(2, "HD1", Some(100)),
        record(3, "HD2", Some(100)),
        record(4, "HD3", None),
        record(5, "HD4", Some(50)),
    ];
    let right = vec![
        record(2, "HD1", Some(100)),
        record(3, "HD2", Some(90)),
        record(4, "HD3", Some(70)),
    ];
    let definition = ReconcileSet {
        name: "HDCT ↔ BC".into(),
        keys: vec![KeyPair {
            left: "code".into(),
            right: "code".into(),
            trim: true,
            ignore_case: false,
        }],
        left_aggregation: Aggregation::None,
        right_aggregation: Aggregation::None,
        comparisons: vec![Comparison {
            id: "tong".into(),
            left: term("amount"),
            right: term("amount"),
            blank_as: BlankAs::Unknown,
            text: None,
            report,
            label: None,
        }],
        missing: MissingReport::default(),
        groups,
    };
    let side = |records| Side {
        columns: &columns,
        records,
    };
    let table = reconcile(&definition, side(&left), side(&right)).unwrap();
    let name = ReconcileSet::comparison_name(&definition.comparisons[0], &columns, &columns);
    UserReconciled {
        node: "pair".into(),
        set: DefRef {
            key: "hdct-bc".into(),
            version: 1,
            sha256: "c".repeat(64),
        },
        columns: definition.table_columns(&columns),
        definition,
        table,
        left: vec![file("hdct.xlsx")],
        right: vec![file("bc.xlsx")],
        left_name: "Hóa đơn chi tiết".into(),
        right_name: "Báo cáo cuối ngày".into(),
        comparison_names: BTreeMap::from([("tong".to_string(), name)]),
    }
}

/// Record, reason, actual, expected, difference.
type Row<'a> = (&'a str, &'a str, Option<i64>, Option<i64>, Option<i64>);

#[test]
fn a_comparison_not_reported_makes_no_finding_as_before() {
    let input = reconciled(None);
    assert!(!input.definition.reports());
    let (findings, outcomes) = missing_findings(&input);
    assert_eq!(findings.len(), 0);
    assert!(
        outcomes
            .iter()
            .all(|o| !o.has_finding && o.severity.is_none())
    );
}

#[test]
fn a_reported_comparison_flags_mismatch_and_missing_data_on_both_sided_keys_only() {
    let input = reconciled(Some(Severity::Warning));
    assert!(input.definition.reports());
    let (findings, outcomes) = missing_findings(&input);
    let got: Vec<Row> = findings
        .iter()
        .map(|f| {
            (
                f.evidence["record"].as_str().unwrap(),
                f.evidence["reason_code"].as_str().unwrap(),
                f.actual,
                f.expected,
                f.difference,
            )
        })
        .collect();
    // HD1 holds; HD4 is one-sided and `missing` is off (Q-22.1).
    assert_eq!(
        got,
        vec![
            ("HD2", "COMPARISON_MISMATCH", Some(100), Some(90), Some(10)),
            ("HD3", "INSUFFICIENT_DATA", None, Some(70), None),
        ]
    );
    assert!(findings.iter().all(|f| f.severity == Severity::Warning));
    assert_eq!(findings[0].title, "HDCT ↔ BC · Tổng tiền = Tổng tiền");
    assert!(findings[0].message.contains("chênh lệch cần kiểm tra"));
    assert!(findings[1].message.contains("dữ liệu chưa đủ để kết luận"));
    // Both files' rows are the evidence.
    assert_eq!(
        findings[0].evidence["sources"][0]["rows"],
        serde_json::json!([3])
    );
    assert_eq!(
        findings[0].evidence["sources"][1]["rows"],
        serde_json::json!([3])
    );
    let flagged: Vec<bool> = outcomes.iter().map(|o| o.has_finding).collect();
    assert_eq!(flagged, vec![false, true, true, false]);
}

#[test]
fn an_old_set_reads_and_hashes_unchanged() {
    let json = r#"{"id":"tong","left":[{"column":"a"}],"right":[{"column":"b"}]}"#;
    let comparison: Comparison = serde_json::from_str(json).unwrap();
    assert_eq!(comparison.report, None);
    assert!(
        !serde_json::to_string(&comparison)
            .unwrap()
            .contains("report")
    );
}

#[test]
fn cr029_a_reported_group_flags_each_both_sided_key_it_does_not_fully_match_once() {
    let group = |report| audit_core::reconcile_tables::ComparisonGroup {
        id: "tien".into(),
        name: "Tiền".into(),
        comparisons: vec!["tong".into()],
        report,
    };
    // Not reported: nothing, as before.
    let input = reconciled_with(None, vec![group(None)]);
    assert!(!input.definition.reports());
    assert_eq!(missing_findings(&input).0.len(), 0);
    // Reported: HD2 (lệch) and HD3 (thiếu dữ liệu); HD1 khớp, HD4 one side only.
    let input = reconciled_with(None, vec![group(Some(Severity::Warning))]);
    assert!(input.definition.reports());
    let (findings, outcomes) = missing_findings(&input);
    let got: Vec<_> = findings
        .iter()
        .map(|f| {
            (
                f.evidence["record"].as_str().unwrap(),
                f.evidence["reason_code"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [("HD2", "GROUP_MISMATCH"), ("HD3", "INSUFFICIENT_DATA")]
    );
    assert_eq!(findings[0].evidence["comparisons"][0]["id"], "tong");
    assert_eq!(outcomes.iter().filter(|o| o.has_finding).count(), 2);
    // The comparison reported too: both findings stay (Q-29.3).
    let input = reconciled_with(
        Some(Severity::Warning),
        vec![group(Some(Severity::Warning))],
    );
    assert_eq!(missing_findings(&input).0.len(), 4);
}
