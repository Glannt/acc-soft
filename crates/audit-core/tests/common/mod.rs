//! Real `.xlsx` workbooks with the `KiotViet` layouts, imported through the
//! import engine exactly like the desktop app does.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use audit_core::definition_store::{self, DefinitionKind};
use audit_core::workflow_store::create_workflow;
use audit_infrastructure::{apply_migrations, open_in_memory};
use rusqlite::Connection;
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};
use serde_json::{Value, json};

/// One invoice-detail line. Header values repeat on every line of a bill.
pub struct DetailLine<'a> {
    pub code: &'a str,
    pub product: &'a str,
    pub unit_price: f64,
    pub unit_discount: f64,
    pub discount_percent: f64,
    pub quantity: f64,
    /// `Giảm giá hóa đơn` of the bill.
    pub invoice_discount: f64,
}

const DETAIL_HEADERS: [&str; 17] = [
    "Mã hóa đơn",
    "Thời gian",
    "Trạng thái",
    "Tổng tiền hàng",
    "Giảm giá hóa đơn",
    "Thu khác",
    "Khách cần trả",
    "Khách đã trả",
    "Tiền mặt",
    "Tên hàng",
    "Số lượng",
    "Đơn giá",
    "Giảm giá %",
    "Giảm giá",
    "Giá bán",
    "Thành tiền",
    "Mã hàng",
];

/// Writes an invoice-detail workbook. Bill totals are computed from its
/// lines the way `KiotViet` prints them.
pub fn detail_workbook(dir: &Path, name: &str, lines: &[DetailLine<'_>]) -> PathBuf {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    for (col, header) in DETAIL_HEADERS.iter().enumerate() {
        sheet
            .write_string(0, u16::try_from(col).unwrap(), *header)
            .unwrap();
    }
    let time = ExcelDateTime::parse_from_str("2026-12-03 09:15:00").unwrap();
    let date_format = Format::new().set_num_format("dd/mm/yyyy hh:mm:ss");

    for (index, line) in lines.iter().enumerate() {
        let gross: f64 = lines
            .iter()
            .filter(|other| other.code == line.code)
            .map(|other| (other.unit_price - other.unit_discount) * other.quantity)
            .sum();
        let payable = gross - line.invoice_discount;
        let row = u32::try_from(index).unwrap() + 1;
        let net_price = line.unit_price - line.unit_discount;
        sheet.write_string(row, 0, line.code).unwrap();
        sheet
            .write_datetime_with_format(row, 1, &time, &date_format)
            .unwrap();
        sheet.write_string(row, 2, "Hoàn thành").unwrap();
        sheet.write_number(row, 3, gross).unwrap();
        sheet.write_number(row, 4, line.invoice_discount).unwrap();
        sheet.write_number(row, 5, 0.0).unwrap();
        sheet.write_number(row, 6, payable).unwrap();
        sheet.write_number(row, 7, payable).unwrap();
        sheet.write_number(row, 8, payable).unwrap();
        sheet.write_string(row, 9, line.product).unwrap();
        sheet.write_number(row, 10, line.quantity).unwrap();
        sheet.write_number(row, 11, line.unit_price).unwrap();
        sheet.write_number(row, 12, line.discount_percent).unwrap();
        sheet.write_number(row, 13, line.unit_discount).unwrap();
        sheet.write_number(row, 14, net_price).unwrap();
        sheet
            .write_number(row, 15, net_price * line.quantity)
            .unwrap();
        sheet.write_string(row, 16, format!("SP{row:04}")).unwrap();
    }
    let path = dir.join(name);
    workbook.save(&path).unwrap();
    path
}

/// One document row of the end-of-day report.
pub struct ReportRow<'a> {
    pub code: &'a str,
    pub gross: f64,
    /// Positive amount; the report prints it negative.
    pub discount: f64,
    pub paid: f64,
}

/// Writes an end-of-day report with the real column layout. Returns the path
/// and the 1-based Excel row of each document row, in order.
pub fn report_workbook(dir: &Path, name: &str, rows: &[ReportRow<'_>]) -> (PathBuf, Vec<i64>) {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet
        .write_string(1, 1, "Ngày lập: 04/12/2026 10:13")
        .unwrap();
    sheet.write_string(4, 1, "Ngày bán:  03/12/2026").unwrap();
    sheet
        .write_string(5, 1, "Ngày thanh toán:  03/12/2026")
        .unwrap();
    sheet.write_string(9, 1, "Mã chứng từ").unwrap();
    // Column labels of the real export, where the default profile expects them.
    for anchor in &import_engine::profile::DailyLayout::builtin().anchors {
        sheet
            .write_string(
                9,
                u16::try_from(anchor.header_column).unwrap(),
                &anchor.label,
            )
            .unwrap();
    }
    sheet.write_string(11, 1, "TM").unwrap();

    let mut excel_rows = Vec::new();
    for (index, item) in rows.iter().enumerate() {
        let row = u32::try_from(index).unwrap() + 12;
        sheet.write_string(row, 1, item.code).unwrap();
        sheet.write_number(row, 10, 1.0).unwrap();
        sheet.write_number(row, 12, item.gross).unwrap();
        sheet.write_number(row, 13, -item.discount).unwrap();
        sheet
            .write_number(row, 15, item.gross - item.discount)
            .unwrap();
        sheet.write_number(row, 16, 0.0).unwrap();
        sheet.write_number(row, 20, item.paid).unwrap();
        sheet.write_number(row, 21, 0.0).unwrap();
        excel_rows.push(i64::from(row) + 1);
    }
    let path = dir.join(name);
    workbook.save(&path).unwrap();
    (path, excel_rows)
}

pub fn database() -> rusqlite::Connection {
    let mut conn = open_in_memory().unwrap();
    apply_migrations(&mut conn).unwrap();
    conn
}

/// Two user-defined Excel files: invoice lines (HD1 twice, HD2, HD3) and a
/// report (HD1 twice, HD2, CHHD9 from row 3). Returns (lines, report).
pub fn user_workbooks(dir: &Path) -> (PathBuf, PathBuf) {
    let mut lines = Workbook::new();
    let sheet = lines.add_worksheet();
    for (col, label) in ["Mã hóa đơn", "Tên hàng", "Tổng tiền hàng"]
        .iter()
        .enumerate()
    {
        sheet
            .write_string(0, u16::try_from(col).unwrap(), *label)
            .unwrap();
    }
    let rows = [
        ("HD1", "Áo", 500_000.0),
        ("HD1", "Quần", 500_000.0),
        ("HD2", "Mũ", 300_000.0),
        ("HD3", "Giày", 150_000.0),
    ];
    for (index, (code, item, total)) in rows.iter().enumerate() {
        let row = u32::try_from(index + 1).unwrap();
        sheet.write_string(row, 0, *code).unwrap();
        sheet.write_string(row, 1, *item).unwrap();
        sheet.write_number(row, 2, *total).unwrap();
    }
    let left = dir.join("hdct.xlsx");
    lines.save(&left).unwrap();

    let mut report = Workbook::new();
    let sheet = report.add_worksheet();
    sheet.write_string(0, 0, "Báo cáo").unwrap();
    let rows = [
        ("HD1", 300_000.0),
        ("HD1", 200_000.0),
        ("HD2", 280_000.0),
        ("CHHD9", 100_000.0),
    ];
    for (index, (code, amount)) in rows.iter().enumerate() {
        let row = u32::try_from(index + 2).unwrap();
        sheet.write_string(row, 1, *code).unwrap();
        sheet.write_number(row, 2, *amount).unwrap();
    }
    let right = dir.join("bc.xlsx");
    report.save(&right).unwrap();
    (left, right)
}

/// A criteria set with one criterion `c1`.
pub fn criteria_check(name: &str, criteria: &Value) -> Value {
    json!({
        "name": name,
        "grain": { "kind": "ROW" },
        "criteria": criteria,
        "combination": { "kind": "EXPRESSION", "expr": { "op": "CRITERION", "id": "c1" } },
        "severity": { "FULL_MATCH": "ERROR", "INSUFFICIENT_DATA": "INFO" },
        "message": "Chênh lệch cần kiểm tra"
    })
}

/// Saves the definitions `user_workflow_definition` uses, as drafts (v1).
pub fn save_user_definitions(conn: &mut Connection) {
    let definitions = [
        (
            DefinitionKind::SourceSchema,
            "hdct",
            json!({
                "name": "Hóa đơn chi tiết", "code": "HDCT",
                "sheet": { "kind": "FIRST" },
                "layout": { "kind": "HEADER", "header_row": null },
                "columns": [
                    { "key": "invoice", "label": "Mã hóa đơn", "type": "CODE", "required": true },
                    { "key": "item", "label": "Tên hàng", "type": "TEXT" },
                    { "key": "total", "label": "Tổng tiền hàng", "type": "MONEY", "group_value": true }
                ],
                "group_key": ["invoice"]
            }),
        ),
        (
            DefinitionKind::SourceSchema,
            "bc",
            json!({
                "name": "Báo cáo", "code": "BC",
                "sheet": { "kind": "FIRST" },
                "layout": { "kind": "POSITION", "first_data_row": 3 },
                "columns": [
                    { "key": "code", "letter": "B", "type": "CODE", "required": true },
                    { "key": "amount", "letter": "C", "type": "MONEY" }
                ],
                "group_key": []
            }),
        ),
        (
            DefinitionKind::ReconcileSet,
            "hdct-bc",
            json!({
                "name": "HDCT ↔ BC",
                "keys": [{ "left": "invoice", "right": "code", "trim": true, "ignore_case": false }],
                "left_aggregation": "SUM_BY_KEY",
                "right_aggregation": "SUM_BY_KEY",
                "comparisons": [{ "id": "total", "left": [{ "column": "total" }], "right": [{ "column": "amount" }] }]
            }),
        ),
        (
            DefinitionKind::CriteriaSet,
            "ao",
            criteria_check(
                "Có áo",
                &json!([{ "id": "c1", "column": "item", "test": { "op": "CONTAINS_KEYWORD", "keywords": ["áo"] } }]),
            ),
        ),
        (
            DefinitionKind::CriteriaSet,
            "one-side",
            criteria_check(
                "Chỉ có ở một bên",
                &json!([{ "id": "c1", "column": "presence", "test": { "op": "IN_LIST", "values": ["LEFT_ONLY", "RIGHT_ONLY"] } }]),
            ),
        ),
    ];
    for (kind, key, definition) in definitions {
        definition_store::save_draft(conn, kind, key, &definition, None)
            .unwrap_or_else(|error| panic!("{key}: {error}"));
    }
}

/// A workflow of the six CR-005 step kinds: two "Tệp Excel" steps (`lines`,
/// `report`), a reconcile step, two checks, merge and store.
pub fn user_workflow_definition() -> Value {
    json!({
        "schema_version": 1,
        "name": "Kiểm tra tệp Excel",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {}, "position": { "x": 0, "y": 200 } },
            { "id": "lines", "type": "source.excel", "params": { "schema": "hdct", "schema_version": 1 }, "position": { "x": 220, "y": 80 } },
            { "id": "report", "type": "source.excel", "params": { "schema": "bc", "schema_version": 1 }, "position": { "x": 220, "y": 320 } },
            { "id": "pair", "type": "reconcile.tables", "params": { "set": "hdct-bc", "set_version": 1 }, "position": { "x": 480, "y": 200 } },
            { "id": "ao", "type": "check.criteria", "params": { "criteria": "ao", "criteria_version": 1 }, "position": { "x": 480, "y": 40 } },
            { "id": "side", "type": "check.criteria", "params": { "criteria": "one-side", "criteria_version": 1 }, "position": { "x": 740, "y": 200 } },
            { "id": "merge", "type": "flow.merge_findings", "params": {}, "position": { "x": 960, "y": 260 } },
            { "id": "save", "type": "output.store_run", "params": {}, "position": { "x": 1180, "y": 260 } }
        ],
        "edges": [
            { "from": { "node": "start", "port": "start" }, "to": { "node": "lines", "port": "start" } },
            { "from": { "node": "start", "port": "start" }, "to": { "node": "report", "port": "start" } },
            { "from": { "node": "lines", "port": "table" }, "to": { "node": "pair", "port": "left" } },
            { "from": { "node": "report", "port": "table" }, "to": { "node": "pair", "port": "right" } },
            { "from": { "node": "lines", "port": "table" }, "to": { "node": "ao", "port": "table" } },
            { "from": { "node": "pair", "port": "table" }, "to": { "node": "side", "port": "reconcile" } },
            { "from": { "node": "ao", "port": "findings" }, "to": { "node": "merge", "port": "findings" } },
            { "from": { "node": "side", "port": "findings" }, "to": { "node": "merge", "port": "findings" } },
            { "from": { "node": "merge", "port": "findings" }, "to": { "node": "save", "port": "findings" } }
        ]
    })
}

/// Saves the definitions and creates the workflow; returns its key. Its
/// only version is 1.
pub fn user_workflow(conn: &mut Connection) -> String {
    save_user_definitions(conn);
    create_workflow(
        conn,
        "Kiểm tra tệp Excel",
        &user_workflow_definition().to_string(),
    )
    .unwrap_or_else(|error| panic!("{error:?}"))
}

/// The files of `user_workbooks` by "Tệp Excel" step.
pub fn user_files(lines: &Path, report: &Path) -> BTreeMap<String, PathBuf> {
    [
        ("lines".to_string(), lines.to_path_buf()),
        ("report".to_string(), report.to_path_buf()),
    ]
    .into()
}
