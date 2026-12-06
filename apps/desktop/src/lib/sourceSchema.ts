// WF-073: editing a user-defined Excel file schema (CR-002, ADR-012 §1).
// Pure helpers; the Rust validator is the authority when saving.

import type { ColumnType, SourceSchemaDefinition, WorkbookHeaders } from "../types";

/** Column types in plain words. Types are chosen by the user, never guessed. */
export const COLUMN_TYPES: { type: ColumnType; label: string }[] = [
  { type: "TEXT", label: "Chữ" },
  { type: "CODE", label: "Mã (hóa đơn, phiếu…)" },
  { type: "MONEY", label: "Tiền (đồng)" },
  { type: "QUANTITY", label: "Số lượng" },
  { type: "PERCENT", label: "Phần trăm" },
  { type: "DATE_TIME", label: "Ngày giờ" },
];

export type ReadMode = "HEADER" | "POSITION" | "KIOTVIET_DAILY_REPORT";

/** One column row in the editor. */
export interface ColumnDraft {
  include: boolean;
  key: string;
  label: string;
  letter: string;
  type: ColumnType;
  required: boolean;
  groupKey: boolean;
  groupValue: boolean;
}

export interface SchemaDraft {
  /** Definition key (`a-z0-9_-`). */
  key: string;
  name: string;
  code: string;
  mode: ReadMode;
  /** `HEADER`: 1-based row, `null` = find it. */
  headerRow: number | null;
  /** `POSITION`: first data row, 1-based. */
  firstDataRow: number;
  columns: ColumnDraft[];
}

export const emptyDraft = (): SchemaDraft => ({
  key: "",
  name: "",
  code: "",
  mode: "HEADER",
  headerRow: null,
  firstDataRow: 2,
  columns: [],
});

export const blankColumn = (letter = ""): ColumnDraft => ({
  include: true,
  key: "",
  label: "",
  letter,
  type: "TEXT",
  required: false,
  groupKey: false,
  groupValue: false,
});

/**
 * An identifier from a Vietnamese label: accents removed, lower case,
 * `_` between words, starting with a letter, at most `max` characters,
 * different from every key in `taken`.
 */
export function keyFromLabel(label: string, taken: Set<string> = new Set(), max = 40): string {
  const base =
    label
      .normalize("NFD")
      .replace(/[̀-ͯ]/g, "")
      .replace(/[đĐ]/g, "d")
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "_")
      .replace(/^_+|_+$/g, "") || "cot";
  const start = /^[a-z]/.test(base) ? base : `c_${base}`;
  const trimmed = start.slice(0, max).replace(/_+$/, "");
  let key = trimmed;
  for (let n = 2; taken.has(key); n += 1) {
    const suffix = `_${n}`;
    key = `${trimmed.slice(0, max - suffix.length)}${suffix}`;
  }
  return key;
}

/** One unticked row per header cell of the sample file, typed as text. */
export function columnsFromHeaders(headers: WorkbookHeaders): ColumnDraft[] {
  const taken = new Set<string>();
  return headers.columns.map((cell) => {
    const key = keyFromLabel(cell.label, taken);
    taken.add(key);
    return { ...blankColumn(cell.column), include: false, key, label: cell.label };
  });
}

/** The stored definition of a draft: only ticked columns. */
export function toDefinition(draft: SchemaDraft): SourceSchemaDefinition {
  const layout: SourceSchemaDefinition["layout"] =
    draft.mode === "HEADER"
      ? { kind: "HEADER", header_row: draft.headerRow }
      : draft.mode === "POSITION"
        ? { kind: "POSITION", first_data_row: draft.firstDataRow }
        : { kind: "KIOTVIET_DAILY_REPORT" };
  const used = draft.mode === "KIOTVIET_DAILY_REPORT" ? [] : draft.columns.filter((c) => c.include);
  return {
    name: draft.name.trim(),
    code: draft.code.trim().toUpperCase(),
    sheet: { kind: "FIRST" },
    layout,
    columns: used.map((c) => ({
      key: c.key.trim(),
      ...(draft.mode === "HEADER" || c.label.trim() ? { label: c.label.trim() } : {}),
      ...(draft.mode === "POSITION" ? { letter: c.letter.trim().toUpperCase() } : {}),
      type: c.type,
      required: c.required,
      group_value: c.groupValue,
    })),
    group_key: used.filter((c) => c.groupKey).map((c) => c.key.trim()),
  };
}

/** A draft from a stored version, to edit it into the next version. */
export function fromDefinition(key: string, definition: SourceSchemaDefinition): SchemaDraft {
  const group = new Set(definition.group_key);
  return {
    key,
    name: definition.name,
    code: definition.code,
    mode: definition.layout.kind,
    headerRow: definition.layout.kind === "HEADER" ? definition.layout.header_row : null,
    firstDataRow: definition.layout.kind === "POSITION" ? definition.layout.first_data_row : 2,
    columns: definition.columns.map((c) => ({
      include: true,
      key: c.key,
      label: c.label ?? "",
      letter: c.letter ?? "",
      type: c.type,
      required: c.required,
      groupKey: group.has(c.key),
      groupValue: c.group_value,
    })),
  };
}

/**
 * Keeps the declared columns of `current` and adds the sample file's other
 * header cells unticked, so reading a new sample never drops a choice.
 */
export function mergeHeaders(current: ColumnDraft[], headers: WorkbookHeaders): ColumnDraft[] {
  const known = new Set(current.map((c) => c.label.trim().toLowerCase()));
  const taken = new Set(current.map((c) => c.key));
  const fresh = columnsFromHeaders(headers)
    .filter((c) => !known.has(c.label.trim().toLowerCase()))
    .map((c) => {
      const key = keyFromLabel(c.label, taken);
      taken.add(key);
      return { ...c, key };
    });
  return [...current, ...fresh];
}

/** What still blocks saving, in plain words (the full check runs on save). */
export function draftProblems(draft: SchemaDraft): string[] {
  const problems: string[] = [];
  if (!draft.name.trim()) {
    problems.push("Chưa đặt tên tệp.");
  }
  if (!/^[A-Z0-9]{1,10}$/.test(draft.code.trim().toUpperCase())) {
    problems.push("Mã ngắn gồm 1–10 chữ in hoa hoặc số, ví dụ HDCT.");
  }
  if (draft.mode !== "KIOTVIET_DAILY_REPORT") {
    const used = draft.columns.filter((c) => c.include);
    if (used.length === 0) {
      problems.push("Chưa chọn cột nào.");
    }
    const keys = used.map((c) => c.key.trim());
    if (new Set(keys).size !== keys.length) {
      problems.push("Có hai cột trùng khóa.");
    }
    if (draft.mode === "POSITION" && used.some((c) => !/^[A-Za-z]{1,3}$/.test(c.letter.trim()))) {
      problems.push("Mỗi cột cần chữ cột, ví dụ A, B, AA.");
    }
    if (used.some((c) => c.groupValue) && !used.some((c) => c.groupKey)) {
      problems.push("Có cột “giá trị của nhóm” nhưng chưa chọn cột nhóm.");
    }
  }
  return problems;
}
