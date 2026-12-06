//! WF-031 — the step log of a workflow run, what the run inspector shows of
//! it, and the application log written while running, carry codes, counts
//! and durations only: never cell values such as product names, bill codes
//! or amounts (AGENTS.md §6.3, same approach as import-engine's
//! `logging_test`).

mod common;

use std::sync::Mutex;

use audit_core::workflow_store::{rerun, run_day, run_detail};
use common::{DetailLine, ReportRow, database, detail_workbook, report_workbook};
use import_engine::persist::{import_daily_summary, import_invoice_detail};
use log::{LevelFilter, Log, Metadata, Record};

struct Capture(Mutex<Vec<String>>);

impl Log for Capture {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn log(&self, record: &Record<'_>) {
        self.0.lock().unwrap().push(record.args().to_string());
    }
    fn flush(&self) {}
}

static LOGGER: Capture = Capture(Mutex::new(Vec::new()));

/// Cell values of the fixture that must not leak.
const CELL_VALUES: [&str; 5] = ["Kem dưỡng SALE", "HDX701", "HDX702", "123456", "117283"];

fn assert_clean(what: &str, text: &str) {
    for value in CELL_VALUES {
        assert!(
            !text.contains(value),
            "{what} contains cell value {value:?}: {text}"
        );
    }
}

// One test function: the logger is process-global.
#[test]
fn step_logs_and_the_run_inspector_carry_no_cell_values() {
    log::set_logger(&LOGGER).unwrap();
    log::set_max_level(LevelFilter::Trace);

    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let line = |code| DetailLine {
        code,
        product: "Kem dưỡng SALE",
        unit_price: 123_456.0,
        unit_discount: 6_173.0,
        discount_percent: 5.0,
        quantity: 1.0,
        invoice_discount: 0.0,
    };
    let detail = detail_workbook(
        dir.path(),
        "HOA DON NGAY 3.12.26.xlsx",
        &[line("HDX701"), line("HDX702")],
    );
    import_invoice_detail(&mut conn, &detail).unwrap();
    let (report, _) = report_workbook(
        dir.path(),
        "BAO CAO CUOI NGAY 3.12.26.xlsx",
        &[ReportRow {
            code: "HDX701",
            gross: 117_283.0,
            discount: 0.0,
            paid: 117_283.0,
        }],
    );
    import_daily_summary(&mut conn, &report).unwrap();
    LOGGER.0.lock().unwrap().clear();

    let first = run_day(&mut conn, "2026-12-03").unwrap();
    let again = rerun(&mut conn, &first.workflow_run_id).unwrap();
    // The fixture does produce findings about these bills, so the values
    // are in the ledger: only the logs must not carry them.
    assert!(
        first
            .run
            .findings
            .iter()
            .any(|f| f.finding.invoice_code.as_deref() == Some("HDX701")
                || f.finding.invoice_code.as_deref() == Some("HDX702"))
    );

    let logs = LOGGER.0.lock().unwrap().join("\n");
    assert_ne!(logs, "");
    assert_clean("application log", &logs);

    let mut statement = conn
        .prepare(
            "SELECT node_id || node_kind || status || COALESCE(skip_json, '')
                    || COALESCE(error_code, '') || missing_inputs_json
             FROM workflow_node_run",
        )
        .unwrap();
    let stored: Vec<String> = statement
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_ne!(stored, Vec::<String>::new());
    assert_clean("workflow_node_run", &stored.join("\n"));

    for id in [&first.workflow_run_id, &again.workflow_run_id] {
        let detail = run_detail(&conn, id).unwrap();
        assert_clean("run inspector steps", &format!("{:?}", detail.nodes));
        assert_clean("run inspector diagram", &format!("{:?}", detail.graph));
    }
}
