// CR-023 §3.3: the "Lọc bảng" step in the editor. What it keeps is decided
// by the Rust core when the workflow runs; these helpers only read and write
// the step's parameters and find the file its table comes from.

import type { SchemaColumn, TableGroupParams } from "../types";
import { GROUP_KIND, groupOf, groupedColumns } from "./tableGroup";
import type { Definition } from "./workflowEditor";

export const FILTER_KIND = "table.filter";
const EXCEL_KIND = "source.excel";
/** Limits of the step's parameters (`catalog.rs`). */
export const MAX_FILTER_COLUMNS = 200;
export const MAX_FILTER_VALUES = 50;

type Node = Definition["nodes"][number];

/**
 * The "Tệp Excel" step a table input comes from, through any "Lọc bảng" and
 * "Gom nhóm" steps, and those steps in order from the file on.
 */
export function tableSource(definition: Definition, node: string, port: string): { source: Node; steps: Node[] } | null {
  const seen = new Set<string>();
  const steps: Node[] = [];
  let at = { node, port };
  for (;;) {
    const edge = definition.edges.find((e) => e.to.node === at.node && e.to.port === at.port);
    const from = edge ? definition.nodes.find((n) => n.id === edge.from.node) : undefined;
    if (!from || seen.has(from.id)) {
      return null;
    }
    seen.add(from.id);
    if (from.type === EXCEL_KIND) {
      return { source: from, steps: steps.reverse() };
    }
    if (from.type !== FILTER_KIND && from.type !== GROUP_KIND) {
      return null;
    }
    steps.push(from);
    at = { node: from.id, port: "table" };
  }
}

/** The columns of a table after `steps`, from the file's columns. */
export function columnsAfter(columns: SchemaColumn[], steps: Node[]): SchemaColumn[] {
  return steps.reduce(
    (current, step) =>
      step.type === GROUP_KIND
        ? groupedColumns(current, groupOf(step.params))
        : current.filter((c) => textList(step.params.columns).includes(c.key)),
    columns,
  );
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

/**
 * The step's parameters for the columns kept and the lines kept: the row
 * filter is left out unless it has both a column and at least one value.
 */
export function filterParams(columns: string[], rowColumn: string, values: string[]): Record<string, unknown> {
  const params: Record<string, unknown> = { columns };
  if (rowColumn && values.length > 0) {
    params.row_column = rowColumn;
    params.row_values = values;
  }
  return params;
}
