//! WF-146 (CR-018): how many rows one run handles quickly. Ignored by default;
//! run in release with
//! `cargo test -p audit-core --release --test perf_test -- --ignored --nocapture`.
//! `PERF_ROWS=10000,100000` picks the sizes (lines file; the report has half).

mod common;

use std::path::Path;
use std::time::Instant;

use audit_core::workflow_store::run_from_editor;
use audit_infrastructure::apply_migrations;
use common::{user_files, user_workflow};
use rust_xlsxwriter::Workbook;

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
