import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

import * as mock from "./mock";
import type {
  AppStatus,
  AuditRun,
  BusinessDay,
  DailySummaryRow,
  ImportBatch,
  ImportKind,
  ImportOutcome,
  InvoiceRow,
  ValidationReport,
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

export async function chooseWorkbook(kind: ImportKind): Promise<string | null> {
  if (!isDesktop) {
    return kind === "daily"
      ? "C:\\KiotViet\\BAO CAO CUOI NGAY 4.12.26.xls"
      : "C:\\KiotViet\\HOA DON NGAY 4.12.26.xlsx";
  }

  const selected = await open({
    multiple: false,
    directory: false,
    title: kind === "daily" ? "Chọn báo cáo cuối ngày" : "Chọn chi tiết hóa đơn",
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
