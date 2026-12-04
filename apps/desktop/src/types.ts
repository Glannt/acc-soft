// UI contract v0.1.0 — mirrors `src-tauri/src/views.rs`.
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
