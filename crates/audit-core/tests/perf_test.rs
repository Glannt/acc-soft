//! WF-146 (CR-018): how many rows one run handles quickly. Ignored by default;
//! run in release with
//! `cargo test -p audit-core --release --test perf_test -- --ignored --nocapture`.
//! `PERF_ROWS=10000,100000` picks the sizes (lines file; the report has half).

mod common;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::time::Instant;

use audit_core::user_steps::{TableFilter, TableGroup, UserTable, filter_table, group_table};
use audit_core::workflow_store::run_from_editor;
use audit_infrastructure::apply_migrations;
use common::{user_files, user_workflow};
use import_engine::source_schema::{ColumnSpec, ColumnType};
use import_engine::source_table::{CellValue, SourceTable, TableCell, TableRecord};
use rust_xlsxwriter::Workbook;
use serde_json::json;

/// Lines: two lines per bill, every 50th item is "Áo". Report: one row per
/// bill, every 100th bill missing so the one-side check finds something.
fn workbooks(dir: &Path, rows: u32) -> (std::path::PathBuf, std::path::PathBuf) {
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
    for i in 0..rows {
        let item = if i % 50 == 0 { "Áo" } else { "Quần" };
        sheet
            .write_string(i + 1, 0, format!("HD{:07}", i / 2))
            .unwrap();
        sheet.write_string(i + 1, 1, item).unwrap();
        sheet.write_number(i + 1, 2, 250_000.0).unwrap();
    }
    let left = dir.join("hdct.xlsx");
    lines.save(&left).unwrap();

    let mut report = Workbook::new();
    let sheet = report.add_worksheet();
    sheet.write_string(0, 0, "Báo cáo").unwrap();
    let mut row = 2;
    for bill in 0..rows / 2 {
        if bill % 100 == 7 {
            continue;
        }
        sheet.write_string(row, 1, format!("HD{bill:07}")).unwrap();
        sheet.write_number(row, 2, 500_000.0).unwrap();
        row += 1;
    }
    let right = dir.join("bc.xlsx");
    report.save(&right).unwrap();
    (left, right)
}

#[test]
#[ignore = "performance measurement, run on demand"]
fn run_time_by_row_count() {
    let sizes: Vec<u32> = std::env::var("PERF_ROWS")
        .unwrap_or_else(|_| "10000,50000,100000,200000".into())
        .split(',')
        .map(|s| s.trim().parse().unwrap())
        .collect();
    for rows in sizes {
        let dir = tempfile::tempdir().unwrap();
        let (left, right) = workbooks(dir.path(), rows);
        let size =
            std::fs::metadata(&left).unwrap().len() + std::fs::metadata(&right).unwrap().len();
        // The app's database file and pragmas.
        let mut conn = audit_infrastructure::open_at(&dir.path().join("perf.db")).unwrap();
        apply_migrations(&mut conn).unwrap();
        let key = user_workflow(&mut conn);

        let start = Instant::now();
        let run = run_from_editor(
            &mut conn,
            &key,
            1,
            "2026-12-03",
            &user_files(&left, &right),
            true,
        )
        .unwrap();
        let elapsed = start.elapsed();
        assert!(run.workflow_run_id.is_some(), "{:?}", run.nodes);
        println!(
            "rows {rows:>7} + {:>7} | files {:>6} KB | findings {:>6} | {:>6.2} s",
            rows / 2,
            size / 1024,
            run.findings.len(),
            elapsed.as_secs_f64()
        );
        let steps: Vec<String> = run
            .nodes
            .iter()
            .map(|n| format!("{} {} ms", n.node_id, n.duration_ms))
            .collect();
        println!("    {}", steps.join(", "));
    }
}

/// CMB-009 (CR-046 §3.6): the "Gom nhóm" and "Lọc bảng" steps alone, on
/// 200,000 lines of 20 columns. The fingerprint tells whether a change of the
/// code changed the result.
#[test]
#[ignore = "performance measurement, run on demand"]
fn group_and_filter_time() {
    let columns: Vec<ColumnSpec> = (0..20)
        .map(|i| ColumnSpec {
            key: format!("c{i:02}"),
            label: None,
            letter: None,
            data_type: match i {
                0..10 => ColumnType::Text,
                _ => ColumnType::Money,
            },
            required: false,
        })
        .collect();
    let keys = |range: std::ops::Range<usize>| -> Vec<String> {
        columns[range].iter().map(|c| c.key.clone()).collect()
    };
    for groups in [100_000_u32, 200] {
        let records = (0..200_000_u32)
            .map(|i| TableRecord {
                row: (i + 2).into(),
                cells: columns
                    .iter()
                    .enumerate()
                    .map(|(at, c)| {
                        let value = match (at, c.data_type) {
                            (0, _) => CellValue::Text(format!("HD{:07}", i % groups)),
                            (_, ColumnType::Money) => CellValue::Money(i64::from(i % 977) * 1000),
                            _ => CellValue::Text(format!("giá trị {}", i % 10)),
                        };
                        let cell = TableCell {
                            raw: Some(match &value {
                                CellValue::Text(text) => text.clone(),
                                _ => (i % 977 * 1000).to_string(),
                            }),
                            value,
                            column: "A".into(),
                            row: None,
                        };
                        (c.key.clone(), cell)
                    })
                    .collect(),
                group_rows: Vec::new(),
                parts: Vec::new(),
            })
            .collect();
        let input = UserTable {
            files: Vec::new(),
            schema: serde_json::from_value(json!({
                "name": "S", "code": "S", "sheet": { "kind": "FIRST" },
                "layout": { "kind": "HEADER", "header_row": null }
            }))
            .unwrap(),
            columns: columns.clone(),
            table: SourceTable {
                sheet: "S".into(),
                header_row: Some(1),
                records,
                blank_rows: 3,
                filtered_rows: 4,
                issues: Vec::new(),
            },
            group_by: Vec::new(),
            parts: Vec::new(),
        };
        let group = TableGroup {
            by: keys(0..1),
            once: keys(1..2),
            sum: keys(10..12),
            join: keys(2..3),
            ..TableGroup::default()
        };
        measure(&format!("group, {groups} groups"), || {
            group_table(&input.columns, &input.table, &group).unwrap().1
        });
        let filter = TableFilter {
            columns: keys(0..5),
            rows: Some(("c01".into(), vec!["giá trị 3".into()])),
            days: None,
        };
        measure("filter, 1 line in 10, 5 columns", || {
            filter_table(&input, &filter, 0).unwrap().table.table
        });
    }
}

/// The middle of five times, and a fingerprint of everything returned.
fn measure(what: &str, run: impl Fn() -> SourceTable) {
    let mut times = Vec::new();
    let mut out = None;
    for _ in 0..5 {
        drop(out.take());
        let start = Instant::now();
        out = Some(run());
        times.push(start.elapsed());
    }
    times.sort();
    let mut hasher = DefaultHasher::new();
    format!("{:?}", out.unwrap()).hash(&mut hasher);
    println!("{what}: {:?}, result {:016x}", times[2], hasher.finish());
}

/// CMB-002: 31 day files of about 1.1 MB read before the run, then read by the
/// run from what was kept. `PERF_LINES` sets the lines of a file.
#[test]
#[ignore = "performance measurement, run on demand"]
fn read_31_files_time() {
    use audit_core::read_files::{Columns, ReadCache, read_file, summarize};
    let lines: u32 = std::env::var("PERF_LINES").map_or(6000, |v| v.parse().unwrap());
    let dir = tempfile::tempdir().unwrap();
    let mut size = 0;
    let paths: Vec<_> = (1..=31)
        .map(|day| {
            let mut book = Workbook::new();
            let sheet = book.add_worksheet();
            for col in 0..20_u16 {
                sheet.write_string(0, col, format!("Cột {col}")).unwrap();
            }
            for row in 1..=lines {
                let time = format!("{day:02}/12/2026 {:02}:{:02}", row % 24, row % 60);
                sheet.write_string(row, 0, time).unwrap();
                for col in 1..20_u16 {
                    let value = f64::from((row * 7919 + u32::from(col) * 104_729) % 1_000_003);
                    sheet.write_number(row, col, value).unwrap();
                }
            }
            let path = dir.path().join(format!("{day}.xlsx"));
            book.save(&path).unwrap();
            size += std::fs::metadata(&path).unwrap().len();
            path
        })
        .collect();
    let columns: Vec<_> = (0..20)
        .map(|col| {
            let kind = if col == 0 { "DATE_TIME" } else { "MONEY" };
            json!({ "key": format!("c{col}"), "label": format!("Cột {col}"), "type": kind, "required": true })
        })
        .collect();
    let schema = serde_json::from_value(json!({
        "name": "S", "code": "S", "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null }, "columns": columns
    }))
    .unwrap();
    let cache = ReadCache::default();
    cache.open();
    let start = Instant::now();
    for path in &paths {
        let file = summarize(path, &schema, "v1", Columns::Declared, None, &cache);
        assert_eq!((file.rows, file.error_code), (lines as usize, None));
    }
    println!(
        "31 files, {lines} rows x 20, {} KB each: read {:?}",
        size / 31 / 1024,
        start.elapsed()
    );
    let start = Instant::now();
    for path in &paths {
        read_file(path, &schema, "v1", Columns::Declared, None, Some(&cache)).unwrap();
    }
    println!("31 files again, rows kept or read: {:?}", start.elapsed());
}
