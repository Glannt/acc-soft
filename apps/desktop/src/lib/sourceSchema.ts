// WF-073: editing a user-defined Excel file schema (CR-002, ADR-012 §1).
// Pure helpers; the Rust validator is the authority when saving.

import type { ColumnType, SourceSchemaDefinition, WorkbookColumns } from "../types";

/**
 * Column types in plain words. The app may suggest one (CR-003 Q-2); the user
 * confirms it, and a column without a type cannot be saved.
 */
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
  /** `""`: not chosen yet; must be chosen before saving. */
  type: ColumnType | "";
  /** The type is the app's suggestion, not yet confirmed by the user. */
  suggested: boolean;
  /** Display only (CR-003 Q-1): never stored. */
  examples: string[];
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
  type: "",
  suggested: false,
  examples: [],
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

/** One unticked row per column found in the chosen file, with its suggested type. */
export function columnsFromInspection(found: WorkbookColumns): ColumnDraft[] {
  const taken = new Set<string>();
  return found.columns.map((cell) => {
    const key = keyFromLabel(cell.label ?? `cot_${cell.letter}`, taken);
    taken.add(key);
    return {
      ...blankColumn(cell.letter),
      include: false,
      key,
      label: cell.label ?? "",
      type: cell.suggestedType ?? "",
      suggested: cell.suggestedType !== null,
      examples: cell.examples,
    };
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
      // Saving is blocked while a used column has no type (draftProblems).
      type: c.type as ColumnType,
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
      suggested: false,
      examples: [],
      required: c.required,
      groupKey: group.has(c.key),
      groupValue: c.group_value,
    })),
  };
}

/**
 * Applies the columns found in a chosen file (WF-083). A new draft takes the
 * detected layout; a draft that already has columns keeps its layout and its
 * choices, gains example values, and lists the file's other columns unticked.
 */
export function mergeInspection(draft: SchemaDraft, found: WorkbookColumns): SchemaDraft {
  const fresh = columnsFromInspection(found);
  if (draft.columns.length === 0) {
    return {
      ...draft,
      mode: found.headerRow === null ? "POSITION" : "HEADER",
      headerRow: null,
      firstDataRow: found.firstDataRow,
      columns: fresh,
    };
  }
  const match = (c: ColumnDraft) =>
    draft.mode === "POSITION" ? c.letter.trim().toUpperCase() : c.label.trim().toLowerCase();
  const byMatch = new Map(fresh.map((c) => [match(c), c]));
  const kept = draft.columns.map((c) => {
    const seen = byMatch.get(match(c));
    return seen ? { ...c, examples: seen.examples } : c;
  });
  const known = new Set(kept.map(match));
  const taken = new Set(kept.map((c) => c.key));
  const added = fresh
    .filter((c) => !known.has(match(c)))
    .map((c) => {
      const key = keyFromLabel(c.label || `cot_${c.letter}`, taken);
      taken.add(key);
      return { ...c, key };
    });
  return { ...draft, columns: [...kept, ...added] };
}

/** Ticks or unticks every column (the "Chọn tất cả" box). */
export const setAllIncluded = (columns: ColumnDraft[], include: boolean): ColumnDraft[] =>
  columns.map((c) => ({ ...c, include }));

/** State of the "Chọn tất cả" box. */
export function includedState(columns: ColumnDraft[]): "all" | "none" | "some" {
  const ticked = columns.filter((c) => c.include).length;
  return ticked === 0 ? "none" : ticked === columns.length ? "all" : "some";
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
    const untyped = used
      .filter((c) => !c.type)
      .map((c) => c.label.trim() || c.letter.trim() || c.key.trim() || "(chưa đặt tên)");
    if (untyped.length > 0) {
      problems.push(`Chưa chọn kiểu cho cột: ${untyped.join(", ")}.`);
    }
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
