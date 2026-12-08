// UI contract v0.5.0 — mirrors `src-tauri/src/views.rs`.
// Update both sides together; never let the shapes drift silently.

export type FileType = "DAILY_SUMMARY" | "INVOICE_DETAIL";
export type ImportKind = "daily" | "invoices";

export interface AppStatus {
  databasePath: string;
  dailySummaryRows: number;
  invoices: number;
  importBatches: number;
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

export interface DailySummaryRow {
  id: string;
  documentCode: string | null;
  recordType: string;
  paymentMethod: string;
  reportDate: string;
  quantity: string | null;
  grossAmount: number | null;
  paidAmount: number | null;
  debtAmount: number | null;
  sourceRow: number | null;
}

export interface InvoiceRow {
  id: string;
  invoiceCode: string;
  invoiceDate: string;
  customerName: string | null;
  status: string | null;
  payableAmount: number | null;
  paidAmount: number | null;
  debtAmount: number | null;
  lineCount: number;
}

export interface ImportBatch {
  id: string;
  fileName: string;
  fileType: FileType;
  status: string;
  importedAt: string;
  periodFrom: string | null;
  periodTo: string | null;
  recordCount: number;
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

/** One business day and the files imported for it (YYYY-MM-DD, UTC+7). */
export interface BusinessDay {
  date: string;
  invoiceFile: string | null;
  dailyFile: string | null;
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
}

export interface AuditRun {
  id: string;
  businessDate: string;
  /** `null` for a run of "Tệp Excel" steps only (WF-078). */
  invoiceFile: string | null;
  dailyFile: string | null;
  startedAt: string;
  policyVersion: string;
  /** `null` when no built-in rule ran. */
  keywordSetVersion: number | null;
  /** Version of the comparison pairs the run used (WF-003); `null` when no built-in rule ran. */
  reconcileProfileVersion: number | null;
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
  invoiceFile: string | null;
  dailyFile: string | null;
  policyVersion: string | null;
  keywordSetVersion: number | null;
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

export interface BillLine {
  sourceRow: number;
  productCode: string | null;
  productName: string;
  quantity: string;
  unitPrice: number | null;
  discountPercent: string | null;
  unitDiscount: number | null;
  netUnitPrice: number | null;
  lineTotal: number | null;
}

export interface Bill {
  code: string;
  sourceRow: number;
  status: string | null;
  gross: number | null;
  discount: number | null;
  otherIncome: number | null;
  payable: number | null;
  paid: number | null;
  lines: BillLine[];
}

export interface ReportRow {
  sourceRow: number;
  gross: number | null;
  discount: number | null;
  netRevenue: number | null;
  otherIncome: number | null;
  paid: number | null;
  debt: number | null;
}

/** Everything shown when a finding is opened (APP-010). */
export interface FindingDetail {
  finding: Finding;
  evidence: Record<string, unknown>;
  run: RunSummary;
  events: ReviewEvent[];
  bill: Bill | null;
  dailyRows: ReportRow[];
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

/** One step of a logged run: codes and counts only. */
export interface WorkflowNodeRun {
  seq: number;
  nodeId: string;
  nodeKind: string;
  status: NodeRunStatus;
  skipKind: SkipKind | null;
  skipNode: string | null;
  errorCode: string | null;
  recordsIn: number;
  recordsOut: number;
  durationMs: number;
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
}

/** A run with each step and the version it ran (WF-031). */
export interface WorkflowRunDetail {
  run: WorkflowRun;
  inputs: WorkflowInputs | null;
  nodes: WorkflowNodeRun[];
  graph: WorkflowGraph;
}

// --- Workflow editing (WF-040, WF-041) ------------------------------------

export type WorkflowDataType =
  | "SOURCE_FILE"
  | "VALIDATION_REPORT"
  | "DAILY_REPORT"
  | "INVOICE_DETAIL"
  | "RETURN_DETAIL"
  | "SOURCE_TABLE"
  | "RECONCILE_TABLE"
  | "FINDINGS"
  | "SIGNAL";

export interface CatalogPort {
  name: string;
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
    | { kind: "text"; max: number };
  required: boolean;
}

export interface CatalogNode {
  kind: string;
  label: string;
  description: string;
  status: "AVAILABLE" | "RESERVED";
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
  group_value: boolean;
}

/** Which table of a file with a group column a step reads (WF-089); absent = LINE. */
export type TableGrain = "LINE" | "ORDER";

/** A column computed once per group (WF-089, CR-004 §4.3); allowlisted formulas only. */
export interface ComputedColumnDefinition {
  key: string;
  name: string;
  formula:
    | { kind: "GROUP_SUM"; column: string; terms: ReconcileTerm[]; blank_as_zero: boolean }
    | {
        kind: "PAYMENT_LABEL";
        columns: string[];
        /** Output label per chosen column key (07/12/2026); absent = the column name. */
        labels?: Record<string, string>;
      };
}

/** A named set of a schema's columns (WF-090, CR-004 §4.5, D-5). */
export interface ColumnGroupDefinition {
  name: string;
  columns: string[];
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
  group_key: string[];
  /** WF-089: absent in schemas saved before it. */
  computed_columns?: ComputedColumnDefinition[];
  /** WF-090: absent in schemas saved before it. */
  column_groups?: ColumnGroupDefinition[];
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
  /** Excel file schemas with a group column: the order table's columns (WF-089). */
  orderColumns?: SchemaColumn[];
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
}

export interface ReconcileSetDefinition {
  name: string;
  keys: ReconcileKeyPair[];
  left_aggregation: Aggregation;
  right_aggregation: Aggregation;
  comparisons: ReconcileComparison[];
  /** WF-089: absent = the line table. */
  left_table?: TableGrain;
  right_table?: TableGrain;
  /** WF-104: report keys found on one side only, with the severity chosen; absent = off. */
  missing?: { left_only?: FindingSeverity; right_only?: FindingSeverity };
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
  left_rows: number[];
  right_rows: number[];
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
}

export interface ReconcileTableData {
  rows: ReconcileRow[];
  keyless_left: number[];
  keyless_right: number[];
}

/** A problem found while reading a file through its schema; no cell values. */
export interface TableIssue {
  code: string;
  blocking: boolean;
  column: string | null;
  rows: number[];
  message: string;
}

export interface ReconcilePreviewSide {
  fileName: string;
  sheet: string;
  records: number;
  issues: TableIssue[];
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
export type CompareOp = "EQ" | "NE" | "GT" | "GTE" | "LT" | "LTE" | "BETWEEN";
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
  quantifier?: Quantifier;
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
export type Quantifier = "ANY_LINE" | "ALL_LINES";
export type OnMissing = "UNKNOWN" | "FALSE" | "TRUE";
export type Severity = "ERROR" | "WARNING" | "INFO";

export interface CriterionDefinition {
  id: string;
  /** Empty when `group` is set. */
  column: string;
  /** WF-090: a column group of the file schema; only HAS_VALUE / IS_EMPTY. */
  group?: string;
  test: CriteriaTest;
  quantifier?: Quantifier;
  on_missing: OnMissing;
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
  grain: { kind: "ROW" } | { kind: "GROUP"; key: string[] };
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
      };
  /** An outcome left out makes no finding; there is no default. */
  severity: Partial<Record<MatchOutcome, Severity>>;
  message: string;
  /** WF-089: on a file, absent = the line table. */
  table?: TableGrain;
}

/** What a check reads in a preview. */
export type CheckInput =
  | { kind: "FILE"; source: { path: string; schema: SourceSchemaDefinition } }
  | {
      kind: "RECONCILE";
      left: { path: string; schema: SourceSchemaDefinition };
      right: { path: string; schema: SourceSchemaDefinition };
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
  recordsIn: number;
  recordsOut: number;
}

export interface EditorRunFinding {
  ruleCode: string;
  severity: FindingSeverity;
  title: string;
  message: string;
  origin: string | null;
  record: string | null;
  sources: { fileName: string; sheet: string; rows: number[] }[];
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
}

// --- Definition approval (WF-079) -------------------------------------------

export type DefinitionKind = "SOURCE_SCHEMA" | "RECONCILE_SET" | "CRITERIA_SET";

/** One cell of a file read through a schema (WF-097). */
export interface SourceCell {
  raw: string | null;
  value: CellValue;
  column: string;
  row?: number;
}

/** One kept row of the file, by column key. */
export interface SourceRecord {
  row: number;
  cells: Record<string, SourceCell>;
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
  left: { fileName: string; sheet: string; name: string };
  right: { fileName: string; sheet: string; name: string };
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
