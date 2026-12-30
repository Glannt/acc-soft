// Display helpers for CR-001 audit findings. The UI never decides whether
// something is a finding; it only labels what the Rust core returned.

import type { Finding, FindingSeverity, ReviewStatus } from "../types";
import type { Tone } from "./format";

const ruleLabels: Record<string, string> = {
  DG06: "SALE vẫn giảm giá dòng",
  DG01: "Giảm cả dòng lẫn hóa đơn",
  BC01: "Thiếu hóa đơn ở một nguồn",
  BC02: "Lệch tổng tiền hàng",
  BC03: "Lệch giảm giá hóa đơn",
  BC04: "Lệch khách cần trả",
  BC05: "Lệch thực thu",
  RT01: "Đơn trả chưa khớp đơn bán",
  SOURCE_MISSING: "Thiếu nguồn dữ liệu",
};

/** Display order: discount rules first, then reconciliation. */
const ruleOrder = [
  "DG06",
  "DG01",
  "BC01",
  "BC02",
  "BC03",
  "BC04",
  "BC05",
  "RT01",
  "SOURCE_MISSING",
];

/**
 * Workflow step of a rule (configuration screen): 1 discounts, 2 invoice
 * detail vs end-of-day report (built-in and user pairs), 3 returns file vs
 * report (not yet), 4 the report pairs returns with sales; 0 = notice.
 */
export function ruleStep(ruleCode: string): number {
  if (ruleCode === "DG01" || ruleCode === "DG06") {
    return 1;
  }
  if (ruleCode === "RT01") {
    return 4;
  }
  if (ruleCode === "SOURCE_MISSING") {
    return 0;
  }
  return 2;
}

/** Built-in label, else `fallback` (a pair the user added names itself in
 * the finding title), else the code. */
export function ruleLabel(ruleCode: string, fallback?: string): string {
  return ruleLabels[ruleCode] ?? fallback ?? ruleCode;
}

const rows = (values: number[]) => values.join(", ");

/** "Báo cáo: dòng 127, 288 · Chi tiết: dòng 198" */
export function findingLocation(finding: Finding): string {
  const parts: string[] = [];
  if (finding.dailyRows.length > 0) {
    parts.push(`Báo cáo: dòng ${rows(finding.dailyRows)}`);
  }
  if (finding.detailRows.length > 0) {
    parts.push(`Chi tiết: dòng ${rows(finding.detailRows)}`);
  }
  return parts.length > 0 ? parts.join(" · ") : "—";
}

/** "HD001 · Dòng 12" → its code and its row; a record without a row is its code (an order, a key). */
export function splitRecord(record: string): { code: string | null; row: string | null } {
  const line = /^(?:(.*) · )?(Dòng \d+(?: \(tệp \d+\))?)$/s.exec(record);
  return line ? { code: line[1] ?? null, row: line[2]! } : { code: record || null, row: null };
}

/** The "Dòng" column: what the core says, else the row of the label, else the whole order. */
export function rowsCell(record: string | null, rowsText?: string): string {
  const { code, row } = splitRecord(record ?? "");
  return rowsText || row?.replace("Dòng ", "") || (rowsText === undefined && code ? "Tất cả" : "—");
}

export function severityTone(severity: FindingSeverity): Tone {
  switch (severity) {
    case "ERROR":
      return "error";
    case "WARNING":
      return "warn";
    default:
      return "muted";
  }
}

export const severityLabels: Record<FindingSeverity, string> = {
  ERROR: "Lỗi",
  WARNING: "Cảnh báo",
  INFO: "Thông tin",
};

export interface RuleCount {
  ruleCode: string;
  label: string;
  errors: number;
  total: number;
}

/** Findings per rule in display order; rules without findings are omitted. */
export function ruleSummary(findings: Finding[]): RuleCount[] {
  const counts = new Map<string, RuleCount>();
  for (const finding of findings) {
    const entry = counts.get(finding.ruleCode) ?? {
      ruleCode: finding.ruleCode,
      label: ruleLabel(finding.ruleCode, finding.title),
      errors: 0,
      total: 0,
    };
    entry.total += 1;
    if (finding.severity === "ERROR") {
      entry.errors += 1;
    }
    counts.set(finding.ruleCode, entry);
  }
  const rank = (code: string) => {
    const index = ruleOrder.indexOf(code);
    return index === -1 ? ruleOrder.length : index;
  };
  return [...counts.values()].sort((a, b) => rank(a.ruleCode) - rank(b.ruleCode));
}

// Review status (FR-REVIEW-002). The backend enforces the rules; these
// helpers only label and pre-fill the form.

export const reviewStatusLabels: Record<ReviewStatus, string> = {
  OPEN: "Mới phát hiện",
  REVIEWED: "Đang xác minh",
  RESOLVED: "Đã xử lý",
  IGNORED: "Không phải sai lệch",
};

const reviewStatuses: ReviewStatus[] = ["OPEN", "REVIEWED", "RESOLVED", "IGNORED"];

export function nextStatuses(current: ReviewStatus): ReviewStatus[] {
  return reviewStatuses.filter((status) => status !== current);
}

/** Mirrors `ReviewStatus::needs_note` so the form can ask before saving. */
export function statusNeedsNote(status: ReviewStatus): boolean {
  return status === "RESOLVED" || status === "IGNORED";
}

export function reviewStatusTone(status: ReviewStatus): Tone {
  switch (status) {
    case "OPEN":
      return "info";
    case "REVIEWED":
      return "warn";
    case "RESOLVED":
      return "ok";
    default:
      return "muted";
  }
}

/** Keywords typed one per line or separated by commas. */
export function parseKeywords(text: string): string[] {
  return text
    .split(/[\n,]/)
    .map((keyword) => keyword.trim())
    .filter(Boolean);
}

/** `Finding.origin` of a check the user made (ADR-012 Q-4). */
export const USER_DEFINED = "USER_DEFINED";
/** How results of user-made checks are labelled (Q-4): personal settings, not approved rules. */
export const USER_RULE_LABEL = "Quy tắc do bạn tạo";
