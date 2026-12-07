// WF-073: editing a user-defined Excel file schema (CR-002, ADR-012 §1).
// Pure helpers; the Rust validator is the authority when saving.

import type {
  ColumnGroupDefinition,
  ColumnType,
  ComputedColumnDefinition,
  DefinitionVersion,
  SchemaColumn,
  SourceSchemaDefinition,
  TableGrain,
  WorkbookColumns,
} from "../types";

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

/**
 * A computed column per group (WF-089, CR-004 §4.3): only the two allowlisted
 * formulas, columns picked from lists. The Rust core computes the values.
 */
export type ComputedDraft = ComputedColumnDefinition;

export const MAX_COMPUTED = 20;
export const MAX_FORMULA_COLUMNS = 10;

/** A named column group (WF-090, CR-004 §4.5): only tested with “có giá trị” / “trống”. */
export type GroupDraft = ColumnGroupDefinition;

export const MAX_COLUMN_GROUPS = 20;
export const MAX_GROUP_COLUMNS = 20;

/** How group names are compared, as in Rust: spaces collapsed, case ignored. */
export const groupNameKey = (name: string) => name.trim().split(/\s+/).join(" ").toLowerCase();

/**
 * "Chỉ giữ dòng" (WF-088, CR-004 §4.2): the core `row_filter`, one of its two
 * forms. Turned off, the fields stay so turning it on again restores them.
 */
export interface FilterDraft {
  on: boolean;
  kind: "PREFIX_IN" | "HAS_VALUE";
  column: string;
  /** `PREFIX_IN`: prefixes separated by commas, e.g. `HD, CHHD`. */
  prefixes: string;
}

export const MAX_PREFIXES = 50;

export const FILTER_KINDS: { kind: FilterDraft["kind"]; label: string }[] = [
  { kind: "PREFIX_IN", label: "bắt đầu bằng" },
  { kind: "HAS_VALUE", label: "có giá trị" },
];

export const offFilter = (): FilterDraft => ({ on: false, kind: "PREFIX_IN", column: "", prefixes: "" });

/** The prefixes typed, trimmed, empty ones dropped. */
export const prefixList = (text: string) =>
  text
    .split(",")
    .map((p) => p.trim())
    .filter((p) => p !== "");

type RowFilter = NonNullable<SourceSchemaDefinition["row_filter"]>;

/** The stored filter of a draft; `undefined` when it is off. */
export function rowFilterOf(filter: FilterDraft): RowFilter | undefined {
  if (!filter.on) {
    return undefined;
  }
  return filter.kind === "HAS_VALUE"
    ? { kind: "HAS_VALUE", column: filter.column }
    : { kind: "PREFIX_IN", column: filter.column, prefixes: prefixList(filter.prefixes) };
}

/** The draft of a stored filter (off when there is none). */
export const filterDraftOf = (filter: RowFilter | undefined): FilterDraft =>
  filter
    ? {
        on: true,
        kind: filter.kind,
        column: filter.column,
        prefixes: filter.kind === "PREFIX_IN" ? filter.prefixes.join(", ") : "",
      }
    : offFilter();

/**
 * Columns the filter can test: the used columns, or the preset columns of
 * the end-of-day report (from a stored schema, Rust gives them).
 */
export function filterColumns(draft: SchemaDraft, presetColumns: SchemaColumn[]): { key: string; label: string }[] {
  const options =
    draft.mode === "KIOTVIET_DAILY_REPORT"
      ? presetColumns.map((c) => ({ key: c.key, label: c.label ?? c.key }))
      : draft.columns.filter((c) => c.include && c.key.trim()).map((c) => ({ key: c.key.trim(), label: columnName(c) }));
  // A stored filter column the list does not know stays shown, so it is never dropped silently.
  const current = draft.filter.column;
  return current && !options.some((o) => o.key === current) ? [...options, { key: current, label: current }] : options;
}

const columnName = (c: ColumnDraft) => c.label.trim() || c.letter.trim() || c.key.trim();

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
  computed: ComputedDraft[];
  groups: GroupDraft[];
  filter: FilterDraft;
}

export const emptyDraft = (): SchemaDraft => ({
  key: "",
  name: "",
  code: "",
  mode: "HEADER",
  headerRow: null,
  firstDataRow: 2,
  columns: [],
  computed: [],
  groups: [],
  filter: offFilter(),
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
  const rowFilter = rowFilterOf(draft.filter);
  return {
    name: draft.name.trim(),
    code: draft.code.trim().toUpperCase(),
    sheet: { kind: "FIRST" },
    layout,
    // Off: no key at all, so a schema without a filter keeps its stored text and SHA-256.
    ...(rowFilter ? { row_filter: rowFilter } : {}),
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
    ...(draft.mode !== "KIOTVIET_DAILY_REPORT" && draft.computed.length > 0
      ? {
          computed_columns: draft.computed.map((c) => ({
            ...c,
            key: c.key.trim(),
            name: c.name.trim(),
            formula: c.formula.kind === "PAYMENT_LABEL" ? cleanLabels(c.formula) : c.formula,
          })),
        }
      : {}),
    ...(draft.mode !== "KIOTVIET_DAILY_REPORT" && draft.groups.length > 0
      ? { column_groups: draft.groups.map((g) => ({ name: g.name.trim(), columns: g.columns })) }
      : {}),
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
    computed: definition.computed_columns ?? [],
    groups: definition.column_groups ?? [],
    filter: filterDraftOf(definition.row_filter),
  };
}

/** Used line columns a group sum can add up: Tiền / Số lượng, not a group value. */
export const sumColumns = (draft: SchemaDraft) =>
  draft.columns.filter((c) => c.include && !c.groupValue && (c.type === "MONEY" || c.type === "QUANTITY"));

/** Used group-value columns of `type` (terms of a sum, or payment columns when MONEY). */
export const groupValueColumns = (draft: SchemaDraft, type: ColumnType | "") =>
  draft.columns.filter((c) => c.include && c.groupValue && c.type === type);

/** A new computed column with a key unused by any column. */
export function newComputed(draft: SchemaDraft, kind: ComputedDraft["formula"]["kind"]): ComputedDraft {
  const name = kind === "GROUP_SUM" ? "Tổng tiền đơn" : "Phương thức thanh toán";
  const taken = new Set([...draft.columns.map((c) => c.key.trim()), ...draft.computed.map((c) => c.key)]);
  const key = keyFromLabel(name, taken);
  if (kind === "GROUP_SUM") {
    return { key, name, formula: { kind, column: sumColumns(draft)[0]?.key ?? "", terms: [], blank_as_zero: false } };
  }
  return { key, name, formula: { kind, columns: groupValueColumns(draft, "MONEY").map((c) => c.key) } };
}

export const MAX_PAYMENT_LABEL_CHARS = 40;
/** Fixed outputs of a payment label; a typed label may not take them. */
export const PAYMENT_LABEL_FIXED = ["Nhiều phương thức", "Không có thanh toán"];
type PaymentFormula = Extract<ComputedDraft["formula"], { kind: "PAYMENT_LABEL" }>;

/** Sets the output label of payment column `key`; blank clears it (the column name is used). */
export function withPaymentLabel(formula: PaymentFormula, key: string, label: string): PaymentFormula {
  const { [key]: _, ...rest } = formula.labels ?? {};
  const labels = label === "" ? rest : { ...rest, [key]: label };
  const { labels: __, ...plain } = formula;
  return Object.keys(labels).length > 0 ? { ...plain, labels } : plain;
}

/** Trimmed labels of the chosen columns only; no `labels` key when none, so an old definition saves as before. */
function cleanLabels(formula: PaymentFormula): PaymentFormula {
  const { labels: _, ...plain } = formula;
  const labels = Object.fromEntries(
    Object.entries(formula.labels ?? {})
      .map(([key, label]) => [key, label.trim()] as const)
      .filter(([key, label]) => label !== "" && formula.columns.includes(key)),
  );
  return Object.keys(labels).length > 0 ? { ...plain, labels } : plain;
}

/** Problems of the typed labels, as the core checks them (blank = the column name). */
function paymentLabelProblems(draft: SchemaDraft, name: string, formula: PaymentFormula, problems: string[]) {
  const labels = cleanLabels(formula).labels ?? {};
  if (Object.keys(labels).length === 0) {
    return;
  }
  const fixed = PAYMENT_LABEL_FIXED.map((x) => x.toLowerCase());
  const seen = new Set<string>();
  for (const key of formula.columns) {
    const column = draft.columns.find((c) => c.key === key);
    const output = labels[key] ?? (column?.label.trim() || key);
    if (key in labels && [...output].length > MAX_PAYMENT_LABEL_CHARS) {
      problems.push(`Cột tính “${name}”: nhãn “${output}” dài quá ${MAX_PAYMENT_LABEL_CHARS} ký tự.`);
    } else if (key in labels && fixed.includes(output.toLowerCase())) {
      problems.push(`Cột tính “${name}”: nhãn “${output}” trùng kết quả cố định.`);
    } else if (seen.has(output.toLowerCase())) {
      problems.push(`Cột tính “${name}”: hai cột cùng ra nhãn “${output}”.`);
    }
    seen.add(output.toLowerCase());
  }
}

/** A new, empty column group with an unused name. */
export function newGroup(draft: SchemaDraft): GroupDraft {
  const taken = new Set(draft.groups.map((g) => groupNameKey(g.name)));
  let n = draft.groups.length + 1;
  while (taken.has(groupNameKey(`Nhóm cột ${n}`))) {
    n += 1;
  }
  return { name: `Nhóm cột ${n}`, columns: [] };
}

/** The columns of the table a step reads: the line table, or the order table (WF-089). */
export const tableColumns = (schema: DefinitionVersion<SourceSchemaDefinition>, grain: TableGrain): SchemaColumn[] =>
  grain === "ORDER" && schema.orderColumns
    ? schema.orderColumns
    : (schema.columns ?? schema.definition.columns);

/** The table a reconcile side reads when the set has not said: the order table if the file has one. */
export const defaultGrain = (schema: DefinitionVersion<SourceSchemaDefinition> | null): TableGrain =>
  schema?.orderColumns?.length ? "ORDER" : "LINE";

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
    if (draft.computed.length > 0 && !used.some((c) => c.groupKey)) {
      problems.push("Cột tính theo đơn cần chọn cột nhóm.");
    }
    const usedKeys = new Set(keys);
    for (const c of draft.computed) {
      const name = c.name.trim() || c.key;
      if (!c.name.trim()) {
        problems.push("Có cột tính chưa đặt tên.");
      }
      if (usedKeys.has(c.key)) {
        problems.push(`Cột tính “${name}” trùng khóa với một cột.`);
      }
      usedKeys.add(c.key);
      const f = c.formula;
      if (f.kind === "GROUP_SUM" && (!f.column || f.terms.some((t) => !t.column))) {
        problems.push(`Cột tính “${name}”: chọn đủ cột.`);
      }
      if (f.kind === "PAYMENT_LABEL" && f.columns.length === 0) {
        problems.push(`Cột tính “${name}”: chọn ít nhất một cột tiền.`);
      }
      if (f.kind === "PAYMENT_LABEL") {
        paymentLabelProblems(draft, name, f, problems);
      }
    }
    groupProblems(draft, usedKeys, problems);
    if (draft.filter.on && draft.filter.column && !new Set(keys).has(draft.filter.column)) {
      problems.push(`Chỉ giữ dòng: cột “${draft.filter.column}” không còn được dùng.`);
    }
  }
  filterProblems(draft.filter, problems);
  return problems;
}

function filterProblems(filter: FilterDraft, problems: string[]) {
  if (!filter.on) {
    return;
  }
  if (!filter.column) {
    problems.push("Chỉ giữ dòng: chọn cột.");
  }
  const count = prefixList(filter.prefixes).length;
  if (filter.kind === "PREFIX_IN" && (count === 0 || count > MAX_PREFIXES)) {
    problems.push(`Chỉ giữ dòng: nhập 1–${MAX_PREFIXES} tiền tố, cách nhau bởi dấu phẩy.`);
  }
}

function groupProblems(draft: SchemaDraft, keys: Set<string>, problems: string[]) {
  if (draft.groups.length > MAX_COLUMN_GROUPS) {
    problems.push(`Tối đa ${MAX_COLUMN_GROUPS} nhóm cột.`);
  }
  const used = new Map(draft.columns.filter((c) => c.include).map((c) => [c.key.trim(), c]));
  const names = new Set<string>();
  for (const g of draft.groups) {
    const name = g.name.trim();
    const key = groupNameKey(name);
    if (!name) {
      problems.push("Có nhóm cột chưa đặt tên.");
    } else if (names.has(key)) {
      problems.push(`Tên nhóm cột “${name}” bị trùng.`);
    } else if (keys.has(key)) {
      problems.push(`Tên nhóm cột “${name}” trùng khóa của một cột.`);
    }
    names.add(key);
    if (g.columns.length === 0) {
      problems.push(`Nhóm cột “${name}” chưa có cột nào.`);
    } else if (g.columns.length > MAX_GROUP_COLUMNS) {
      problems.push(`Nhóm cột “${name}” có tối đa ${MAX_GROUP_COLUMNS} cột.`);
    }
    const missing = g.columns.filter((k) => !used.has(k));
    if (missing.length > 0) {
      problems.push(`Nhóm cột “${name}”: cột ${missing.join(", ")} không còn được dùng.`);
    }
  }
}
