import { invoke as rawInvoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

import * as mock from "./mock";
import { catalogWithCodes, graphWithCodes } from "./lib/sourceCodes";
import type {
  ReportTableCatalog,
  AppStatus,
  AuditRun,
  DefinitionVersion,
  EditorRun,
  FileSummary,
  CombineChoice,
  RunDays,
  LeftOutFiles,
  ScannedFile,
  SourceSchemaDefinition,
  CheckInput,
  CheckPreview,
  ClassificationDefinition,
  ClassificationPreview,
  CriteriaSetDefinition,
  CriterionDefinition,
  CriterionUse,
  PreviewSource,
  LibrarySave,
  ReconcilePreview,
  ReconcilePreviewSide,
  SourceRows,
  ReconcileSetDefinition,
  CardLines,
  LinkPreview,
  TableFile,
  SchemaColumn,
  Finding,
  FindingDetail,
  ReviewStatus,
  RunRecords,
  RunResults,
  WorkbookColumns,
  WorkflowCatalog,
  WorkflowDefinition,
  WorkflowGraph,
  WorkflowProblem,
  WorkflowRun,
  WorkflowStats,
  WorkflowRunDetail,
  WorkflowSummary,
  WorkflowVersion,
  VersionDraft,
  OperatorInfo,
  LicenseView,
  Sharing,
  Recipient,
  CopyPreview,
  ReceivedWorkflow,
  SameNameChoice,
} from "./types";

export const isDesktop =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

import { errorCode } from "./lib/errors";

export { errorCode, errorMessage } from "./lib/errors";

/** Fired when a command answers LICENSE_REQUIRED or PERMISSION_DENIED: the session changed. */
export const LICENSE_DENIED_EVENT = "acc-soft:license-denied";

/** Every command goes through here so a refused one makes the UI re-read the session. */
async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await rawInvoke<T>(command, args);
  } catch (error) {
    const code = errorCode(error);
    if (code === "LICENSE_REQUIRED" || code === "PERMISSION_DENIED") {
      window.dispatchEvent(new Event(LICENSE_DENIED_EVENT));
    }
    throw error;
  }
}

export function licenseStatus(): Promise<LicenseView> {
  return isDesktop ? rawInvoke<LicenseView>("license_status") : // raw: a failing status read must not re-trigger itself
     mock.licenseStatus();
}

/** Same name as `LICENSE_CHANGED_EVENT` in `license_client.rs`. */
const LICENSE_CHANGED = "license-changed";

/**
 * Calls `onChange` when the launcher signs in, switches account or signs out
 * (CR-039: the app watches its inbox). Returns the stop function; the browser
 * preview has no launcher, so it never fires there.
 */
export function onLicenseChanged(onChange: () => void): () => void {
  if (!isDesktop) {
    return () => undefined;
  }
  let stopped = false;
  let unlisten: (() => void) | null = null;
  void listen(LICENSE_CHANGED, onChange).then((stop) => {
    if (stopped) {
      stop();
    } else {
      unlisten = stop;
    }
  });
  return () => {
    stopped = true;
    unlisten?.();
  };
}

export function licenseRefresh(): Promise<LicenseView> {
  return isDesktop ? invoke<LicenseView>("license_refresh") : mock.licenseRefresh();
}

export function getStatus(): Promise<AppStatus> {
  return isDesktop ? invoke<AppStatus>("app_status") : mock.getStatus();
}

/** Which file a picker asks for: a sample for a definition, or a file to run. */
export type WorkbookKind = "excel" | "file";

const dialogTitles: Record<WorkbookKind, string> = {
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

/** CR-042: a folder to read a month of files from, or to write "Xuất Excel" files to. */
export async function chooseFolder(title: string): Promise<string | null> {
  if (!isDesktop) {
    return "D:/KiotViet/Tháng 12";
  }
  const selected = await open({ multiple: false, directory: true, title });
  return Array.isArray(selected) ? (selected[0] ?? null) : selected;
}

/** Same name as `RUN_FILES_READ_EVENT` in `run_files.rs`. */
const RUN_FILES_READ = "run-files-read";

/**
 * CMB-002: reads the files a step's folder has, before the run, and keeps them
 * for it. A new call for the same step, or [`closeRunFiles`], stops this one.
 */
export async function readRunFiles(
  step: string,
  schema: string,
  schemaVersion: number | null,
  paths: string[],
  /** "Lấy cả thư mục": also the columns not declared, as the run reads them. */
  combine: boolean,
  /** The column "Gộp các tệp" takes the day from. */
  dateColumn: string | null,
  onProgress: (done: number) => void,
): Promise<FileSummary[]> {
  if (!isDesktop) {
    return mock.readRunFiles(paths);
  }
  const stop = await listen<{ step: string; done: number }>(RUN_FILES_READ, ({ payload }) => {
    if (payload.step === step) {
      onProgress(payload.done);
    }
  });
  try {
    return await invoke<FileSummary[]>("read_run_files", { step, schema, schemaVersion, paths, combine, dateColumn });
  } finally {
    stop();
  }
}

/** Stops reading and forgets the files read; called when the run dialog closes. */
export function closeRunFiles(): Promise<void> {
  return isDesktop ? invoke<void>("close_run_files") : Promise.resolve();
}

export function scanRunFolder(folder: string): Promise<ScannedFile[]> {
  return isDesktop ? invoke<ScannedFile[]>("scan_run_folder", { folder }) : mock.scanRunFolder(folder);
}

/** Re-opens a stored run without running the rules again. */
export function loadAuditRun(runId: string): Promise<AuditRun> {
  return isDesktop ? invoke<AuditRun>("load_audit_run", { runId }) : mock.loadAuditRun(runId);
}

/** WF-093: a stored run's reconciliation tables and its checks by record. */
export function loadRunResults(runId: string): Promise<RunResults> {
  return isDesktop ? invoke<RunResults>("load_run_results", { runId }) : mock.loadRunResults(runId);
}

/** The records of a stored run that passed or were not decided, or those of its step `nodeId`. */
export function loadRunRecords(runId: string, nodeId: string | null): Promise<RunRecords> {
  return isDesktop ? invoke<RunRecords>("load_run_records", { runId, nodeId }) : mock.loadRunRecords(runId, nodeId);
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

/** Runs by status, average duration and latest run of a workflow (WF-160). */
export function getWorkflowStats(key: string): Promise<WorkflowStats> {
  return isDesktop ? invoke<WorkflowStats>("get_workflow_stats", { key }) : mock.getWorkflowStats(key);
}

/** One run with each step's status, counts and duration (WF-031). */
export function getWorkflowRun(workflowRunId: string): Promise<WorkflowRunDetail> {
  return isDesktop
    ? invoke<WorkflowRunDetail>("get_workflow_run", { workflowRunId })
    : mock.getWorkflowRun(workflowRunId);
}

/** CR-046 §7: opens the guide of a step in the default browser; the browser preview has none. */
export function openStepGuide(kind: string): Promise<void> {
  return isDesktop ? invoke<void>("open_step_guide", { kind }) : Promise.resolve();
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

/** The columns of a chosen workbook with suggested types (WF-082, CR-003). */
export function inspectWorkbookColumns(path: string): Promise<WorkbookColumns> {
  return isDesktop
    ? invoke<WorkbookColumns>("inspect_workbook_columns", { path })
    : mock.inspectWorkbookColumns(path);
}

/** Checks a definition being edited without saving it; empty = can be saved. */
export function checkWorkflow(definition: WorkflowDefinition): Promise<WorkflowProblem[]> {
  return isDesktop
    ? invoke<WorkflowProblem[]>("check_workflow", { definition })
    : mock.checkWorkflow(definition);
}

/** CR-023 §3.5 "Lưu": rewrites `version` in place; makes no version. */
export function overwriteWorkflowVersion(key: string, version: number, definition: WorkflowDefinition): Promise<void> {
  return isDesktop
    ? invoke<void>("overwrite_workflow_version", { key, version, definition })
    : mock.overwriteWorkflowVersion(key, version, definition);
}

/** The working draft of one version, if any (CR-007, WF-101). */
export function getVersionDraft(key: string, version: number): Promise<VersionDraft | null> {
  return isDesktop
    ? invoke<VersionDraft | null>("get_version_draft", { key, version })
    : mock.getVersionDraft(key, version);
}

/** "Lưu nháp": overwrites the draft of `version`; makes no version (CR-007). */
export function saveVersionDraft(key: string, version: number, definition: WorkflowDefinition): Promise<void> {
  return isDesktop
    ? invoke<void>("save_version_draft", { key, version, definition })
    : mock.saveVersionDraft(key, version, definition);
}

/** "Bỏ bản nháp": removes the draft of `version` (CR-007). */
export function discardVersionDraft(key: string, version: number): Promise<void> {
  return isDesktop
    ? invoke<void>("discard_version_draft", { key, version })
    : mock.discardVersionDraft(key, version);
}

/** Creates a workflow whose v1 draft is `definition`; returns its key (WF-086). */
export function createWorkflow(
  name: string,
  definition: WorkflowDefinition,
  source?: { key: string; version: number },
): Promise<string> {
  return isDesktop
    ? invoke<string>("create_workflow", { name, definition, sourceKey: source?.key, sourceVersion: source?.version })
    : mock.createWorkflow(name, definition);
}

/** "Đổi tên": only the display name changes (WF-086). */
export function renameWorkflow(key: string, name: string): Promise<void> {
  return isDesktop ? invoke<void>("rename_workflow", { key, name }) : mock.renameWorkflow(key, name);
}

/** "Lưu trữ": hidden from the default list, never deleted (WF-086). */
export function archiveWorkflow(key: string): Promise<void> {
  return isDesktop ? invoke<void>("archive_workflow", { key }) : mock.archiveWorkflow(key);
}

/** "Hiện lại" an archived workflow (WF-086). */
export function restoreWorkflow(key: string): Promise<void> {
  return isDesktop ? invoke<void>("restore_workflow", { key }) : mock.restoreWorkflow(key);
}

// CR-040: a workflow is sent to another account as an independent copy.

/** The switch "Cho phép chia sẻ quy trình"; sets it when `enabled` is given. */
export function sharingSettings(enabled?: boolean): Promise<Sharing> {
  return isDesktop ? invoke<Sharing>("sharing_settings", { enabled }) : mock.sharingSettings(enabled);
}

/** Every text a copy of this version would carry. */
export function prepareWorkflowCopy(key: string, version: number): Promise<CopyPreview> {
  return isDesktop
    ? invoke<CopyPreview>("prepare_workflow_copy", { key, version })
    : mock.prepareWorkflowCopy(key, version);
}

export function findRecipient(code: string): Promise<Recipient> {
  return isDesktop ? invoke<Recipient>("find_recipient", { code }) : mock.findRecipient(code);
}

/** `id` names this sending: a retry with the same id arrives once. */
export function sendWorkflowCopy(sending: {
  id: string;
  key: string;
  version: number;
  sha256: string;
  code: string;
}): Promise<void> {
  return isDesktop ? invoke<void>("send_workflow_copy", sending) : mock.sendWorkflowCopy();
}

export function listReceivedWorkflows(): Promise<ReceivedWorkflow[]> {
  return isDesktop ? invoke<ReceivedWorkflow[]>("list_received_workflows") : mock.listReceivedWorkflows();
}

/** "Nhận": the key of the workflow made or written over. `ask` fails with WORKFLOW_NAME_TAKEN on a taken name. */
export function receiveWorkflow(id: string, onSameName: SameNameChoice): Promise<string> {
  return isDesktop
    ? invoke<string>("receive_workflow", { id, onSameName })
    : mock.receiveWorkflow(id, onSameName);
}

/** "Bỏ qua". */
export function dismissReceivedWorkflow(id: string): Promise<void> {
  return isDesktop ? invoke<void>("dismiss_received_workflow", { id }) : mock.dismissReceivedWorkflow(id);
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

/** Builds the reconciliation table of a set from two sample files; nothing is stored. */
/** Reads one chosen file through a schema, not stored (WF-087). */
export function previewSourceTable(source: PreviewSource): Promise<ReconcilePreviewSide> {
  return isDesktop
    ? invoke<ReconcilePreviewSide>("preview_source_table", { source })
    : mock.previewSourceTable(source);
}

/** One page of a picked file as a run step will read it (WF-097). */
export function readSourceRows(
  path: string,
  schema: string,
  schemaVersion: number | null,
  offset: number,
  limit: number,
  query: string | null = null,
  table: string | null = null,
): Promise<SourceRows> {
  return isDesktop
    ? invoke<SourceRows>("read_source_rows", { path, schema, schemaVersion, offset, limit, query, table })
    : mock.readSourceRows(path, schema, schemaVersion, offset, limit, table);
}

/** CR-044 §6: the lines of an order, only while the file is the one the run read. */
export function readCardLines(source: TableFile, rows: number[]): Promise<CardLines> {
  const { path, sha256, schema, schema_version: schemaVersion } = source;
  return isDesktop
    ? invoke<CardLines>("read_card_lines", { path, sha256, schema, schemaVersion, rows })
    : mock.readCardLines();
}

/** CR-044 §6: tries a "Ghép bảng" step of the unsaved definition on sample files. */
export function previewLink(
  definition: WorkflowDefinition,
  step: string,
  files: Record<string, string[]>,
  query: string,
): Promise<LinkPreview> {
  return isDesktop
    ? invoke<LinkPreview>("preview_link", { definition, step, files, query })
    : mock.previewLink();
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

/** CR-033: the shared criteria library. */
export function listCriteriaLibrary(): Promise<DefinitionVersion<CriterionDefinition>[]> {
  return isDesktop
    ? invoke<DefinitionVersion<CriterionDefinition>[]>("list_criteria_library")
    : mock.listCriteriaLibrary();
}

/** CR-033: saves a library criterion; the sets that copy it get the new content. */
export function saveLibraryCriterion(key: string, definition: CriterionDefinition): Promise<LibrarySave> {
  return isDesktop
    ? invoke<LibrarySave>("save_library_criterion", { key, definition })
    : mock.saveLibraryCriterion(key, definition);
}

/** CR-033 (Q-33.2): the sets copying a library criterion and the workflows reading them. */
export function criterionUsage(key: string): Promise<CriterionUse[]> {
  return isDesktop ? invoke<CriterionUse[]>("criterion_usage", { key }) : mock.criterionUsage(key);
}

/** CR-033 (Q-33.2): "Xóa" a library criterion (archived; sets keep their copy). */
export function archiveLibraryCriterion(key: string): Promise<void> {
  return isDesktop ? invoke<void>("archive_library_criterion", { key }) : mock.archiveLibraryCriterion(key);
}

/** WF-113 (CR-010 §6.4): the operators a criteria set may use. */
/** CR-038: columns of the end-of-day preset's tables and its default tables. */
export function reportTableCatalog(): Promise<ReportTableCatalog> {
  return isDesktop ? invoke<ReportTableCatalog>("report_table_catalog") : mock.reportTableCatalog();
}

export function listOperators(): Promise<OperatorInfo[]> {
  return isDesktop ? invoke<OperatorInfo[]>("list_operators") : mock.listOperators();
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
  leftColumns: SchemaColumn[],
): Promise<SchemaColumn[]> {
  return isDesktop
    ? invoke<SchemaColumn[]>("reconcile_table_columns", { definition, leftColumns })
    : mock.reconcileTableColumns(definition);
}

/** CR-044 §5: the conditions of the "Phân loại" steps. */
export function listClassifications(): Promise<DefinitionVersion<ClassificationDefinition>[]> {
  return isDesktop
    ? invoke<DefinitionVersion<ClassificationDefinition>[]>("list_classifications")
    : mock.listClassifications();
}

/** Saves the conditions of a "Phân loại" step: under a new key, or `basedOn` when nothing changed. */
export function saveClassification(
  basedOn: string | null,
  definition: ClassificationDefinition,
): Promise<DefinitionVersion<ClassificationDefinition>> {
  return isDesktop
    ? invoke<DefinitionVersion<ClassificationDefinition>>("save_classification", { basedOn, definition })
    : mock.saveClassification(basedOn, definition);
}

/** Counts a sample file's rows by class; nothing is stored. */
export function previewClassification(
  source: PreviewSource,
  definition: ClassificationDefinition,
): Promise<ClassificationPreview> {
  return isDesktop
    ? invoke<ClassificationPreview>("preview_classification", { source, definition })
    : mock.previewClassification(source, definition);
}

/** Runs a criteria set on sample files; nothing is stored. */
export function previewCriteria(input: CheckInput, definition: CriteriaSetDefinition): Promise<CheckPreview> {
  return isDesktop
    ? invoke<CheckPreview>("preview_criteria", { input, definition })
    : mock.previewCriteria(input, definition);
}

/** CR-019: "Chạy thử" runs the editor's unsaved definition; nothing is stored. */
export function runWorkflowDraft(
  definition: WorkflowDefinition,
  date: string,
  files: Record<string, string[]>,
  leftOut: Record<string, LeftOutFiles> = {},
  choices: Record<string, CombineChoice[]> = {},
  ranges: Record<string, RunDays> = {},
): Promise<EditorRun> {
  return isDesktop
    ? invoke<EditorRun>("run_workflow_draft", { definition, date, files, options: { leftOut, choices, ranges } })
    : mock.runWorkflowDraft(definition, date, files, leftOut, choices, ranges);
}

/**
 * Runs a saved workflow version with the files of each file step (WF-078).
 * CR-023: kept in memory only unless `store` ("Luôn lưu khi chạy").
 */
export function runWorkflowFromEditor(
  key: string,
  version: number,
  date: string,
  files: Record<string, string[]>,
  store = false,
  outputDir: string | null = null,
  leftOut: Record<string, LeftOutFiles> = {},
  choices: Record<string, CombineChoice[]> = {},
  ranges: Record<string, RunDays> = {},
): Promise<EditorRun> {
  return isDesktop
    ? invoke<EditorRun>("run_workflow_from_editor", { key, version, date, files, options: { store, outputDir, leftOut, choices, ranges } })
    : mock.runWorkflowFromEditor(key, version, date, files, leftOut, store, choices, ranges);
}

