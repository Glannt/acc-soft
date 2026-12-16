import type { ValidationIssue, ValidationReport } from "../types";

const decimal = new Intl.NumberFormat("vi-VN", { maximumFractionDigits: 0 });

const dateTimeParts = new Intl.DateTimeFormat("en-GB", {
  day: "2-digit",
  month: "2-digit",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
  hour12: false,
  timeZone: "Asia/Ho_Chi_Minh",
});

export function formatMoney(value: number | null): string {
  return value === null ? "—" : `${decimal.format(value)} ₫`;
}

/** CR-015 §2.1: which way a signed amount points; drives colour only, never a sum. */
export type Direction = "in" | "out" | "zero" | "none";

/** CR-015 §3.2 (WF-136): a difference always shows its sign; −, not "-", so it lines up. */
export function formatSignedMoney(value: number | null): { text: string; direction: Direction } {
  if (value === null) {
    return { text: "—", direction: "none" };
  }
  if (value === 0) {
    return { text: formatMoney(0), direction: "zero" };
  }
  const text = formatMoney(Math.abs(value));
  return value > 0 ? { text: `+${text}`, direction: "in" } : { text: `−${text}`, direction: "out" };
}

/**
 * A run's rule-policy version as the user reads it: the stored id keeps its
 * change-request code for tracing ("CR-001/1"); the screen shows no doc code.
 */
export function policyLabel(value: string | null | undefined): string {
  if (!value) {
    return "";
  }
  const coded = /^[A-Z]+-\d+\/(\d+)$/.exec(value);
  return coded ? `Phiên bản quy tắc ${coded[1]}` : value;
}

export function formatNumber(value: number): string {
  return decimal.format(value);
}

export function formatDate(value: string | null): string {
  if (!value) {
    return "—";
  }

  const datePart = value.slice(0, 10);
  const parts = datePart.split("-");
  if (parts.length === 3) {
    return `${parts[2]}/${parts[1]}/${parts[0]}`;
  }
  return value;
}

export function formatDateTime(value: string | null): string {
  if (!value) {
    return "—";
  }

  const parsed = new Date(value);
  if (Number.isNaN(parsed.getTime())) {
    return value;
  }

  const parts = dateTimeParts.formatToParts(parsed);
  const part = (type: Intl.DateTimeFormatPartTypes) =>
    parts.find((item) => item.type === type)?.value ?? "";

  return `${part("day")}/${part("month")}/${part("year")} ${part("hour")}:${part("minute")}`;
}

export function fileName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

/**
 * Reads the business day from a KiotViet export name such as
 * `BAO CAO CUOI NGAY 3.12.26.xls` (d.m.yy, day before month) and returns it as
 * `YYYY-MM-DD`. Mirrors `import_engine::time::parse_file_name_date`; the
 * backend remains the authority and rejects a mismatching workbook.
 */
export function fileNameDate(path: string): string | null {
  const base = fileName(path);
  const stem = base.replace(/\.[A-Za-z][A-Za-z0-9]*$/, "");
  const tokens = stem.split(/[^0-9.]+/).filter(Boolean).reverse();

  for (const token of tokens) {
    const match = /^(\d{1,2})\.(\d{1,2})\.(\d{2}|\d{4})$/.exec(token);
    if (!match) {
      continue;
    }
    const day = Number(match[1]);
    const month = Number(match[2]);
    const rawYear = Number(match[3]);
    const year = rawYear < 100 ? 2000 + rawYear : rawYear;
    const probe = new Date(Date.UTC(year, month - 1, day));
    if (
      probe.getUTCFullYear() === year &&
      probe.getUTCMonth() === month - 1 &&
      probe.getUTCDate() === day
    ) {
      const pad = (value: number) => String(value).padStart(2, "0");
      return `${year}-${pad(month)}-${pad(day)}`;
    }
  }
  return null;
}

export function shortId(value: string): string {
  return value.slice(0, 8);
}

export const recordTypeLabels: Record<string, string> = {
  INVOICE: "Hóa đơn",
  RETURN: "Trả hàng",
  PAYMENT_METHOD: "Phương thức",
  OTHER: "Khác",
};

export const paymentMethodLabels: Record<string, string> = {
  ALL: "Tất cả",
  CASH: "Tiền mặt",
  CARD: "Thẻ",
  WALLET: "Ví",
  TRANSFER: "Chuyển khoản",
  OTHER: "Khác",
};

export const fileTypeLabels: Record<string, string> = {
  DAILY_SUMMARY: "Báo cáo cuối ngày",
  INVOICE_DETAIL: "Chi tiết hóa đơn",
};

export const batchStatusLabels: Record<string, string> = {
  COMPLETED: "Hoàn tất",
  PROCESSING: "Đang xử lý",
  FAILED: "Thất bại",
};

export type Tone = "neutral" | "info" | "ok" | "warn" | "error" | "muted";

export function recordTypeTone(recordType: string): Tone {
  switch (recordType) {
    case "INVOICE":
      return "info";
    case "RETURN":
      return "warn";
    case "PAYMENT_METHOD":
      return "ok";
    default:
      return "muted";
  }
}

export function batchStatusTone(status: string): Tone {
  switch (status) {
    case "COMPLETED":
      return "ok";
    case "FAILED":
      return "error";
    default:
      return "warn";
  }
}

export function invoiceStatusTone(status: string | null): Tone {
  if (!status) {
    return "muted";
  }
  if (status.toLocaleLowerCase("vi").includes("hủy")) {
    return "error";
  }
  if (status.toLocaleLowerCase("vi").includes("hoàn")) {
    return "ok";
  }
  return "neutral";
}

/** "Sheet · dòng 12 · cột X" — where a validation issue sits in the workbook. */
export function issueLocation(issue: ValidationIssue): string {
  const parts: string[] = [];
  if (issue.sheet) {
    parts.push(issue.sheet);
  }
  if (issue.row !== null) {
    parts.push(`dòng ${issue.row}`);
  }
  if (issue.column) {
    parts.push(`cột ${issue.column}`);
  }
  return parts.length > 0 ? parts.join(" · ") : "Toàn tệp";
}

/** One-line verdict for the validation summary. Counts come from the backend. */
export function validationHeadline(report: ValidationReport): string {
  const rows = `${formatNumber(report.dataRows)} dòng dữ liệu`;
  if (!report.importable) {
    const warnings = report.warningCount > 0 ? ` · ${report.warningCount} cảnh báo` : "";
    return `Chưa thể nhập · ${report.errorCount} lỗi cần sửa${warnings}`;
  }
  if (report.warningCount > 0) {
    return `Có thể nhập · ${rows} · ${report.warningCount} cảnh báo cần xem lại`;
  }
  return `Hợp lệ · ${rows} sẵn sàng nhập`;
}
