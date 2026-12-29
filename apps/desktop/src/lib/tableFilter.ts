// CR-023 §3.3: the "Lọc bảng" step in the editor. What it keeps is decided
// by the Rust core when the workflow runs; these helpers only read and write
// the step's parameters and find the file its table comes from.

import type { DefinitionVersion, SchemaColumn, SourceSchemaDefinition, TableGroupParams } from "../types";
import { GROUP_KIND, groupOf, groupedColumns } from "./tableGroup";
import { linkedColumns } from "./tableLink";
import type { Definition } from "./workflowEditor";

export const FILTER_KIND = "table.filter";
export const EXCEL_KIND = "source.excel";
/** CR-042 §4: one file per day from a folder. */
export const FOLDER_KIND = "source.folder";
/** Steps that read a workbook through a column declaration. */
export const readsWorkbook = (kind: string) => kind === EXCEL_KIND || kind === FOLDER_KIND || kind === FILES_KIND;
/** CMB-003: every file of a folder, for "Gộp các tệp" only; names say nothing. */
export const FILES_KIND = "source.files";
/** Steps whose files come from a folder. */
export const readsFolder = (kind: string) => kind === FOLDER_KIND || kind === FILES_KIND;
/** CMB-003: the files as one table, each order from one file. */
export const COMBINE_KIND = "table.combine";
/** The outputs of the step (`catalog.rs`). */
export const DUPLICATES_PORT = "duplicates";
/** At most this many columns tell an order (`catalog.rs`). */
export const MAX_COMBINE_KEYS = 3;
/** CR-044 §3: a folder step that reads its days into one table. */
export const mergesDays = (node: { type: string; params: Record<string, unknown> }) =>
  node.type === FOLDER_KIND && node.params.mode === "merged";
/** CR-044 §5: rows split into the user's classes; every output has the rows' columns and the class. */
export const CLASSIFY_KIND = "table.classify";
/** CR-044 §4: each left row with every right row that meets the conditions. */
export const LINK_KIND = "table.link";
/** Limits of the step's parameters (`catalog.rs`). */
export const MAX_FILTER_COLUMNS = 200;
export const MAX_FILTER_VALUES = 50;

type Node = Definition["nodes"][number];

/** A step a table goes through; a "Ghép bảng" step also has the way of its right table. */
export type TableStep = Node & {
  right?: TableUpstream | null;
  /** "Gộp các tệp": the output the table comes from. */
  port?: string;
};

export interface TableUpstream {
  source: Node;
  steps: TableStep[];
  /** CR-038: the file table read; absent = its default one. */
  tableKey?: string;
}

/**
 * The "Tệp Excel" step a table input comes from, through any "Lọc bảng" and
 * "Gom nhóm" steps, and those steps in order from the file on.
 */
/** CR-038: the parameter naming which table of a file an input port reads. */
export const tableParamOf = (port: string): string =>
  port === "left" ? "left_table" : port === "right" ? "right_table" : "table";

/** CR-038: the table a step reads when it names none ("Chứng từ"; `main` for declared columns). */
export const DEFAULT_TABLES = ["documents", "main"];

/** CR-038: every table parameter of the steps. */
export const TABLE_PARAMS = ["table", "left_table", "right_table"];

/**
 * CR-038: the columns of the table `key` of a file schema; no key = its
 * "Chứng từ" table (`main` for declared columns), as the run reads it. A
 * table the file does not have in use gives no columns (the step shows it).
 */
export function fileTableColumns(
  schema: { columns?: SchemaColumn[]; tables?: { key: string; columns: SchemaColumn[] }[]; definition: { columns: SchemaColumn[] } },
  key?: string,
): SchemaColumn[] {
  const tables = schema.tables ?? [];
  if (tables.length > 0) {
    const wanted = key || DEFAULT_TABLES.find((k) => tables.some((t) => t.key === k)) || "documents";
    return tables.find((t) => t.key === wanted)?.columns ?? [];
  }
  return schema.columns ?? schema.definition.columns;
}

/**
 * The "Tệp Excel" step a table input comes from, the "Lọc bảng" / "Gom nhóm"
 * / "Phân loại" / "Ghép bảng" (its left table) steps in between, and (CR-038) the file
 * table the first of them, or the step itself, reads.
 */
export function tableSource(
  definition: Definition,
  node: string,
  port: string,
  before: ReadonlySet<string> = new Set(),
): TableUpstream | null {
  const seen = new Set(before);
  const steps: TableStep[] = [];
  let at = { node, port };
  // The table named by the step after "Gộp các tệp", which passes them all on.
  let named: string | undefined;
  for (;;) {
    const edge = definition.edges.find((e) => e.to.node === at.node && e.to.port === at.port);
    const from = edge ? definition.nodes.find((n) => n.id === edge.from.node) : undefined;
    if (!from || seen.has(from.id)) {
      return null;
    }
    seen.add(from.id);
    if (readsWorkbook(from.type)) {
      const reader = definition.nodes.find((n) => n.id === at.node);
      const key = reader?.type === COMBINE_KIND ? named : reader?.params[tableParamOf(at.port)];
      return { source: from, steps: steps.reverse(), tableKey: typeof key === "string" && key ? key : undefined };
    }
    if (from.type === COMBINE_KIND) {
      const out = edge!.from.port;
      const key = definition.nodes.find((n) => n.id === at.node)?.params[tableParamOf(at.port)];
      named = out !== DUPLICATES_PORT && typeof key === "string" ? key : undefined;
      steps.push({ ...from, port: out });
      at = { node: from.id, port: "files" };
      continue;
    }
    if (from.type === LINK_KIND) {
      steps.push({ ...from, right: tableSource(definition, from.id, "right", seen) });
      at = { node: from.id, port: "left" };
      continue;
    }
    if (from.type !== FILTER_KIND && from.type !== GROUP_KIND && from.type !== CLASSIFY_KIND) {
      return null;
    }
    steps.push(from);
    at = { node: from.id, port: "table" };
  }
}

const made = (key: string, label: string, type: SchemaColumn["type"]): SchemaColumn => ({ key, label, type, required: false });
/** The columns "Gộp các tệp" adds (`combine.rs`). */
const COMBINED = [made("ten_tep", "Tên tệp", "TEXT"), made("ngay_giao_dich", "Ngày giao dịch", "DATE_TIME")];
/** And those of its "Đơn trùng". */
const DUPLICATE = [made("ly_do", "Lý do", "TEXT"), made("giu_o_tep", "Đã giữ ở tệp", "TEXT"), made("cot_khac", "Cột khác nhau", "TEXT")];

type Schemas = DefinitionVersion<SourceSchemaDefinition>[];

/** The columns of a table after `steps`, from the file's columns; `schemas` give those of joined tables. */
export function columnsAfter(columns: SchemaColumn[], steps: TableStep[], schemas: Schemas): SchemaColumn[] {
  return steps.reduce(
    (current, step) =>
      step.type === LINK_KIND
        ? linkedColumns(step.params, current, step.right ? upstreamColumns(step.right, schemas) : [])
        : step.type === GROUP_KIND
          ? groupedColumns(current, groupOf(step.params))
          : step.type === CLASSIFY_KIND
            ? [...current, ...classColumn(step.params)]
            : step.type === COMBINE_KIND
              ? [...current, ...COMBINED, ...(step.port === DUPLICATES_PORT ? DUPLICATE : [])]
            : current.filter((c) => textList(step.params.columns).includes(c.key)),
    columns,
  );
}

/** The declaration a file step reads with: its pinned version, else the newest. */
export function schemaOf({ params }: Node, schemas: Schemas) {
  return schemas
    .filter((s) => s.key === params.schema)
    .sort((a, b) => b.version - a.version)
    .find((s) => typeof params.schema_version !== "number" || s.version === params.schema_version);
}

/** The columns of the table that comes this way; none when its file has no declaration. */
export function upstreamColumns(upstream: TableUpstream, schemas: Schemas): SchemaColumn[] {
  const schema = schemaOf(upstream.source, schemas);
  return schema ? columnsAfter(fileTableColumns(schema, upstream.tableKey), upstream.steps, schemas) : [];
}

/** The step that keeps a dialog from trying a sample file: it reads the file itself, without that step's columns. */
export const noSampleAfter = (steps: { type: string }[]): string | null => {
  const names: Record<string, string> = { [LINK_KIND]: "Dò và ghép bảng", [CLASSIFY_KIND]: "Phân loại", [COMBINE_KIND]: "Gộp các tệp" };
  return steps.map((s) => names[s.type]).find(Boolean) ?? null;
};

/** The file steps and the steps in between of every table that comes this way. */
export const everyStep = (upstream: TableUpstream | null): Node[] =>
  upstream
    ? [upstream.source, ...upstream.steps.flatMap((s) => [s, ...everyStep(s.right ?? null)])]
    : [];

/** The result column a "Phân loại" step adds; none until the step is set up. */
function classColumn({ column, column_name: label }: Node["params"]): SchemaColumn[] {
  return typeof column === "string" && typeof label === "string" ? [{ key: column, label, type: "TEXT", required: false }] : [];
}

/**
 * The one "Gom nhóm" step a preview applies to a sample file (a preview reads
 * the file without its "Lọc bảng" steps). shortcut: with two groupings in a
 * row the preview applies none, until previews run the whole chain.
 */
export function previewGroup(steps: Node[]): TableGroupParams | undefined {
  const groups = steps.filter((step) => step.type === GROUP_KIND);
  return groups.length === 1 ? groupOf(groups[0].params) : undefined;
}

/** A list parameter as strings; anything else is an empty list. */
export function textList(value: unknown): string[] {
  return Array.isArray(value) ? value.filter((item): item is string => typeof item === "string") : [];
}

/** Values typed one per line (or separated by commas), trimmed, without blanks or repeats. */
export function parseValues(text: string): string[] {
  return [...new Set(text.split(/[\n,]/).map((v) => v.trim()).filter(Boolean))];
}

/** Values typed one per line, trimmed, without blanks or repeats (whatever the case); a comma is part of a value. */
export function parseLines(text: string): string[] {
  const seen = new Set<string>();
  return text
    .split("\n")
    .map((v) => v.trim())
    .filter((v) => v && !seen.has(v.toLowerCase()) && seen.add(v.toLowerCase()));
}

/**
 * The step's parameters for the columns kept and the lines kept: the row
 * filter is left out unless it has both a column and at least one value.
 */
export function filterParams(columns: string[], rowColumn: string, values: string[], rangeColumn = ""): Record<string, unknown> {
  const params: Record<string, unknown> = { columns };
  if (rowColumn && values.length > 0) {
    params.row_column = rowColumn;
    params.row_values = values;
  }
  if (rangeColumn) {
    params.range_column = rangeColumn;
  }
  return params;
}
