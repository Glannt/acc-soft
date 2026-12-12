//! WF-031 — the step log of a workflow run, what the run inspector shows of
//! it, and the application log written while running, carry codes, counts
//! and durations only: never cell values such as product names, bill codes
//! or amounts (AGENTS.md §6.3, same approach as import-engine's
//! `logging_test`).

mod common;

use std::sync::Mutex;

use audit_core::workflow_store::{rerun, run_detail, run_from_editor};
use common::{database, user_files, user_workbooks, user_workflow};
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
const CELL_VALUES: [&str; 5] = ["Quần", "Giày", "CHHD9", "HD3", "280000"];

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
    let (lines, report) = user_workbooks(dir.path());
    let mut conn = database();
    let key = user_workflow(&mut conn);
    LOGGER.0.lock().unwrap().clear();

    let first = run_from_editor(
        &mut conn,
        &key,
        1,
        "2026-12-03",
        &user_files(&lines, &report),
        true,
    )
    .unwrap();
    let first_id = first.workflow_run_id.clone().unwrap();
    let again = rerun(&mut conn, &first_id).unwrap();
    // The fixture does produce findings about these bills, so the values
    // are in the stored results: only the logs must not carry them.
    assert!(
        first
            .findings
            .iter()
            .any(|f| f.evidence["record"] == "CHHD9" || f.evidence["record"] == "HD3")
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

    for id in [&first_id, &again.workflow_run_id] {
        let detail = run_detail(&conn, id).unwrap();
        assert_clean("run inspector steps", &format!("{:?}", detail.nodes));
        assert_clean("run inspector diagram", &format!("{:?}", detail.graph));
    }
}
