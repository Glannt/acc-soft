import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

import * as mock from "./mock";
import { catalogWithCodes, graphWithCodes } from "./lib/sourceCodes";
import type {
  AppStatus,
  AuditRun,
  BusinessDay,
  DefinitionKind,
  DefinitionStatus,
  DefinitionVersion,
  EditorRun,
  Lifecycle,
  SourceSchemaDefinition,
  CheckInput,
  CheckPreview,
  CriteriaSetDefinition,
  ReconcilePreview,
  ReconcilePreviewSide,
  ReconcileSetDefinition,
  SchemaColumn,
  Finding,
  FindingDetail,
  KeywordSet,
  ReviewStatus,
  RunSummary,
  DailySummaryRow,
  ImportBatch,
  ImportKind,
  ImportOutcome,
  InvoiceRow,
  Mapping,
  ProfileKind,
  ValidationReport,
  WorkbookColumns,
  WorkbookHeaders,
  WorkflowCatalog,
  WorkflowDefinition,
  WorkflowGraph,
  WorkflowProblem,
  WorkflowRun,
  WorkflowRunDetail,
  WorkflowSummary,
  WorkflowVersion,
} from "./types";

export const isDesktop =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const validateCommandFor: Record<ImportKind, string> = {
  daily: "validate_daily_summary",
  invoices: "validate_invoice_detail",
};

const commandFor: Record<ImportKind, string> = {
  daily: "import_daily_summary",
  invoices: "import_invoice_detail",
};

export { errorCode, errorMessage } from "./lib/errors";

export function getStatus(): Promise<AppStatus> {
  return isDesktop ? invoke<AppStatus>("app_status") : mock.getStatus();
}

export function listDailySummary(query = ""): Promise<DailySummaryRow[]> {
  return isDesktop
    ? invoke<DailySummaryRow[]>("list_daily_summary", { query, limit: 200, offset: 0 })
    : mock.listDailySummary(query);
}

export function listInvoices(query = ""): Promise<InvoiceRow[]> {
  return isDesktop
    ? invoke<InvoiceRow[]>("list_invoices", { query, limit: 200, offset: 0 })
    : mock.listInvoices(query);
}

export function listImportBatches(): Promise<ImportBatch[]> {
  return isDesktop ? invoke<ImportBatch[]>("list_import_batches") : mock.listImportBatches();
}

/** Which file a picker asks for: an import, a sample for a definition, or a file to run. */
export type WorkbookKind = ImportKind | "returns" | "excel" | "file";

const dialogTitles: Record<WorkbookKind, string> = {
  daily: "Chọn báo cáo cuối ngày",
  invoices: "Chọn chi tiết hóa đơn",
  returns: "Chọn danh sách trả hàng",
  excel: "Chọn tệp Excel",
  file: "Chọn tệp Excel",
};

/**
 * Browser preview: the user picks a real file with the browser's own dialog.
 * The browser gives only its name, so the preview keeps using sample data,
 * which mock readers use to recognise the kind of file.
 */
function pickInBrowser(): Promise<string | null> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = ".xls,.xlsx,.xlsm";
    input.addEventListener("change", () => {
      const file = input.files?.[0];
      resolve(file ? file.name : null);
    });
    input.addEventListener("cancel", () => resolve(null));
    input.click();
  });
}

export async function chooseWorkbook(kind: WorkbookKind): Promise<string | null> {
  if (!isDesktop) {
    return pickInBrowser();
  }

  const selected = await open({
    multiple: false,
    directory: false,
    title: dialogTitles[kind],
    filters: [
      {
        name: "Bảng tính Excel",
        extensions: ["xls", "xlsx", "xlsm"],
      },
    ],
  });

  if (Array.isArray(selected)) {
    return selected[0] ?? null;
  }
  return selected;
}

export function importWorkbook(kind: ImportKind, path: string): Promise<ImportOutcome> {
  return isDesktop
    ? invoke<ImportOutcome>(commandFor[kind], { path })
    : mock.importWorkbook(kind, path);
}

/** Checks a workbook without writing anything (DATA-010). */
export function validateWorkbook(kind: ImportKind, path: string): Promise<ValidationReport> {
  return isDesktop
    ? invoke<ValidationReport>(validateCommandFor[kind], { path })
    : mock.validateWorkbook(kind, path);
}

/** Business days that have imported data, newest first. */
export function listBusinessDays(): Promise<BusinessDay[]> {
  return isDesktop ? invoke<BusinessDay[]>("list_business_days") : mock.listBusinessDays();
}

/** Runs the CR-001 audit for one business day (YYYY-MM-DD) and stores it. */
export function runAudit(date: string): Promise<AuditRun> {
  return isDesktop ? invoke<AuditRun>("run_audit", { date }) : mock.runAudit(date);
}

/** Stored runs of one business day, newest first (APP-014). */
export function listAuditRuns(date: string): Promise<RunSummary[]> {
  return isDesktop ? invoke<RunSummary[]>("list_audit_runs", { date }) : mock.listAuditRuns(date);
}

/** Re-opens a stored run without running the rules again. */
export function loadAuditRun(runId: string): Promise<AuditRun> {
  return isDesktop ? invoke<AuditRun>("load_audit_run", { runId }) : mock.loadAuditRun(runId);
}

/** One finding with its bill, report rows and review history (APP-010). */
export function getFindingDetail(findingId: string): Promise<FindingDetail> {
  return isDesktop
    ? invoke<FindingDetail>("get_finding_detail", { findingId })
    : mock.getFindingDetail(findingId);
}

/** Changes the review status of a finding (APP-011/012). */
export function setFindingStatus(
  findingId: string,
  status: ReviewStatus,
  note: string | null,
): Promise<Finding> {
  return isDesktop
    ? invoke<Finding>("set_finding_status", { findingId, status, note })
    : mock.setFindingStatus(findingId, status, note);
}

/** Active SALE keywords and every earlier version (AC-DG-001). */
export function getSaleKeywords(): Promise<KeywordSet> {
  return isDesktop ? invoke<KeywordSet>("get_sale_keywords") : mock.getSaleKeywords();
}

export function saveSaleKeywords(keywords: string[], note: string | null): Promise<KeywordSet> {
  return isDesktop
    ? invoke<KeywordSet>("save_sale_keywords", { keywords, note })
    : mock.saveSaleKeywords(keywords, note);
}

/** Every mapping profile with history, plus the field catalog (WF-003). */
export function getMapping(): Promise<Mapping> {
  return isDesktop ? invoke<Mapping>("get_mapping") : mock.getMapping();
}

/** Saves a new version of one profile; earlier imports and runs keep theirs. */
export function saveMapping(
  kind: ProfileKind,
  definition: unknown,
  note: string | null,
): Promise<Mapping> {
  return isDesktop
    ? invoke<Mapping>("save_mapping", { kind, definition, note })
    : mock.saveMapping(kind, definition, note);
}

/** Checks a workbook with a draft source profile, before saving it. */
export function checkWithMapping(
  kind: ProfileKind,
  path: string,
  definition: unknown,
): Promise<ValidationReport> {
  return isDesktop
    ? invoke<ValidationReport>("check_with_mapping", { kind, path, definition })
    : mock.checkWithMapping(kind, path, definition);
}

/** Runs a logged workflow run again with exactly what it used (WF-021). */
export function rerunWorkflowRun(workflowRunId: string): Promise<AuditRun> {
  return isDesktop
    ? invoke<AuditRun>("rerun_workflow_run", { workflowRunId })
    : mock.rerunWorkflowRun(workflowRunId);
}

/** Versions of a workflow with their status (WF-020). */
export function listWorkflowVersions(key: string): Promise<WorkflowVersion[]> {
  return isDesktop
    ? invoke<WorkflowVersion[]>("list_workflow_versions", { key })
    : mock.listWorkflowVersions(key);
}

/** Stored workflows (WF-030). */
export function listWorkflows(): Promise<WorkflowSummary[]> {
  return isDesktop ? invoke<WorkflowSummary[]>("list_workflows") : mock.listWorkflows();
}

/** One version as a diagram; the active one when `version` is null (WF-030). */
export async function getWorkflowGraph(key: string, version: number | null): Promise<WorkflowGraph> {
  const [graph, catalog] = await Promise.all([
    isDesktop ? invoke<WorkflowGraph>("get_workflow_graph", { key, version }) : mock.getWorkflowGraph(key, version),
    rawCatalog(),
  ]);
  return graphWithCodes(graph, catalog.sourceCodes);
}

/** Latest runs of a workflow, newest first (WF-031). */
export function listWorkflowRuns(key: string): Promise<WorkflowRun[]> {
  return isDesktop
    ? invoke<WorkflowRun[]>("list_workflow_runs", { key, limit: 50 })
    : mock.listWorkflowRuns(key);
}

/** One run with each step's status, counts and duration (WF-031). */
export function getWorkflowRun(workflowRunId: string): Promise<WorkflowRunDetail> {
  return isDesktop
    ? invoke<WorkflowRunDetail>("get_workflow_run", { workflowRunId })
    : mock.getWorkflowRun(workflowRunId);
}

function rawCatalog(): Promise<WorkflowCatalog> {
  return isDesktop ? invoke<WorkflowCatalog>("get_workflow_catalog") : mock.getWorkflowCatalog();
}

/**
 * The node catalog with port types and parameters (WF-040); labels and
 * descriptions carry the user's short codes of the source files.
 */
export async function getWorkflowCatalog(): Promise<WorkflowCatalog> {
  return catalogWithCodes(await rawCatalog());
}

/** Header labels and column letters of a workbook's first sheet; no data values. */
export function readWorkbookHeaders(path: string): Promise<WorkbookHeaders> {
  return isDesktop
    ? invoke<WorkbookHeaders>("read_workbook_headers", { path })
    : mock.readWorkbookHeaders(path);
}

/** The columns of a chosen workbook with suggested types (WF-082, CR-003). */
export function inspectWorkbookColumns(path: string): Promise<WorkbookColumns> {
  return isDesktop
    ? invoke<WorkbookColumns>("inspect_workbook_columns", { path })
    : mock.inspectWorkbookColumns(path);
}

/** Checks a definition being edited without saving it; empty = can be saved. */
export function checkWorkflow(key: string, definition: WorkflowDefinition): Promise<WorkflowProblem[]> {
  return isDesktop
    ? invoke<WorkflowProblem[]>("check_workflow", { key, definition })
    : mock.checkWorkflow(key, definition);
}

/** Saves a checked definition as a new draft version; returns its number. */
export function saveWorkflowDraft(
  key: string,
  definition: WorkflowDefinition,
  note: string | null,
): Promise<number> {
  return isDesktop
    ? invoke<number>("save_workflow_draft", { key, definition, note })
    : mock.saveWorkflowDraft(key, definition, note);
}

/** Creates a workflow whose v1 draft is `definition`; returns its key (WF-086). */
export function createWorkflow(name: string, definition: WorkflowDefinition): Promise<string> {
  return isDesktop ? invoke<string>("create_workflow", { name, definition }) : mock.createWorkflow(name, definition);
}

/** Makes a saved version the one that runs; the previous one retires. */
export function activateWorkflowVersion(key: string, version: number, note: string | null): Promise<void> {
  return isDesktop
    ? invoke<void>("activate_workflow_version", { key, version, note })
    : mock.activateWorkflowVersion(key, version, note);
}

/** The newest version of every Excel file schema (WF-073). */
export function listSourceSchemas(): Promise<DefinitionVersion<SourceSchemaDefinition>[]> {
  return isDesktop
    ? invoke<DefinitionVersion<SourceSchemaDefinition>[]>("list_source_schemas")
    : mock.listSourceSchemas();
}

/** Saves an Excel file schema as a new draft version (same content keeps the newest). */
export function saveSourceSchema(
  key: string,
  definition: SourceSchemaDefinition,
  reason: string | null,
): Promise<DefinitionVersion<SourceSchemaDefinition>> {
  return isDesktop
    ? invoke<DefinitionVersion<SourceSchemaDefinition>>("save_source_schema", { key, definition, reason })
    : mock.saveSourceSchema(key, definition, reason);
}

/** The newest version of every reconcile set (WF-077). */
export function listReconcileSets(): Promise<DefinitionVersion<ReconcileSetDefinition>[]> {
  return isDesktop
    ? invoke<DefinitionVersion<ReconcileSetDefinition>[]>("list_reconcile_sets")
    : mock.listReconcileSets();
}

/** Saves a reconcile set as a new draft version (same content keeps the newest). */
export function saveReconcileSet(
  key: string,
  definition: ReconcileSetDefinition,
  reason: string | null,
): Promise<DefinitionVersion<ReconcileSetDefinition>> {
  return isDesktop
    ? invoke<DefinitionVersion<ReconcileSetDefinition>>("save_reconcile_set", { key, definition, reason })
    : mock.saveReconcileSet(key, definition, reason);
}

/** One side of a preview: a sample file and the schema to read it with. */
export interface PreviewSource {
  path: string;
  schema: SourceSchemaDefinition;
}

/** Builds the reconciliation table of a set from two sample files; nothing is stored. */
/** Reads one chosen file through a schema, not stored (WF-087). */
export function previewSourceTable(source: PreviewSource): Promise<ReconcilePreviewSide> {
  return isDesktop
    ? invoke<ReconcilePreviewSide>("preview_source_table", { source })
    : mock.previewSourceTable(source);
}

export function previewReconcile(
  left: PreviewSource,
  right: PreviewSource,
  definition: ReconcileSetDefinition,
): Promise<ReconcilePreview> {
  return isDesktop
    ? invoke<ReconcilePreview>("preview_reconcile", { left, right, definition })
    : mock.previewReconcile(left, right, definition);
}

/** The newest version of every criteria set (WF-075). */
export function listCriteriaSets(): Promise<DefinitionVersion<CriteriaSetDefinition>[]> {
  return isDesktop
    ? invoke<DefinitionVersion<CriteriaSetDefinition>[]>("list_criteria_sets")
    : mock.listCriteriaSets();
}

/** Saves a criteria set as a new draft version (same content keeps the newest). */
export function saveCriteriaSet(
  key: string,
  definition: CriteriaSetDefinition,
  reason: string | null,
): Promise<DefinitionVersion<CriteriaSetDefinition>> {
  return isDesktop
    ? invoke<DefinitionVersion<CriteriaSetDefinition>>("save_criteria_set", { key, definition, reason })
    : mock.saveCriteriaSet(key, definition, reason);
}

/** The columns a check can read on a reconcile set's table (Q-3). */
export function reconcileTableColumns(
  definition: ReconcileSetDefinition,
  leftSchema: SourceSchemaDefinition,
): Promise<SchemaColumn[]> {
  return isDesktop
    ? invoke<SchemaColumn[]>("reconcile_table_columns", { definition, leftSchema })
    : mock.reconcileTableColumns(definition, leftSchema);
}

/** Runs a criteria set on sample files; nothing is stored. */
export function previewCriteria(input: CheckInput, definition: CriteriaSetDefinition): Promise<CheckPreview> {
  return isDesktop
    ? invoke<CheckPreview>("preview_criteria", { input, definition })
    : mock.previewCriteria(input, definition);
}

/**
 * Runs a saved workflow version with one file per file step (WF-078). A real,
 * stored run only when the version and every user definition are active;
 * otherwise a trial run that stores nothing.
 */
export function runWorkflowFromEditor(
  key: string,
  version: number,
  date: string,
  files: Record<string, string>,
): Promise<EditorRun> {
  return isDesktop
    ? invoke<EditorRun>("run_workflow_from_editor", { key, version, date, files })
    : mock.runWorkflowFromEditor(key, version, date, files);
}

/** Every version of a user definition and its status history (WF-079). */
export function definitionLifecycle(kind: DefinitionKind, key: string): Promise<Lifecycle> {
  return isDesktop
    ? invoke<Lifecycle>("definition_lifecycle", { kind, key })
    : mock.definitionLifecycle(kind, key);
}

/** Moves one version a step along its lifecycle; Rust refuses a skipped step. */
export function setDefinitionStatus(
  kind: DefinitionKind,
  key: string,
  version: number,
  status: DefinitionStatus,
  reason: string | null,
): Promise<Lifecycle> {
  return isDesktop
    ? invoke<Lifecycle>("set_definition_status", { kind, key, version, status, reason })
    : mock.setDefinitionStatus(kind, key, version, status, reason);
}
