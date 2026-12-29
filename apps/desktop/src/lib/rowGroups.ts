// CR-044 §5.2: a "Kiểm tra" step that judges lines in groups. The Rust core
// judges; this only reads and writes the step's two parameters.

import type { Definition } from "./workflowEditor";
import { setParam } from "./workflowEditor";

import type { CheckRecordResult, SourceRecord } from "../types";

export type GroupPass = "all" | "any";

export interface RowGroups {
  column: string;
  pass: GroupPass;
}

export const GROUP_PASS: Record<GroupPass, string> = {
  all: "Mọi dòng đạt",
  any: "Ít nhất một dòng đạt",
};

/** The groups a step judges; `null` = line by line. */
export const rowGroupsOf = (params: Record<string, unknown> | undefined): RowGroups | null =>
  typeof params?.group_column === "string"
    ? { column: params.group_column, pass: params.group_pass === "any" ? "any" : "all" }
    : null;

export const withRowGroups = (definition: Definition, node: string, groups: RowGroups | null): Definition =>
  setParam(setParam(definition, node, "group_column", groups?.column), node, "group_pass", groups?.pass);

/** The lines of a judged group with their rows; `missing` = lines past the first rows that come with a run. */
export function groupLines(result: CheckRecordResult, rows: SourceRecord[]) {
  const all = result.lines ?? [];
  const lines = all.flatMap((line) => (rows[line.index] ? [{ ...line, record: rows[line.index] }] : []));
  return { lines, missing: all.length - lines.length };
}

export const groupName = (result: CheckRecordResult) => result.record.group?.join(" · ") ?? "(để trống cột nhóm)";
