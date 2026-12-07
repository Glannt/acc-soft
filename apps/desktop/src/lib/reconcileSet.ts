// WF-077: editing a reconcile set between two Excel files (CR-002, ADR-012 §2).
// Pure helpers; the Rust validator is the authority when saving or previewing.

import { formatMoney } from "./format";
import { keyFromLabel } from "./sourceSchema";
import type {
  Aggregation,
  CellValue,
  ReconcileSetDefinition,
  SchemaColumn,
  TableGrain,
} from "../types";

export interface KeyDraft {
  left: string;
  right: string;
  trim: boolean;
  ignoreCase: boolean;
}

export interface TermDraft {
  column: string;
  negate: boolean;
}

export interface ComparisonDraft {
  id: string;
  left: TermDraft[];
  right: TermDraft[];
  /** A blank counts as 0 instead of "unknown". */
  blankAsZero: boolean;
}

export interface SetDraft {
  /** Definition key (`a-z0-9_-`). */
  key: string;
  name: string;
  keys: KeyDraft[];
  /** `null` until the user chooses: summing is never implied (CR-002 §1.2). */
  leftAggregation: Aggregation | null;
  rightAggregation: Aggregation | null;
  comparisons: ComparisonDraft[];
  /** WF-089: `null` = not chosen; the editor uses the order table when the file has one. */
  leftTable: TableGrain | null;
  rightTable: TableGrain | null;
}

export const MAX_KEYS = 5;
export const MAX_COMPARISONS = 20;
export const MAX_TERMS = 10;

export const emptySetDraft = (): SetDraft => ({
  key: "",
  name: "",
  keys: [{ left: "", right: "", trim: true, ignoreCase: false }],
  leftAggregation: null,
  rightAggregation: null,
  comparisons: [],
  leftTable: null,
  rightTable: null,
});

/** Columns that can be a match key. */
export const keyColumns = (columns: SchemaColumn[]) =>
  columns.filter((c) => c.type === "TEXT" || c.type === "CODE");

/** Columns that can be compared. */
export const amountColumns = (columns: SchemaColumn[]) =>
  columns.filter((c) => c.type === "MONEY" || c.type === "QUANTITY");

/**
 * Why a file offers nothing to pick (WF-084, CR-003), or `null` when it has
 * both a key column (Chữ / Mã) and a comparable column (Tiền / Số lượng).
 */
export function missingColumnsHint(code: string, columns: SchemaColumn[]): string | null {
  const noKey = keyColumns(columns).length === 0;
  const noAmount = amountColumns(columns).length === 0;
  if (!noKey && !noAmount) {
    return null;
  }
  const missing = [noKey && "cột Chữ hoặc Mã để ghép", noAmount && "cột Tiền hoặc Số lượng để so"].filter(Boolean);
  return `Tệp ${code} chưa có ${missing.join(" và ")}. Mở khai báo cột của tệp để chọn đúng kiểu.`;
}

/** The name a column shows in the editor. */
export const columnName = (column: SchemaColumn) => column.label || column.letter || column.key;

/** A new comparison, its id taken from the first amount column on the left. */
export function newComparison(draft: SetDraft, left: SchemaColumn[], right: SchemaColumn[]): ComparisonDraft {
  const first = amountColumns(left)[0];
  const second = amountColumns(right)[0];
  const id = keyFromLabel(first ? first.key : "so", new Set(draft.comparisons.map((c) => c.id)), 20);
  return {
    id,
    left: [{ column: first?.key ?? "", negate: false }],
    right: [{ column: second?.key ?? "", negate: false }],
    blankAsZero: false,
  };
}

/** The stored definition of a draft whose problems are all fixed. */
export function toSetDefinition(draft: SetDraft): ReconcileSetDefinition {
  return {
    name: draft.name.trim(),
    keys: draft.keys.map((k) => ({ left: k.left, right: k.right, trim: k.trim, ignore_case: k.ignoreCase })),
    left_aggregation: draft.leftAggregation ?? "NONE",
    right_aggregation: draft.rightAggregation ?? "NONE",
    comparisons: draft.comparisons.map((c) => ({
      id: c.id.trim(),
      left: c.left,
      right: c.right,
      blank_as: c.blankAsZero ? "ZERO" : "UNKNOWN",
    })),
    // The line table is the default: only ORDER is written, so older sets keep their content.
    ...(draft.leftTable === "ORDER" ? { left_table: "ORDER" as const } : {}),
    ...(draft.rightTable === "ORDER" ? { right_table: "ORDER" as const } : {}),
  };
}

/** A draft from a stored version, to edit it into the next version. */
export function fromSetDefinition(key: string, definition: ReconcileSetDefinition): SetDraft {
  return {
    key,
    name: definition.name,
    keys: definition.keys.map((k) => ({ left: k.left, right: k.right, trim: k.trim, ignoreCase: k.ignore_case })),
    leftAggregation: definition.left_aggregation,
    rightAggregation: definition.right_aggregation,
    comparisons: definition.comparisons.map((c) => ({
      id: c.id,
      left: c.left.map((t) => ({ column: t.column, negate: t.negate })),
      right: c.right.map((t) => ({ column: t.column, negate: t.negate })),
      blankAsZero: c.blank_as === "ZERO",
    })),
    leftTable: definition.left_table ?? "LINE",
    rightTable: definition.right_table ?? "LINE",
  };
}

/** What still blocks saving, in plain words (the full check runs in Rust). */
export function setProblems(draft: SetDraft, left: SchemaColumn[], right: SchemaColumn[]): string[] {
  const problems: string[] = [];
  if (!draft.name.trim()) {
    problems.push("Chưa đặt tên cấu hình đối soát.");
  }
  if (draft.keys.length === 0 || draft.keys.some((k) => !k.left || !k.right)) {
    problems.push("Chọn cột khóa ở cả hai bên.");
  }
  if (draft.leftAggregation === null || draft.rightAggregation === null) {
    problems.push("Chọn cộng theo mã hay so từng dòng cho từng bên.");
  }
  const ids = draft.comparisons.map((c) => c.id.trim());
  if (ids.some((id) => !/^[a-z][a-z0-9_]{0,19}$/.test(id))) {
    problems.push("Mã phép so gồm a–z, 0–9 và _, bắt đầu bằng chữ, tối đa 20 ký tự.");
  }
  if (new Set(ids).size !== ids.length) {
    problems.push("Có hai phép so trùng mã.");
  }
  const types = (columns: SchemaColumn[], terms: TermDraft[]) =>
    terms.map((t) => columns.find((c) => c.key === t.column)?.type);
  for (const c of draft.comparisons) {
    if (c.left.length === 0 || c.right.length === 0 || [...c.left, ...c.right].some((t) => !t.column)) {
      problems.push(`Phép so “${c.id}”: chọn cột ở cả hai bên.`);
      continue;
    }
    const used = new Set([...types(left, c.left), ...types(right, c.right)]);
    if (used.has("MONEY") && used.has("QUANTITY")) {
      problems.push(`Phép so “${c.id}”: không trộn cột tiền với cột số lượng.`);
    }
  }
  return problems;
}

/** A cell of the reconciliation table in words; never a guessed value. */
export function cellText(value: CellValue | null): string {
  if (value === null) {
    return "—";
  }
  switch (value.kind) {
    case "MONEY":
      return formatMoney(value.value);
    case "DECIMAL":
    case "TEXT":
    case "DATE_TIME":
      return value.value;
    case "MISSING":
      return "—";
    case "INVALID":
      return "không hợp lệ";
  }
}
