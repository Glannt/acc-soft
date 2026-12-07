// WF-105 (CR-008 §4.4): "Kiểm tra theo mã nhân viên" — a criteria set stored
// as a table of staff-code prefixes. Pure helpers; Rust validates and evaluates.

import type { CriteriaSetDefinition, PrefixRow, SchemaColumn, Severity } from "../types";

/** Same limits as Rust `MAX_PREFIX_ROWS` / `MAX_PREFIX_CHARS`. */
export const MAX_PREFIX_ROWS = 50;
export const MAX_PREFIX_CHARS = 40;

export interface PrefixRowDraft {
  prefix: string;
  nonZero: string;
  zero: string;
  /** "" until chosen: there is no default (ADR-012 §3). */
  severity: Severity | "";
}

export interface PrefixTableDraft {
  staffColumn: string;
  rows: PrefixRowDraft[];
  reportUnmatched: boolean;
  /** CR-008 §4.4: "Chưa xác định loại" is Thông tin by default, editable. */
  unmatchedSeverity: Severity;
}

type PrefixCombination = Extract<CriteriaSetDefinition["combination"], { kind: "PREFIX_TABLE" }>;

export const emptyPrefixTable = (): PrefixTableDraft => ({
  staffColumn: "",
  rows: [],
  reportUnmatched: true,
  unmatchedSeverity: "INFO",
});

export const newPrefixRow = (): PrefixRowDraft => ({
  prefix: "",
  nonZero: "",
  zero: "",
  severity: "",
});

/** Columns the staff column may be, and the two amount columns of a row. */
export const staffColumns = (columns: SchemaColumn[]) => columns.filter((c) => c.type === "TEXT" || c.type === "CODE");
export const amountColumns = (columns: SchemaColumn[]) =>
  columns.filter((c) => c.type === "MONEY" || c.type === "QUANTITY" || c.type === "PERCENT");

export function toPrefixCombination(table: PrefixTableDraft): PrefixCombination {
  return {
    kind: "PREFIX_TABLE",
    staff_column: table.staffColumn,
    rows: table.rows.map((r): PrefixRow => ({
      prefix: r.prefix.trim(),
      non_zero: r.nonZero,
      zero: r.zero,
      severity: (r.severity || "WARNING") as Severity,
    })),
    unmatched: {
      report: table.reportUnmatched,
      severity: table.unmatchedSeverity,
    },
  };
}

export function fromPrefixCombination(combination: PrefixCombination): PrefixTableDraft {
  return {
    staffColumn: combination.staff_column,
    rows: combination.rows.map((r) => ({
      prefix: r.prefix,
      nonZero: r.non_zero,
      zero: r.zero,
      severity: r.severity,
    })),
    reportUnmatched: combination.unmatched.report,
    unmatchedSeverity: combination.unmatched.severity,
  };
}

/** What still blocks saving the table, in plain words (Rust checks again). */
export function prefixTableProblems(table: PrefixTableDraft, columns: SchemaColumn[]): string[] {
  const problems: string[] = [];
  if (!staffColumns(columns).some((c) => c.key === table.staffColumn)) {
    problems.push("Chọn cột nhân viên (cột chữ hoặc mã).");
  }
  if (table.rows.length === 0) {
    problems.push("Thêm ít nhất một dòng mẫu.");
  } else if (table.rows.length > MAX_PREFIX_ROWS) {
    problems.push(`Tối đa ${MAX_PREFIX_ROWS} dòng mẫu.`);
  }
  const amounts = amountColumns(columns);
  const seen: string[] = [];
  table.rows.forEach((row, index) => {
    const at = `Dòng mẫu ${index + 1}: `;
    const prefix = row.prefix.trim();
    // Same comparison as Rust: trimmed, upper case.
    const upper = prefix.toUpperCase();
    if (!prefix || [...prefix].length > MAX_PREFIX_CHARS) {
      problems.push(`${at}mẫu cần 1–${MAX_PREFIX_CHARS} ký tự.`);
    } else if (seen.includes(upper)) {
      problems.push(`${at}mẫu “${prefix}” bị trùng.`);
    } else if (seen.some((s) => s.startsWith(upper) || upper.startsWith(s))) {
      problems.push(`${at}mẫu “${prefix}” chồng với mẫu khác (một mã khớp cả hai).`);
    }
    if (prefix) {
      seen.push(upper);
    }
    if (!amounts.some((c) => c.key === row.nonZero) || !amounts.some((c) => c.key === row.zero)) {
      problems.push(`${at}chọn cột phải khác 0 và cột phải bằng 0 (cột tiền / số).`);
    } else if (row.nonZero === row.zero) {
      problems.push(`${at}hai cột cần khác nhau.`);
    }
    if (!row.severity) {
      problems.push(`${at}chọn mức độ.`);
    }
  });
  return problems;
}
