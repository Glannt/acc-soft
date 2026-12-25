// CR-044 §5.2: a "Kiểm tra" step that judges lines in groups. The Rust core
// judges; this only reads and writes the step's two parameters.

import type { Definition } from "./workflowEditor";
import { countsGroups } from "./classify";
import { setParam } from "./workflowEditor";

import type { CheckRecordResult, CheckTable, RunBranch, SourceRecord } from "../types";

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

/** All groups of the run, also those past the first ones `CheckTable.results` holds. */
export function groupCounts(steps: { branches?: RunBranch[] }[]): { passed: number; notPassed: number } {
  const branches = steps.flatMap((step) => (step.branches && countsGroups(step.branches) ? step.branches : []));
  const sum = (pass: boolean) => branches.filter((b) => (b.port === "pass") === pass).reduce((n, b) => n + b.records, 0);
  return { passed: sum(true), notPassed: sum(false) };
}

export interface GroupVerdict {
  nodeId: string;
  name: string;
  result: CheckRecordResult;
  /** What the findings of the same step say about the group. */
  messages: string[];
}

/** Every group the run judged, passed ones too, by name: the last result of a run whose checks judge groups. */
export function groupVerdicts(
  checks: CheckTable[],
  steps: { nodeId: string; ruleCodes: string[] }[],
  findings: { ruleCode: string; record: string | null; message: string }[],
): GroupVerdict[] {
  return checks
    .flatMap((check) => {
      const codes = steps.find((step) => step.nodeId === check.nodeId)?.ruleCodes ?? [];
      const own = findings.filter((finding) => codes.includes(finding.ruleCode));
      return check.results
        .filter((result) => result.lines)
        .map((result) => {
          const name = groupName(result);
          // The core names a group in upper case and its finding as the cell is written.
          const isOwn = (record: string | null) =>
            result.record.group ? record?.trim().toUpperCase() === name : record?.startsWith("Để trống cột “");
          return { nodeId: check.nodeId, name, result, messages: own.filter((f) => isOwn(f.record)).map((f) => f.message) };
        });
    })
    .sort((a, b) => a.name.localeCompare(b.name, "vi", { numeric: true }));
}
