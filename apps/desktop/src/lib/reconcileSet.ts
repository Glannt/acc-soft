// WF-077: editing a reconcile set between two Excel files (CR-002, ADR-012 §2).
// Pure helpers; the Rust validator is the authority when saving or previewing.

import { formatMoney, formatSignedMoney, type Direction } from "./format";
import { keyFromLabel } from "./sourceSchema";
import type {
  Aggregation,
  CellValue,
  FindingSeverity,
  ReconcileSetDefinition,
  ReconcileTableData,
  SchemaColumn,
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
  /** WF-092: a text comparison (Trái = Phải, one column per side); `null` = sum comparison. */
  text: { trim: boolean; ignoreCase: boolean } | null;
  /** CR-022 §3.4: report a key on both sides whose comparison fails or lacks data; `null` = not reported. */
  report: FindingSeverity | null;
  /** CR-029: name shown in the table's columns; "" = the id. */
  label: string;
}

/** CR-029: a group of comparisons with its own result per key. */
export interface GroupDraft {
  id: string;
  name: string;
  /** Comparison ids. */
  comparisons: string[];
  report: FindingSeverity | null;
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
  /** WF-104: report keys only on the left / right file; `null` = not reported. */
  missingLeft: FindingSeverity | null;
  missingRight: FindingSeverity | null;
  groups: GroupDraft[];
}

/** WF-104 (CR-008 §3): the severity a newly ticked side starts with; the user may change it. */
export const DEFAULT_MISSING_SEVERITY: FindingSeverity = "WARNING";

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
  missingLeft: null,
  missingRight: null,
  groups: [],
});

/** Columns that can be a match key: every column (WF-092); Tiền / Số lượng match by their number. */
export const keyColumns = (columns: SchemaColumn[]) => columns;

/** Columns a text comparison can use. */
export const textColumns = (columns: SchemaColumn[]) =>
  columns.filter((c) => c.type === "TEXT" || c.type === "CODE");

/** Columns that can be compared. */
export const amountColumns = (columns: SchemaColumn[]) =>
  columns.filter((c) => c.type === "MONEY" || c.type === "QUANTITY");

/**
 * Why a file offers nothing to pick (WF-084, CR-003), or `null` when it has
 * both a key column (any type, WF-092) and a comparable column (Tiền / Số lượng).
 */
export function missingColumnsHint(code: string, columns: SchemaColumn[]): string | null {
  const noKey = keyColumns(columns).length === 0;
  const noAmount = amountColumns(columns).length === 0;
  if (!noKey && !noAmount) {
    return null;
  }
  const missing = [noKey && "cột để ghép", noAmount && "cột Tiền hoặc Số lượng để so"].filter(Boolean);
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
    report: null,
    text: null,
    label: "",
  };
}

/** A new text comparison (WF-092), its id taken from the first text column on the left. */
export function newTextComparison(draft: SetDraft, left: SchemaColumn[], right: SchemaColumn[]): ComparisonDraft {
  const first = textColumns(left)[0];
  const second = textColumns(right)[0];
  const id = keyFromLabel(first ? first.key : "so_chu", new Set(draft.comparisons.map((c) => c.id)), 20);
  return {
    id,
    left: [{ column: first?.key ?? "", negate: false }],
    right: [{ column: second?.key ?? "", negate: false }],
    blankAsZero: false,
    report: null,
    text: { trim: true, ignoreCase: false },
    label: "",
  };
}

/**
 * CR-029: a new group, named, with no comparison yet; its id is never typed.
 * It reports by default (owner 11/12/2026): a group's result goes straight out
 * of the step to "Gộp kết quả", no "Kiểm tra" step needed.
 */
export function newGroup(draft: SetDraft): GroupDraft {
  const ids = new Set(draft.groups.map((g) => g.id));
  let n = draft.groups.length + 1;
  while (ids.has(`nhom_${n}`)) n += 1;
  return { id: `nhom_${n}`, name: `Nhóm ${n}`, comparisons: [], report: DEFAULT_MISSING_SEVERITY };
}

/** CR-029 AC-7: a removed comparison leaves every group (a group left empty is reported, not removed). */
export function withoutComparison(draft: SetDraft, index: number): Pick<SetDraft, "comparisons" | "groups"> {
  const id = draft.comparisons[index]?.id;
  return {
    comparisons: draft.comparisons.filter((_, i) => i !== index),
    groups: draft.groups.map((g) => ({ ...g, comparisons: g.comparisons.filter((c) => c !== id) })),
  };
}

/** A comparison renamed (its id) stays in its groups. */
export function withComparisonId(draft: SetDraft, index: number, id: string): Pick<SetDraft, "comparisons" | "groups"> {
  const old = draft.comparisons[index]?.id;
  return {
    comparisons: draft.comparisons.map((c, i) => (i === index ? { ...c, id } : c)),
    groups: draft.groups.map((g) => ({ ...g, comparisons: g.comparisons.map((c) => (c === old ? id : c)) })),
  };
}

/** How a comparison is named to the user: its label, else its id. */
export const comparisonName = (c: { id: string; label?: string }) => c.label?.trim() || c.id;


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
      blank_as: c.blankAsZero && !c.text ? "ZERO" : "UNKNOWN",
      // Only a text comparison writes `text`, so older sets keep their content.
      ...(c.text ? { text: { trim: c.text.trim, ignore_case: c.text.ignoreCase } } : {}),
      // CR-022: written only when on, so older sets keep their content.
      ...(c.report ? { report: c.report } : {}),
      // CR-029: written only when given, so older sets keep their content.
      ...(c.label.trim() ? { label: c.label.trim() } : {}),
    })),
    ...(draft.groups.length
      ? {
          groups: draft.groups.map((g) => ({
            id: g.id,
            name: g.name.trim(),
            comparisons: g.comparisons,
            ...(g.report ? { report: g.report } : {}),
          })),
        }
      : {}),
    // WF-104: written only when a side is on, so older sets keep their content.
    ...(draft.missingLeft || draft.missingRight
      ? {
          missing: {
            ...(draft.missingLeft ? { left_only: draft.missingLeft } : {}),
            ...(draft.missingRight ? { right_only: draft.missingRight } : {}),
          },
        }
      : {}),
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
      text: c.text ? { trim: c.text.trim, ignoreCase: c.text.ignore_case } : null,
      report: c.report ?? null,
      label: c.label ?? "",
    })),
    missingLeft: definition.missing?.left_only ?? null,
    missingRight: definition.missing?.right_only ?? null,
    groups: (definition.groups ?? []).map((g) => ({
      id: g.id,
      name: g.name,
      comparisons: [...g.comparisons],
      report: g.report ?? null,
    })),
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
    if (c.text) {
      if (c.left.length !== 1 || c.right.length !== 1) {
        problems.push(`Phép so chữ “${c.id}”: mỗi bên đúng một cột.`);
      } else if ([...used].some((type) => type !== "TEXT" && type !== "CODE")) {
        problems.push(`Phép so chữ “${c.id}”: chỉ so cột Chữ hoặc Mã.`);
      }
      continue;
    }
    if (used.has("MONEY") && used.has("QUANTITY")) {
      problems.push(`Phép so “${c.id}”: không trộn cột tiền với cột số lượng.`);
    }
  }
  for (const g of draft.groups) {
    if (!g.name.trim()) {
      problems.push("Có nhóm phép so chưa đặt tên.");
    }
    if (g.comparisons.length === 0) {
      problems.push(`Nhóm “${g.name.trim() || g.id}” chưa có phép so nào.`);
    }
  }
  return problems;
}

/** WF-104: keys found on one side only in a preview table (keyless rows are not keys). */
export function oneSidedCounts(table: ReconcileTableData): { leftOnly: number; rightOnly: number } {
  return {
    leftOnly: table.rows.filter((row) => row.presence === "LEFT_ONLY").length,
    rightOnly: table.rows.filter((row) => row.presence === "RIGHT_ONLY").length,
  };
}

/** A cell of the reconciliation table in words; never a guessed value. */
/**
 * WF-136: a difference cell with its sign. A DECIMAL arrives as the core's
 * text; its sign is read from that text, not recomputed.
 */
export function signedCellText(value: CellValue | null): { text: string; direction: Direction } {
  if (value?.kind === "MONEY") {
    return formatSignedMoney(value.value);
  }
  if (value?.kind === "DECIMAL") {
    const negative = value.value.startsWith("-");
    const digits = negative ? value.value.slice(1) : value.value;
    if (/^0*(\.0*)?$/.test(digits)) {
      return { text: value.value.replace(/^-/, ""), direction: "zero" };
    }
    return negative ? { text: `−${digits}`, direction: "out" } : { text: `+${digits}`, direction: "in" };
  }
  return { text: cellText(value), direction: "none" };
}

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
