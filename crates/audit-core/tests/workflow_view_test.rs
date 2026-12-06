//! WF-030: a stored workflow version can be read as a diagram (steps with
//! catalog names and positions, connections with what travels on them).
//! WF-031: a logged run can be read step by step — status, counts,
//! duration, why a step was skipped, and which finding codes a rule step
//! produced — and the run list says which runs can be run again.

mod common;

use audit_core::reconcile_profile::ReconcileProfile;
use audit_core::repository::save_reconcile;
use audit_core::workflow_store::{
    BUILTIN_LEDGER, VersionStatus, activate, ensure_builtin_workflows, graph, list_runs,
    list_workflows, rerun, run_day, run_detail, save_draft,
};
use common::{DetailLine, ReportRow, database, detail_workbook, report_workbook};
use import_engine::persist::{import_daily_summary, import_invoice_detail};
use serde_json::Value;
use workflow_engine::template::DAILY_AUDIT_LEDGER;

const DAY: &str = "2026-12-03";

fn line(code: &str) -> DetailLine<'_> {
    DetailLine {
        code,
        product: "Kem dưỡng SALE",
        unit_price: 100_000.0,
        unit_discount: 5_000.0,
        discount_percent: 5.0,
        quantity: 1.0,
        invoice_discount: 0.0,
    }
}

#[test]
fn the_active_version_reads_as_a_diagram() {
    let conn = database();
    ensure_builtin_workflows(&conn).unwrap();

    let workflows = list_workflows(&conn).unwrap();
    let ledger = workflows.iter().find(|w| w.key == BUILTIN_LEDGER).unwrap();
    assert_eq!(ledger.name, "Đối soát ngày từ dữ liệu đã nhập");
    assert_eq!(ledger.active_version, Some(1));

    let diagram = graph(&conn, BUILTIN_LEDGER, None).unwrap();
    assert_eq!(diagram.info.version, 1);
    assert_eq!(diagram.info.status, VersionStatus::Active);
    let definition: Value = serde_json::from_str(DAILY_AUDIT_LEDGER).unwrap();
    assert_eq!(
        diagram.nodes.len(),
        definition["nodes"].as_array().unwrap().len()
    );
    assert_eq!(
        diagram.edges.len(),
        definition["edges"].as_array().unwrap().len()
    );

    let reconcile = diagram
        .nodes
        .iter()
        .find(|n| n.id == "step2_reconcile")
        .unwrap();
    assert_eq!(reconcile.label, "Bước 2 · Hóa đơn ↔ báo cáo");
    assert!(reconcile.is_rule);
    assert_eq!(reconcile.position, Some((480.0, 200.0)));
    assert!(
        !diagram
            .nodes
            .iter()
            .find(|n| n.id == "merge")
            .unwrap()
            .is_rule
    );

    let into_step1 = diagram
        .edges
        .iter()
        .find(|e| e.to_node == "step1_sale")
        .unwrap();
    assert_eq!(into_step1.data_label, "Chi tiết hóa đơn");
    let into_save = diagram.edges.iter().find(|e| e.to_node == "save").unwrap();
    assert_eq!(into_save.data_label, "Kết quả đối soát");
}

#[test]
fn an_older_or_draft_version_can_be_viewed_but_unknown_ones_cannot() {
    let conn = database();
    ensure_builtin_workflows(&conn).unwrap();
    let mut without_step4: Value = serde_json::from_str(DAILY_AUDIT_LEDGER).unwrap();
    without_step4["nodes"]
        .as_array_mut()
        .unwrap()
        .retain(|node| node["id"] != "step4_returns");
    without_step4["edges"]
        .as_array_mut()
        .unwrap()
        .retain(|edge| {
            edge["from"]["node"] != "step4_returns" && edge["to"]["node"] != "step4_returns"
        });
    save_draft(&conn, BUILTIN_LEDGER, &without_step4.to_string(), None).unwrap();

    // The draft does not run, so the diagram shown by default stays v1.
    assert_eq!(graph(&conn, BUILTIN_LEDGER, None).unwrap().info.version, 1);
    let draft = graph(&conn, BUILTIN_LEDGER, Some(2)).unwrap();
    assert_eq!(draft.info.status, VersionStatus::Draft);
    assert!(draft.nodes.iter().all(|n| n.id != "step4_returns"));

    activate(&conn, BUILTIN_LEDGER, 2, None).unwrap();
    assert_eq!(graph(&conn, BUILTIN_LEDGER, None).unwrap().info.version, 2);
    assert_eq!(
        graph(&conn, BUILTIN_LEDGER, Some(1)).unwrap().info.status,
        VersionStatus::Retired
    );

    assert_eq!(
        graph(&conn, BUILTIN_LEDGER, Some(9)).unwrap_err().code(),
        "WORKFLOW_VERSION_NOT_FOUND"
    );
    assert_eq!(
        graph(&conn, "nope", None).unwrap_err().code(),
        "WORKFLOW_NOT_FOUND"
    );
}

#[test]
fn a_run_reads_step_by_step_with_the_codes_each_rule_step_produced() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let detail = detail_workbook(
        dir.path(),
        "HOA DON NGAY 3.12.26.xlsx",
        &[line("HD1"), line("HD2")],
    );
    import_invoice_detail(&mut conn, &detail).unwrap();
    // A custom pair (NO01) shows up among the codes of step 2.
    let mut pairs = ReconcileProfile::default();
    let mut custom = pairs.pairs[0].clone();
    custom.code = "NO01".to_string();
    pairs.pairs.push(custom);
    save_reconcile(&conn, &pairs, None).unwrap();

    // No end-of-day report: the report branch has no data, the run is PARTIAL.
    let first = run_day(&mut conn, DAY).unwrap();
    // Later the custom pair is removed; the old run still shows the codes
    // of the profile version it was pinned to.
    save_reconcile(&conn, &ReconcileProfile::default(), None).unwrap();
    let detail = run_detail(&conn, &first.workflow_run_id).unwrap();
    assert_eq!(detail.run.status, "PARTIAL");
    assert_eq!(detail.run.trigger, "manual");
    assert_eq!(detail.run.business_date, DAY);
    assert_eq!(
        detail.run.audit_run_id.as_deref(),
        Some(first.run.id.as_str())
    );
    assert!(detail.run.rerunnable);
    assert_eq!(detail.graph.info.version, 1);

    let inputs = detail.inputs.as_ref().unwrap();
    assert_eq!(inputs.keyword_version, Some(1));
    assert_eq!(inputs.reconcile_profile_version, Some(2));
    assert_eq!(inputs.sources.len(), 1);
    assert_eq!(inputs.sources[0].file_name, "HOA DON NGAY 3.12.26.xlsx");
    assert_eq!(inputs.sources[0].sha256.len(), 64);

    let step = |id: &str| detail.nodes.iter().find(|n| n.node_id == id).unwrap();
    // Every step of the version is logged, in execution order.
    assert_eq!(detail.nodes.len(), detail.graph.nodes.len());
    assert!(detail.nodes.windows(2).all(|w| w[0].seq < w[1].seq));

    assert_eq!(step("daily").status, "INSUFFICIENT_DATA");
    assert_eq!(
        step("daily").error_code.as_deref(),
        Some("LEDGER_DAY_NOT_IMPORTED")
    );
    let skipped = step("step2_reconcile");
    assert_eq!(skipped.status, "SKIPPED");
    assert_eq!(skipped.skip.as_ref().unwrap()["kind"], "UPSTREAM_FAILED");
    assert_eq!(skipped.skip.as_ref().unwrap()["node"], "daily");
    assert_eq!(
        skipped.rule_codes,
        ["BC01", "BC02", "BC03", "BC04", "BC05", "NO01"]
    );

    let sale = step("step1_sale");
    assert_eq!(sale.status, "SUCCEEDED");
    assert_eq!(sale.rule_codes, ["DG06"]);
    assert_eq!(sale.records_in, 2);
    let dg06 = first
        .run
        .findings
        .iter()
        .filter(|f| f.finding.rule_code == "DG06")
        .count();
    assert_eq!(sale.records_out, i64::try_from(dg06).unwrap());
    assert_eq!(step("step1_stacked").rule_codes, ["DG01"]);
    assert_eq!(step("step4_returns").rule_codes, ["RT01"]);
    assert_eq!(step("merge").rule_codes, Vec::<String>::new());
    assert_eq!(
        step("merge").missing_inputs,
        ["step2_reconcile", "step4_returns"]
    );

    // A re-run is listed first and points to the run it repeats.
    let again = rerun(&mut conn, &first.workflow_run_id).unwrap();
    let runs = list_runs(&conn, BUILTIN_LEDGER, 50).unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].id, again.workflow_run_id);
    assert_eq!(runs[0].trigger, "rerun");
    assert_eq!(
        runs[0].rerun_of.as_deref(),
        Some(first.workflow_run_id.as_str())
    );
    assert_eq!(runs[1].id, first.workflow_run_id);
    assert_eq!(list_runs(&conn, BUILTIN_LEDGER, 1).unwrap().len(), 1);

    assert_eq!(
        run_detail(&conn, "nope").unwrap_err().code(),
        "WORKFLOW_RUN_NOT_FOUND"
    );
}

#[test]
fn a_full_run_with_a_report_completes_every_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let detail = detail_workbook(dir.path(), "HOA DON NGAY 3.12.26.xlsx", &[line("HD1")]);
    import_invoice_detail(&mut conn, &detail).unwrap();
    let (report, _) = report_workbook(
        dir.path(),
        "BAO CAO CUOI NGAY 3.12.26.xlsx",
        &[ReportRow {
            code: "HD1",
            gross: 95_000.0,
            discount: 0.0,
            paid: 95_000.0,
        }],
    );
    import_daily_summary(&mut conn, &report).unwrap();

    let run = run_day(&mut conn, DAY).unwrap();
    let detail = run_detail(&conn, &run.workflow_run_id).unwrap();
    assert_eq!(detail.run.status, "COMPLETED");
    assert!(
        detail.nodes.iter().all(|n| n.status == "SUCCEEDED"),
        "{:?}",
        detail.nodes
    );
    assert_eq!(detail.inputs.unwrap().sources.len(), 2);
}
