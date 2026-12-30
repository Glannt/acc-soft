// UI contract v0.11.0 — mirrors `src-tauri/src/views.rs`.
// Update both sides together; never let the shapes drift silently.

export type FileType = "DAILY_SUMMARY" | "INVOICE_DETAIL";
export type ImportKind = "daily" | "invoices";

export interface AppStatus {
  databasePath: string;
}

export interface ImportOutcome {
  batchId: string;
  fileName: string;
  fileType: FileType;
  rowCount: number;
  /** Business day from the `d.m.yy` token in the file name (YYYY-MM-DD, UTC+7). */
  fileDate: string | null;
  /** First/last Vietnam-local business day found in the workbook. */
  periodFrom: string | null;
  periodTo: string | null;
  completedAt: string;
}

export type IssueSeverity = "ERROR" | "WARNING";

/** One located validation issue (DATA-010). `row` is the 1-based Excel row. */
export interface ValidationIssue {
  severity: IssueSeverity;
  code: string;
  sheet: string | null;
  row: number | null;
  /** Source header label, or Excel column letter when the export has none. */
  column: string | null;
  message: string;
}

/** Validation summary shown before an import is confirmed. */
export interface ValidationReport {
  fileName: string;
  sheet: string | null;
  dataRows: number;
  blankRows: number;
  fileDate: string | null;
  errorCount: number;
  warningCount: number;
  importable: boolean;
  issues: ValidationIssue[];
}


export type FindingSeverity = "ERROR" | "WARNING" | "INFO";

/** One audit finding (CR-001). Rows are 1-based Excel rows. Amounts in VND. */
export type ReviewStatus = "OPEN" | "REVIEWED" | "RESOLVED" | "IGNORED";

export interface Finding {
  id: string;
  status: ReviewStatus;
  ruleCode: string;
  severity: FindingSeverity;
  title: string;
  message: string;
  invoiceCode: string | null;
  dailyRows: number[];
  detailRows: number[];
  productName: string | null;
  /** End-of-day report value. */
  expected: number | null;
  /** Value from the invoice detail. */
  actual: number | null;
  difference: number | null;
  /** `USER_DEFINED` for a check the user made ("Quy tắc do bạn tạo", Q-4). */
  origin?: string | null;
  /** The record a user check flagged: its row, group or reconciliation key. */
  record?: string | null;
  /** The rows it blames, as the core words them: numbers, or "Tất cả". */
  rowsText?: string;
  /** The files and rows a user check's finding is about. */
  sources?: { fileName: string; sheet: string; rows: number[] }[];
  /** The step that made it; absent in runs of the old fixed rules. */
  nodeId?: string | null;
}

export interface AuditRun {
  id: string;
  businessDate: string;
  startedAt: string;
  policyVersion: string;
  /** Set when the run was just made through a workflow (WF-014). */
  workflowRunId?: string | null;
  workflowStatus?: "COMPLETED" | "PARTIAL" | "FAILED" | null;
  workflowVersion?: number | null;
  errorCount: number;
  infoCount: number;
  findings: Finding[];
}

/** One stored run of a business day (APP-014). */
export interface RunSummary {
  id: string;
  businessDate: string | null;
  startedAt: string;
  policyVersion: string | null;
  errorCount: number;
  infoCount: number;
  /** Errors and warnings still open. */
  openCount: number;
}

export interface ReviewEvent {
  fromStatus: ReviewStatus;
  toStatus: ReviewStatus;
  note: string | null;
  createdAt: string;
}

/** Everything shown when a finding is opened (APP-010). */
export interface FindingDetail {
  finding: Finding;
  evidence: Record<string, unknown>;
  run: RunSummary;
  events: ReviewEvent[];
}

export interface KeywordVersion {
  version: number;
  keywords: string[];
  note: string | null;
  createdAt: string;
}

export interface KeywordSet {
  active: KeywordVersion;
  /** Every version, newest first (includes the active one). */
  history: KeywordVersion[];
}

// ---------------------------------------------------------------------------
// Mapping (WF-003). Definitions keep the stored snake_case keys: the UI edits
// them and sends them back unchanged; the Rust core validates.
// ---------------------------------------------------------------------------

export type ProfileKind = "DAILY_SUMMARY" | "INVOICE_DETAIL" | "RECONCILE" | "RETURN_DETAIL" | "SOURCE_CODES";

export interface HeaderAnchor {
  label: string;
  column: string;
}

export interface DailyColumn {
  field: string;
  column: string;
  header?: HeaderAnchor | null;
}

export interface DailyProfile {
  header_label: string;
  code_column: string;
  columns: DailyColumn[];
}

export interface InvoiceProfile {
  /** Field key → header label in the file; blank = not read. */
  fields: Record<string, string>;
}

export interface ReportTerm {
  field: string;
  negate: boolean;
}

export interface ComparisonPair {
  code: string;
  label: string;
  enabled: boolean;
  report: ReportTerm[];
  detail: string;
}

/** RT01: the end-of-day report pairs each return with a sale. */
export interface ReturnPairing {
  enabled: boolean;
  match_customer: boolean;
  match_staff: boolean;
  /** Columns summed for the sale (positive). */
  sale: ReportTerm[];
  /** Columns summed for the return (negative). */
  return: ReportTerm[];
}

export interface ReconcileProfile {
  pairs: ComparisonPair[];
  return_pairing: ReturnPairing;
}

/** Returns export mapping: field key → header label in the file. */
export interface ReturnProfile {
  fields: Record<string, string>;
}

/** Short code of each kind of source file, e.g. INVOICE_DETAIL → HDCT. */
export interface SourceCodes {
  codes: Record<string, string>;
}

/** A kind of source file with its built-in short code. */
export interface SourceKind {
  kind: string;
  defaultCode: string;
  name: string;
}

/** The header row of a workbook: labels and column letters, never data. */
export interface WorkbookHeaders {
  fileName: string;
  sheet: string;
  /** 1-based. */
  headerRow: number;
  columns: { column: string; label: string }[];
}

/** The columns of a chosen workbook (WF-082). `examples` are display only. */
export interface WorkbookColumns {
  fileName: string;
  sheet: string;
  /** 1-based; `null` when the sheet has no usable header row. */
  headerRow: number | null;
  /** 1-based. */
  firstDataRow: number;
  columns: { letter: string; label: string | null; examples: string[]; suggestedType: ColumnType | null }[];
  truncated: boolean;
}

export interface ProfileVersion<T> {
  version: number;
  definition: T;
  note: string | null;
  createdAt: string;
}

export interface ProfileSet<T> {
  kind: ProfileKind;
  active: ProfileVersion<T>;
  /** Every version, newest first (includes the active one). */
  history: ProfileVersion<T>[];
}

export interface MappingField {
  key: string;
  label: string;
  /** Plain-language meaning shown under the field. */
  description: string;
  required: boolean;
  /** "invoice" / "line" for invoice-detail fields, otherwise "". */
  level: string;
}

export interface MappingCatalog {
  dailyFields: MappingField[];
  invoiceFields: MappingField[];
  returnFields: MappingField[];
  sourceKinds: SourceKind[];
  reportFields: MappingField[];
  detailFields: MappingField[];
  reservedCodes: string[];
  maxPairs: number;
}

export interface Mapping {
  daily: ProfileSet<DailyProfile>;
  invoice: ProfileSet<InvoiceProfile>;
  reconcile: ProfileSet<ReconcileProfile>;
  returns: ProfileSet<ReturnProfile>;
  sourceCodes: ProfileSet<SourceCodes>;
  catalog: MappingCatalog;
}

/** One version of a workflow (WF-020). */
export interface WorkflowVersion {
  version: number;
  status: "DRAFT" | "ACTIVE" | "RETIRED";
  origin: "BUILTIN" | "USER";
  sha256: string;
  note: string | null;
  createdAt: string;
}

/** A stored workflow (WF-030). */
export interface WorkflowSummary {
  key: string;
  name: string;
  activeVersion: number | null;
  /** "Lưu trữ" (WF-086): hidden unless "Hiện quy trình đã lưu trữ" is on. */
  archived: boolean;
  /** CR-042 §2: the signed-in account made it, so may change it. */
  owned: boolean;
}

/** One step of the diagram. */
export interface WorkflowNode {
  id: string;
  kind: string;
  label: string;
  description: string;
  isRule: boolean;
  params: Record<string, unknown>;
  /** Position from the definition; null when it has none. */
  x: number | null;
  y: number | null;
}

/** One connection of the diagram. */
export interface WorkflowEdge {
  fromNode: string;
  fromPort: string;
  toNode: string;
  toPort: string;
  /** What travels on it, e.g. "Chi tiết hóa đơn". */
  dataLabel: string;
  /** CR-044: the name of the output when the step has several alike ("Tất cả", a class). */
  branch?: string | null;
}

/** A workflow version drawn as a diagram, read only (WF-030). */
export interface WorkflowGraph {
  key: string;
  name: string;
  description: string | null;
  version: WorkflowVersion;
  nodes: WorkflowNode[];
  edges: WorkflowEdge[];
}

export type WorkflowRunStatus = "COMPLETED" | "PARTIAL" | "FAILED";

/** How a workflow has been used (WF-160): counts from the core, shown as is. */
export interface WorkflowStats {
  total: number;
  completed: number;
  partial: number;
  failed: number;
  /** `null` = no run with readable times; never 0 for unknown. */
  averageDurationMs: number | null;
  lastRun: WorkflowRun | null;
  /** LIC-023: account id that created or cloned it; `LOCAL_USER` before sign-in existed; `null` if not logged. */
  createdBy: string | null;
}
export type NodeRunStatus = "SUCCEEDED" | "FAILED" | "SKIPPED" | "INSUFFICIENT_DATA";
export type SkipKind = "UPSTREAM_FAILED" | "BLOCKED" | "BRANCH_NOT_TAKEN";

/** One logged workflow run (WF-031). */
export interface WorkflowRun {
  id: string;
  key: string;
  version: number;
  businessDate: string;
  trigger: "manual" | "rerun" | string;
  status: WorkflowRunStatus;
  startedAt: string;
  completedAt: string;
  auditRunId: string | null;
  rerunOf: string | null;
  /** Inputs were recorded, so it can be run again (WF-021). */
  rerunnable: boolean;
}

/** CR-044 §5: how many rows one output of a "Phân loại" step got; `label` as it was when it ran. */
export interface RunBranch {
  port: string;
  label: string;
  records: number;
}

/** One step of a logged run: codes and counts only. */
export interface WorkflowNodeRun {
  seq: number;
  nodeId: string;
  nodeKind: string;
  status: NodeRunStatus;
  skipKind: SkipKind | null;
  skipNode: string | null;
  errorCode: string | null;
  /** CR-044: the file that stopped the step. */
  errorFile?: string | null;
  recordsIn: number;
  recordsOut: number;
  durationMs: number;
  /** CR-044 §5: rows of each output of a "Phân loại" step; empty for other steps. */
  branches?: RunBranch[];
  missingInputs: string[];
  /** Finding codes this step produces (rule steps only). */
  ruleCodes: string[];
}

export interface WorkflowSource {
  fileType: string;
  fileName: string;
  sha256: string;
  profileVersion: number | null;
}

/** What a run was pinned to (WF-021). */
export interface WorkflowInputs {
  keywordVersion: number | null;
  reconcileProfileVersion: number | null;
  sources: WorkflowSource[];
  /** CR-046 §3.1: the files of the folders the run did not read. */
  skipped?: SkippedFile[];
  /** CMB-003: "Gộp các tệp" step → what it did. */
  combined?: Record<string, CombineSummary>;
  /** CR-046 §3.3: "Lọc dòng" step → what its range of days left out. */
  ranged?: Record<string, RangedDays>;
}

/** A run with each step and the version it ran (WF-031). */
export interface WorkflowRunDetail {
  run: WorkflowRun;
  inputs: WorkflowInputs | null;
  nodes: WorkflowNodeRun[];
  graph: WorkflowGraph;
  /** CR-041: the configurations the run read, as they were. */
  definitions: StepDefinitions;
  /** False for a run older than CR-041: its diagram was copied at the upgrade. */
  snapshotExact: boolean;
}

/** The configurations workflow steps read, by kind. */
export interface StepDefinitions {
  schemas: DefinitionVersion<SourceSchemaDefinition>[];
  sets: DefinitionVersion<ReconcileSetDefinition>[];
  criteria: DefinitionVersion<CriteriaSetDefinition>[];
  classifications: DefinitionVersion<ClassificationDefinition>[];
}

// --- Workflow editing (WF-040, WF-041) ------------------------------------

export type WorkflowDataType =
  | "SOURCE_FILE"
  | "VALIDATION_REPORT"
  | "DAILY_REPORT"
  | "INVOICE_DETAIL"
  | "RETURN_DETAIL"
  | "SOURCE_TABLE"
  | "SOURCE_FILES"
  | "RECONCILE_TABLE"
  | "FINDINGS"
  | "SIGNAL";

export interface CatalogPort {
  name: string;
  /** Set when the data type does not tell the outputs of a step apart; the user's name for a class. */
  label?: string | null;
  /** Fixed type, or chosen by the step's `file` parameter. */
  data: { kind: "fixed"; type: WorkflowDataType } | { kind: "by_file" };
  required: boolean;
  /** Accepts several connections (collecting findings). */
  many: boolean;
}

export interface CatalogParam {
  name: string;
  label: string;
  kind:
    | { kind: "choice"; options: string[] }
    | { kind: "version" }
    | { kind: "text"; max: number }
    /** CR-042: `#RRGGBB`; absent = `default`. */
    | { kind: "color"; default: string }
    /** CR-023: 1..max_items texts of at most max_chars each. */
    | { kind: "list"; max_items: number; max_chars: number }
    /** CR-034: the totals of a "Tính tổng" step (set in its dialog). */
    | { kind: "totals"; max_items: number; max_columns: number; max_chars: number }
    /** CR-044 §5.1: the classes of a "Phân loại" step, each an output (`outputsOf`). */
    | { kind: "classes"; max_items: number; max_chars: number }
    /** CR-046 §3.5: the values a "Gom dòng" step makes columns of (set in its dialog). */
    | { kind: "split"; max_items: number; max_chars: number }
    /** CR-044 §4: how a "Ghép bảng" step joins (set in its dialog). */
    | {
        kind: "link";
        max_keys: number;
        max_conditions: number;
        max_columns: number;
        max_minutes: number;
        max_chars: number;
      };
  required: boolean;
}

export interface CatalogNode {
  kind: string;
  label: string;
  description: string;
  /** CR-046 §6: what an Excel user knows the step as. */
  excel: string | null;
  /** CR-046 §7: the step's section on the guide page; opened by the Rust core. */
  guide: string;
  /** CR-023: LEGACY steps still open and run in old versions; they are not offered for new steps. */
  status: "AVAILABLE" | "RESERVED" | "LEGACY";
  inputs: CatalogPort[];
  outputs: CatalogPort[];
  params: CatalogParam[];
}

/** The closed node catalog (ADR-011). */
export interface WorkflowCatalog {
  schemaVersion: number;
  nodes: CatalogNode[];
  dataTypes: { type: WorkflowDataType; label: string }[];
  /** Short code of each kind of source file; fills {BC}, {HDCT}, {HDTH}. */
  sourceCodes: Record<string, string>;
}

/** A workflow definition as stored (docs/workflow/workflow.schema.json). */
export interface WorkflowDefinition {
  schema_version: number;
  name: string;
  description?: string;
  nodes: {
    id: string;
    type: string;
    params: Record<string, unknown>;
    position?: { x: number; y: number };
  }[];
  edges: { from: { node: string; port: string }; to: { node: string; port: string } }[];
}

/** One problem found by the Rust validator, at a step or a connection. */
export interface WorkflowProblem {
  code: string;
  message: string;
  node: string | null;
  /** Index in `edges`. */
  edge: number | null;
}

// --- User-defined Excel files (CR-002, ADR-012 §1, WF-073) -----------------

export type ColumnType = "TEXT" | "CODE" | "MONEY" | "QUANTITY" | "PERCENT" | "DATE_TIME";

/** One declared column, in the stored (snake_case) format. */
export interface SchemaColumn {
  key: string;
  label?: string;
  letter?: string;
  type: ColumnType;
  required: boolean;
}

/** CR-027: the parameters of a "Gom nhóm" step (`user_steps::TableGroup`). */
export interface TableGroupParams {
  group_by: string[];
  /** Taken once per group: lines that disagree make the value invalid. */
  once?: string[];
  /** Money / quantity added up over the lines of the group. */
  sum?: string[];
  /** Distinct texts of the group, joined with ", ". */
  join?: string[];
  /** CR-046 §3.5: smallest / largest value of the lines, each a column of its own. */
  min?: string[];
  max?: string[];
  /** Adds the number of lines of the group. */
  count?: "lines";
  /** Columns of `group_by` grouped by calendar day or month. */
  by_day?: string[];
  by_month?: string[];
  split?: TableSplitParam;
}

/** CR-046 §3.5 "Tách thành cột" (`user_steps::Split`): one column per listed value, one for the rest. */
export interface TableSplitParam {
  column: string;
  values: { id: string; value: string }[];
  how: "sum" | "count";
  /** The column summed; absent for a count. */
  measure?: string;
}

/** A source schema as stored in the definition store. */
export interface SourceSchemaDefinition {
  name: string;
  code: string;
  sheet: { kind: "FIRST" } | { kind: "NAMED"; name: string };
  layout:
    | { kind: "HEADER"; header_row: number | null }
    | { kind: "POSITION"; first_data_row: number }
    | { kind: "KIOTVIET_DAILY_REPORT" };
  row_filter?: { kind: "PREFIX_IN"; column: string; prefixes: string[] } | { kind: "HAS_VALUE"; column: string };
  columns: SchemaColumn[];
  /** CR-038: the end-of-day preset's tables; absent = the four default ones. */
  tables?: ReportTableSpec[];
  /** CR-038: payment-method labels the report prints in its code column; absent = TM, CK, Ví, Thẻ, Khác. */
  payment_methods?: string[];
}

/** CR-038: kinds and parts of the end-of-day report's total rows. */
export type TotalRowKind = "SECTION_TOTAL" | "PAYMENT_METHOD" | "PAYMENT_ACCOUNT";
export type ReportSection = "INVOICE" | "RETURN";
export interface RowGroup {
  kind: TotalRowKind;
  section: ReportSection;
}

/** CR-038: one table of the end-of-day preset, as stored. */
export interface ReportTableSpec {
  key: string;
  name: string;
  enabled: boolean;
  /** Row groups of a total table; empty for `documents`. */
  rows?: RowGroup[];
  /** Column keys turned off. */
  off?: string[];
}

/** CR-038: what the schema dialog shows for the preset's tables. */
export interface ReportTableCatalog {
  documents: SchemaColumn[];
  totals: SchemaColumn[];
  defaults: ReportTableSpec[];
  /** Payment-method labels read when a schema lists none. */
  payment_methods: string[];
}

/** CR-038: one table a schema reads, with its columns. */
export interface SchemaTable {
  key: string;
  name: string;
  columns: SchemaColumn[];
}

export type DefinitionStatus =
  | "DRAFT"
  | "VALIDATED"
  | "APPROVED"
  | "ACTIVE"
  | "DEPRECATED"
  | "ARCHIVED"
  | "REJECTED";

/** One stored version of a user definition. */
export interface DefinitionVersion<T> {
  key: string;
  version: number;
  status: DefinitionStatus;
  definition: T;
  sha256: string;
  changeReason: string | null;
  createdAt: string;
  /** Excel file schemas only: every column the file gives (preset columns included). */
  columns?: SchemaColumn[];
  /** CR-038: Excel file schemas only: the tables the file gives, in order. */
  tables?: SchemaTable[];
}

// --- Reconcile sets (WF-077), stored snake_case format ----------------------

export type Aggregation = "NONE" | "SUM_BY_KEY";

/** `+column` or `−column`. */
export interface ReconcileTerm {
  column: string;
  negate: boolean;
}

export interface ReconcileKeyPair {
  left: string;
  right: string;
  trim: boolean;
  ignore_case: boolean;
}

export interface ReconcileComparison {
  id: string;
  left: ReconcileTerm[];
  right: ReconcileTerm[];
  /** What a blank counts as; default unknown. */
  blank_as: "UNKNOWN" | "ZERO";
  /** WF-092: present = text comparison, one text / code column per side; absent = sum comparison. */
  text?: { trim: boolean; ignore_case: boolean };
  /** CR-022 §3.4: report a key on both sides whose comparison fails or lacks data; absent = off. */
  report?: FindingSeverity;
  /** CR-029: the name shown in column labels; absent = the id. */
  label?: string;
}

/** CR-029: comparisons judged together; one result per key. */
export interface ReconcileGroup {
  id: string;
  name: string;
  comparisons: string[];
  report?: FindingSeverity;
}

export interface ReconcileSetDefinition {
  name: string;
  keys: ReconcileKeyPair[];
  left_aggregation: Aggregation;
  right_aggregation: Aggregation;
  comparisons: ReconcileComparison[];
  /** WF-104: report keys found on one side only, with the severity chosen; absent = off. */
  missing?: { left_only?: FindingSeverity; right_only?: FindingSeverity };
  /** CR-029: groups of comparisons; absent = none. */
  groups?: ReconcileGroup[];
}

/** A typed cell as the Rust engine reports it; money is whole VND. */
export type CellValue =
  | { kind: "MISSING" }
  | { kind: "TEXT"; value: string }
  | { kind: "MONEY"; value: number }
  | { kind: "DECIMAL"; value: string }
  | { kind: "DATE_TIME"; value: string }
  | { kind: "INVALID"; value: string };

export type Truth = "TRUE" | "FALSE" | "UNKNOWN";
export type MatchOutcome = "FULL_MATCH" | "PARTIAL_MATCH" | "NO_MATCH" | "INSUFFICIENT_DATA";

export interface ReconcileRow {
  key: string[];
  presence: "BOTH" | "LEFT_ONLY" | "RIGHT_ONLY";
  left_rows: SourceRow[];
  right_rows: SourceRow[];
  left_duplicate: boolean;
  right_duplicate: boolean;
  comparisons: {
    id: string;
    left: CellValue;
    right: CellValue;
    difference: CellValue | null;
    truth: Truth;
  }[];
  outcome: MatchOutcome;
  /** CR-046 §3.1: on one side only, but files of the other side were not read. */
  other_side_unread?: boolean;
  /** CR-029: each group's result; absent when the set has no group. */
  groups?: { id: string; outcome: MatchOutcome }[];
}

export interface ReconcileTableData {
  rows: ReconcileRow[];
  keyless_left: number[];
  keyless_right: number[];
  /** CR-029: the set's groups, in order; absent for a set without groups. */
  groups?: ReconcileGroup[];
  /** CR-029: comparison id → the name the user gave; absent when none. */
  labels?: Record<string, string>;
}

/** An Excel row: its number, or `[file, row]` in any file but the first of a table read from several. */
export type SourceRow = number | [number, number];

/** A problem found while reading a file through its schema; no cell values. */
export interface TableIssue {
  code: string;
  blocking: boolean;
  column: string | null;
  rows: SourceRow[];
  message: string;
  /** Values named to the user, e.g. those outside a "Tách thành cột" list. */
  values?: string[];
}

export interface ReconcilePreviewSide {
  fileName: string;
  sheet: string;
  records: number;
  issues: TableIssue[];
  /** CR-038: every table of the file with its row count. */
  tables?: { key: string; name: string; records: number }[];
}

/** A reconciliation table built from two sample files, not stored. */
export interface ReconcilePreview {
  left: ReconcilePreviewSide;
  right: ReconcilePreviewSide;
  /** `null` when a file has a blocking issue. */
  table: ReconcileTableData | null;
}

// --- Criteria sets (WF-075), stored snake_case format -----------------------

export type CriteriaTest =
  | { op: "CONTAINS_KEYWORD"; keywords: string[] }
  | { op: "EQUALS"; value: string }
  | { op: "IN_LIST"; values: string[] }
  | { op: "HAS_VALUE" }
  | { op: "IS_EMPTY" }
  | { op: "GT"; value: string }
  | { op: "LT"; value: string }
  | { op: "BETWEEN"; min: string; max: string }
  | { op: "PREFIX_IN"; prefixes: string[] }
  /** WF-109 (CR-010 §5.1): trimmed, case-insensitive unless `case_sensitive`. */
  | { op: TextMatchOp; values: string[]; case_sensitive?: boolean }
  /** WF-114 (CR-010 §6.1): `left` absent = the criterion's column. */
  | { op: "COMPARE"; cmp: CompareOp; left?: Operand; right: Operand; high?: Operand };

export type TextMatchOp = "TEXT_EQ" | "TEXT_NE" | "STARTS_WITH" | "ENDS_WITH" | "CONTAINS" | "NOT_CONTAINS" | "MATCHES";
export type CompareOp = "EQ" | "NE" | "GT" | "GTE" | "LT" | "LTE" | "BETWEEN" | "SAME_DAY" | "OTHER_DAY";
export type ArithOp = "ADD" | "SUB" | "MUL" | "DIV" | "ABS";
/** WF-114 (CR-010 §6.2.1): division rounding, chosen by the user. */
export type Rounding = { mode: "NONE" } | { mode: "DOWN" | "UP"; scale: number };
/** One side of a comparison: a column, a constant or an arithmetic step. */
export type Operand =
  | { column: string }
  | { const: string }
  | { op: ArithOp; left: Operand; right?: Operand; rounding?: Rounding };

/** WF-110 (CR-010 §4.1): a condition column of a decision table. */
export interface TableColumn {
  id: string;
  /** Empty when `expr` is set. */
  column: string;
  expr?: Operand;
  /** Absent = the test's default (CR-010 §5.3). */
  on_missing?: OnMissing | null;
}

/** WF-110: one row of a decision table; the lowest priority is looked at first. */
export interface TableRow {
  id: string;
  priority: number;
  name: string;
  key: CriteriaTest;
  /** Test per condition column id; a column left out is not checked. */
  cells: Record<string, CriteriaTest>;
  message: string;
  severity: Severity;
}

export type CriteriaOp = CriteriaTest["op"];
export type OnMissing = "UNKNOWN" | "FALSE" | "TRUE";
export type Severity = "ERROR" | "WARNING" | "INFO";

export interface CriterionDefinition {
  id: string;
  /** Empty when the comparison has its own left side. */
  column: string;
  test: CriteriaTest;
  on_missing: OnMissing;
  /** WF-124 (CR-014): the name shown; required in a CONDITIONAL set. */
  label?: string;
  /** WF-124: the heading it is listed under (display only). */
  section?: string;
  /** CR-033: key of the library criterion this is a copy of. */
  lib?: string;
}

/** CR-033 (Q-33.2): a criteria set copying a library criterion, and the workflows reading it. */
export interface CriterionUse {
  /** CR-044 §5: a "Phân loại" step's conditions count too, when a workflow reads them. */
  kind: "CRITERIA_SET" | "CLASSIFICATION";
  set_key: string;
  set_name: string;
  workflows: { key: string; name: string; versions: number[] }[];
}

/** CR-033: what saving a library criterion did to the sets that copy it. */
export interface LibrarySave {
  saved: DefinitionVersion<CriterionDefinition>;
  updated: string[];
  refused: string[];
}

/** WF-124 (CR-014 §3.3): what a rule asks of a next criterion. */
export type ConditionalAction = "REQUIRE" | "FORBID" | "OPTIONAL";

export interface ConditionalCondition {
  criterion: string;
  /** false: the condition is that the criterion does not hold. */
  holds: boolean;
  /** CR-030: joined to the previous condition by HOẶC; VÀ binds first. */
  or?: boolean;
}

export interface ConditionalTarget {
  criterion: string;
  action: ConditionalAction;
  /** Unused for OPTIONAL. */
  message?: string;
  /** The "Ngược lại" text; needed when the rule has `otherwise`. */
  otherwise_message?: string;
}

/** WF-124: one "Nếu – thì" rule; empty `when` = "Luôn luôn". */
export interface ConditionalRule {
  id: string;
  name: string;
  enabled?: boolean;
  when: ConditionalCondition[];
  then: ConditionalTarget[];
  /** CR-024: "Ngược lại thì", checked when "Nếu" does not hold. */
  else?: ConditionalTarget[];
  /** CR-014 "Ngược lại" (same criteria, opposite action); older sets only. */
  otherwise?: boolean;
  severity: Severity;
  /** CR-033: rules of the set checked only when "Nếu" holds / does not hold. */
  then_rules?: string[];
  else_rules?: string[];
}

export type CriteriaExpr =
  | { op: "CRITERION"; id: string }
  | { op: "AND"; items: CriteriaExpr[] }
  | { op: "OR"; items: CriteriaExpr[] }
  | { op: "NOT"; item: CriteriaExpr };

/** WF-091: one rule of a multi-rule set; the record fails it when `expr` is true. */
export interface CriteriaRule {
  id: string;
  name: string;
  expr: CriteriaExpr;
  message: string;
  severity: Severity;
}

/** WF-105: a record whose staff value starts with `prefix` needs `non_zero` ≠ 0 and `zero` = 0. */
export interface PrefixRow {
  prefix: string;
  non_zero: string;
  zero: string;
  severity: Severity;
}

export interface CriteriaSetDefinition {
  name: string;
  criteria: CriterionDefinition[];
  combination:
    | { kind: "EXPRESSION"; expr: CriteriaExpr }
    | { kind: "CLASSIFY" }
    /** WF-091: fails when at least one rule is true; `severity` then has no FULL_MATCH. */
    | { kind: "RULES"; rules: CriteriaRule[] }
    /** WF-105: staff-code prefixes; `criteria` is empty, `severity` has INSUFFICIENT_DATA only. */
    | { kind: "PREFIX_TABLE"; staff_column: string; rows: PrefixRow[]; unmatched: { report: boolean; severity: Severity } }
    /** WF-110: key column, condition columns, rows by priority; `criteria` is empty. */
    | {
        kind: "DECISION_TABLE";
        key_column: string;
        columns: TableColumn[];
        rows: TableRow[];
        unmatched: { report: boolean; severity: Severity };
      }
    /** WF-124 (CR-014): "Nếu – thì" rules; `severity` has no FULL_MATCH. */
    | { kind: "CONDITIONAL"; rules: ConditionalRule[] };
  /** An outcome left out makes no finding; there is no default. */
  severity: Partial<Record<MatchOutcome, Severity>>;
  message: string;
}

/** CR-044 §5: the conditions of a "Phân loại" step; the classes' names are in the step. */
export interface ClassificationDefinition {
  /** The result column's name. */
  name: string;
  criteria: CriterionDefinition[];
  /** In the order they are tried; a row is of the first one that holds. */
  classes: { id: string; when: ConditionalCondition[] }[];
}

/** One sample file split by a classification, not stored; `counts` is `null` when the file has a blocking issue. */
export interface ClassificationPreview {
  side: ReconcilePreviewSide;
  /** `classes` in the order of the classification. */
  counts: { classes: number[]; unclassified: number; insufficient: number } | null;
}

/** One side of a preview: a sample file and the schema to read it with. */
export interface PreviewSource {
  path: string;
  schema: SourceSchemaDefinition;
  /** CR-027: the "Gom nhóm" step between the file and the step previewed. */
  group?: TableGroupParams;
  /** CR-038: which table of the file; absent = its first. */
  table?: string;
}

/** What a check reads in a preview. */
export type CheckInput =
  | { kind: "FILE"; source: PreviewSource }
  | {
      kind: "RECONCILE";
      left: PreviewSource;
      right: PreviewSource;
      set: ReconcileSetDefinition;
    };

export interface CheckRow {
  label: string;
  rows: number[];
  group: string[] | null;
  /** `[criterion id, truth]` in definition order. */
  criteria: [string, Truth][];
  /** WF-091: `[rule id, truth]` of a multi-rule set; absent otherwise. */
  rules?: [string, Truth][];
  outcome: MatchOutcome;
  severity: Severity | null;
  /** WF-093: file, sheet and source rows of the record on each file read. */
  sources?: { fileName: string; sheet: string; rows: number[] }[];
  /** WF-110: name of the decision-table row the record was taken by. */
  applied?: string;
}

/** A check run on sample files, not stored. */
export interface CheckPreview {
  sides: ReconcilePreviewSide[];
  /** `null` when a file has a blocking issue. */
  results: CheckRow[] | null;
  /** WF-105: the rules a prefix table compiles into (names and messages of the `results` rule ids). */
  rules?: CriteriaRule[];
  /** WF-110: decision-table rows that are never used (saving is still allowed). */
  warnings?: string[];
}

/** One step of a run started from the editor (WF-078): codes and counts only. */
export interface EditorRunNode {
  nodeId: string;
  nodeKind: string;
  status: "SUCCEEDED" | "FAILED" | "SKIPPED" | "INSUFFICIENT_DATA";
  errorCode: string | null;
  /** CR-044: the file that stopped the step. */
  errorFile?: string | null;
  recordsIn: number;
  recordsOut: number;
  /** CR-044 §5: rows of each output of a "Phân loại" step. */
  branches?: RunBranch[];
  /** CR-022: the finding codes this step produces. */
  ruleCodes: string[];
}

export interface EditorRunFinding {
  ruleCode: string;
  severity: FindingSeverity;
  title: string;
  message: string;
  origin: string | null;
  record: string | null;
  /** The rows it blames, as the core words them: numbers, or "Tất cả". */
  rowsText?: string;
  /** The step that made it. */
  nodeId?: string | null;
  sources: { fileName: string; sheet: string; rows: number[] }[];
}

/** The records of a run that no finding is about (`passed.rs`). */
export interface RunRecords {
  /** Every step that judged them passed them. */
  passed: ListedRecords;
  /** Not enough data, or a difference the set does not ask to report. */
  undecided: ListedRecords;
}

export interface ListedRecords {
  total: number;
  /** The first ones; `total` counts them all. */
  records: { label: string; rows?: string; steps: string[]; sources: { file_name: string; rows: number[] }[] }[];
}

/** CR-042 §4: a workbook in a picked folder and the day its name gives (`null`: none, or two). */
export interface ScannedFile {
  path: string;
  name: string;
  date: string | null;
  /** First and last day the name gives; `null` when it is not clear. */
  days: [string, string] | null;
}

/** A run started from the editor: a trial (nothing stored) or a real run. */
export interface EditorRun {
  trial: boolean;
  trialReasons: string[];
  status: "COMPLETED" | "PARTIAL" | "FAILED";
  nodes: EditorRunNode[];
  workflowRunId: string | null;
  auditRunId: string | null;
  findings: EditorRunFinding[];
  /** The records that passed every step, and those not decided. */
  records?: RunRecords;
  /** CR-022: each "Đối soát" step's table and the checks by record, as a stored run shows them. */
  reconciles: RunReconcile[];
  checks: RunCheck[];
  /** CR-023: what each "Lọc bảng" step kept (first 500 lines); absent before CR-023. */
  filters?: FilterTable[];
  /** CR-042: full paths of the workbooks "Xuất Excel" steps wrote. */
  exported?: string[];
  /** Each "Kiểm tra" step: the lines it read and every record's result. */
  checkTables?: CheckTable[];
  /** CR-023: what "Lưu lần đối soát" sends back; `null` for a draft run. */
  inputs?: unknown;
  /** CR-046 §3.1: the files of the folders this run did not read. */
  skipped?: SkippedFile[];
  /** CMB-003: "Gộp các tệp" step → what it did. */
  combined?: Record<string, CombineSummary>;
  /** CR-046 §3.3: "Lọc dòng" step → what its range of days left out. */
  ranged?: Record<string, RangedDays>;
  /** CMB-003: when not empty nothing ran: the user picks a file for each. */
  conflicts?: Record<string, CombineConflict[]>;
}

/** CMB-003: an order, or the totals of an end-of-day report, found in several files. */
export type CombineSubject = "ORDER" | "REPORT";

/** The file picked for one of them, by its SHA-256. */
export interface CombineChoice {
  subject: CombineSubject;
  key: string[];
  sha256: string;
}

export interface CombineConflict {
  subject: CombineSubject;
  key: string[];
  /** The day of its first line. */
  day: string | null;
  /** Empty when only the code is told (after the first 50). */
  columns: { label: string; differs: boolean }[];
  files: { fileName: string; sha256: string; total: number; rows: { row: number; same: boolean; cells: (string | null)[] }[] }[];
}

/** What a "Gộp các tệp" step did, kept with the run. */
/** The days picked for a step in one run, both ends in them. */
export interface RunDays {
  from: string;
  to: string;
}

/** What a range of days left out; `first`, `last`: the days the table has. */
export interface RangedDays extends RunDays {
  kept: number;
  outside: number;
  undated: number;
  first: string | null;
  last: string | null;
}

export interface CombineSummary {
  files: number;
  /** Files of the folder not read. */
  left_out: number;
  identical: number;
  chosen: { subject: CombineSubject; key: string[]; file_name: string }[];
  keyless: number;
  undated: number;
  extra: { label: string; files: string[] }[];
}

/** CMB-002: a file of a picked folder as read before the run; days come from its lines, never its name. */
export interface FileSummary {
  fileName: string;
  firstDay: string | null;
  lastDay: string | null;
  rows: number;
  /** Lines that do not say their day. */
  undated: number;
  /** Why the file cannot be used. */
  errorCode: string | null;
}

/** Why a run left a file out (CR-046 §3.1). */
export type SkipReason = "UNTICKED" | "OTHER_PICKED" | "NAME_FILTER" | "NO_DAY_IN_NAME" | "OTHER_DAY" | "IDENTICAL" | "BROKEN";

/** The files of one step's folder a run over `from`–`to` leaves out. */
export interface LeftOutFiles {
  from: string;
  to: string;
  files: { path: string; reason: SkipReason }[];
}

/** A file a run did not read; `days` is `null` when not known. */
export interface SkippedFile {
  fileName: string;
  reason: SkipReason;
  days: string[] | null;
  /** The run lacks data because of it. */
  affects: boolean;
}

// --- Definition approval (WF-079) -------------------------------------------

export type DefinitionKind = "SOURCE_SCHEMA" | "RECONCILE_SET" | "CRITERIA_SET" | "CLASSIFICATION";

/** One cell of a file read through a schema (WF-097). */
export interface SourceCell {
  raw: string | null;
  value: CellValue;
  column: string;
  row?: SourceRow;
}

/** One kept row of the file, by column key. */
export interface SourceRecord {
  row: SourceRow;
  cells: Record<string, SourceCell>;
  /** CR-027: every source row of a record a "Gom nhóm" step made; absent for a sheet row. */
  group_rows?: SourceRow[];
  /** CR-044 §4: how many of `group_rows` come from each joined table, in order. */
  parts?: number[];
}

/** CR-044 §6: what a "Ghép bảng" step does with sample files. */
export interface LinkPreview {
  left_columns: SchemaColumn[];
  right_columns: SchemaColumn[];
  /** Left rows the search finds; `lines` holds the first ones. */
  total: number;
  lines: {
    record: SourceRecord;
    result: string;
    matches: number;
    candidates: { record: SourceRecord; matched: boolean; reasons: string[] }[];
    candidate_total: number;
  }[];
}

/** CR-044 §6: the source lines of an order on a card. */
export interface CardLines {
  columns: SchemaColumn[];
  rows: SourceRecord[];
}

/** A file the rows of a joined table come from. */
export interface TableFile {
  path: string;
  sha256: string;
  schema: string;
  schema_version: number;
}

/** One page of a file read through a step's schema (WF-097). */
export interface SourceRows {
  fileName: string;
  sheet: string;
  schemaName: string;
  schemaVersion: number;
  columns: SchemaColumn[];
  total: number;
  offset: number;
  rows: SourceRecord[];
  filteredRows: number;
  blankRows: number;
  issues: TableIssue[];
  /** CR-038: every table of the file with its row count. */
  tables?: { key: string; name: string; records: number }[];
}

/** The working draft of one workflow version (CR-007, WF-101); never run. */
export interface VersionDraft {
  baseVersion: number;
  definition: WorkflowDefinition;
  updatedAt: string;
}

// --- Result tables of a stored run (WF-093) --------------------------------

/** A "Đối soát" step's table as stored with its run. */
export interface RunReconcile {
  nodeId: string;
  setKey: string;
  setVersion: number;
  left: { fileName: string; files?: string[]; sheet: string; name: string };
  right: { fileName: string; files?: string[]; sheet: string; name: string };
  table: ReconcileTableData;
}

/** A user check's finding on one record, with its failing rules. */
export interface RunCheck {
  findingId: string;
  ruleCode: string;
  title: string;
  message: string;
  severity: Severity;
  outcome: MatchOutcome | null;
  record: string | null;
  rowsText?: string;
  failedRules: { id: string; name: string; message: string; severity: string }[];
  sources: { fileName: string; sheet: string; rows: number[] }[];
}

/** What a stored run shows in its result tables; empty lists for an older run. */
export interface RunResults {
  reconciles: RunReconcile[];
  checks: RunCheck[];
}

/** WF-113 (CR-010 §6.4): one operator of the catalog (`list_operators`). */
export interface OperatorInfo {
  code: string;
  family: "COMPARISON" | "ARITHMETIC" | "TEXT_MATCH" | "PRESENCE";
  symbol: string;
  name: string;
  /** Operands besides the column (BETWEEN: 2; ABS and presence: 0). */
  operands: number;
  types: ColumnType[];
  /** What a blank cell gives when the author chose nothing. */
  blank: "UNKNOWN" | "FALSE" | "TRUE";
}

/** A "Kiểm tra" step after a run; `input` is null when it read a reconciliation table. */
export interface CheckTable {
  nodeId: string;
  input: FilterTable | null;
  total: number;
  /** One per record, in the order of the input lines (first 500). */
  results: CheckRecordResult[];
}

export interface CheckRecordResult {
  /** File rows and group, or `{ keys }` for a reconciliation key. */
  record: { rows?: number[]; group?: string[] | null; keys?: string[] };
  outcome: MatchOutcome;
  severity: Severity | null;
  hasFinding: boolean;
  /** CR-044 §5.2: the lines of a group, by their place in `input.rows`. */
  lines?: { index: number; outcome: MatchOutcome; severity: Severity | null }[];
}

/** CR-023: a "Lọc bảng" step's kept columns and first lines after a run. */
export interface FilterTable {
  nodeId: string;
  /** CMB-003: "table", or another list of "Gộp các tệp": "duplicates", "keyless", "undated". */
  port?: string;
  fileName: string;
  /** Every file by its number in the rows; absent in runs saved before CR-044. */
  files?: string[];
  /** CR-044 §4: the joined tables, by a row's `parts`, and their files; empty for other tables. */
  parts?: string[];
  sources?: TableFile[];
  sheet: string;
  columns: SchemaColumn[];
  total: number;
  filteredRows: number;
  rows: SourceRecord[];
  /** CR-027: lines the step could not place; absent in runs saved before it. */
  issues?: TableIssue[];
}

/** Signed-in state from the licensing commands (CR-020, LIC-006). */
export interface LicenseView {
  signedIn: boolean;
  accountId: string | null;
  displayName: string | null;
  /** Short permission codes, e.g. `workflow.view`. */
  perms: string[];
  expiresAt: string | null;
  /** `null` while signed out. */
  mode: "FULL" | "READ_ONLY" | null;
  reason: "EXPIRED" | "BLOCKED" | "CLOCK_ROLLBACK" | null;
}

/** CR-040: the account's switch "Cho phép chia sẻ quy trình"; `code` is `null` while off. */
export interface Sharing {
  enabled: boolean;
  code: string | null;
}

/** Who a receive code belongs to. */
export interface Recipient {
  displayName: string;
  code: string;
}

/** Every text a copy would carry, by the part it is in. */
export interface CopyPreview {
  sha256: string;
  groups: { part: string; texts: string[] }[];
}

/** One workflow waiting in the inbox. */
/** CR-045: what "Nhận" does when a workflow already has that name. */
export type SameNameChoice = "ask" | "new" | "replace";

export interface ReceivedWorkflow {
  id: string;
  name: string;
  senderName: string;
  createdAt: string;
}
