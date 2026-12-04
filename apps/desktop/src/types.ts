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
}

export interface AuditRun {
  id: string;
  businessDate: string;
  invoiceFile: string;
  dailyFile: string | null;
  startedAt: string;
  policyVersion: string;
  keywordSetVersion: number;
  /** Version of the comparison pairs the run used (WF-003). */
  reconcileProfileVersion: number;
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
  invoiceFile: string;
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

export type ProfileKind = "DAILY_SUMMARY" | "INVOICE_DETAIL" | "RECONCILE" | "RETURN_DETAIL";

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
