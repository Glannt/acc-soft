// UI contract v0.4.0 — mirrors `src-tauri/src/views.rs`.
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
export interface Finding {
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
  errorCount: number;
  infoCount: number;
  findings: Finding[];
}
