import { describe, expect, it } from "vitest";
import type { CheckTable } from "../types";
import { undecidedSteps, undecidedText } from "./classify";
import { groupCounts, groupLines, groupVerdicts, rowGroupsOf, withRowGroups } from "./rowGroups";
import type { Definition } from "./workflowEditor";

const definition = {
  schema_version: 1,
  name: "x",
  nodes: [{ id: "k", type: "check.criteria", params: { criteria: "a" }, position: { x: 0, y: 0 } }],
  edges: [],
} as Definition;

describe("groups of a check step", () => {
  it("are written as two parameters and removed together", () => {
    const groups = { column: "code", pass: "any" } as const;
    const set = withRowGroups(definition, "k", groups);
    expect(set.nodes[0].params).toEqual({ criteria: "a", group_column: "code", group_pass: "any" });
    expect(rowGroupsOf(set.nodes[0].params)).toEqual(groups);
    expect(withRowGroups(set, "k", null)).toEqual(definition);
    expect(rowGroupsOf(definition.nodes[0].params)).toBeNull();
  });

  it("show their own rows, and say how many came without a row", () => {
    const rows = [2, 3, 4].map((row) => ({ row, cells: {} }));
    const line = (index: number) => ({ index, outcome: "NO_MATCH" as const, severity: null });
    const result = { record: { group: ["P1"] }, outcome: "NO_MATCH" as const, severity: null, hasFinding: false };
    const { lines, missing } = groupLines({ ...result, lines: [line(0), line(2), line(700)] }, rows);
    expect(lines.map((l) => l.record.row)).toEqual([2, 4]);
    expect(missing).toBe(1);
  });

  it("count apart from the rows of a classification", () => {
    const branch = (port: string, records: number) => ({ port, label: port, records });
    const check = { nodeId: "k", branches: [branch("pass", 3), branch("fail", 1), branch("insufficient", 2)] };
    const classes = { nodeId: "p", branches: [branch("k1", 3), branch("insufficient", 4)] };
    expect(undecidedSteps([check])).toEqual([{ nodeId: "k", records: 2, unit: "nhóm" }]);
    expect(undecidedText([classes, check])).toBe("4 dòng và 2 nhóm");
    const keys = { nodeId: "ds", branches: [branch("undecided_keys", 3000)] };
    expect(undecidedText([keys])).toBe("3.000 mã");
    expect(undecidedText([classes, check, keys])).toBe("4 dòng, 2 nhóm và 3.000 mã");
    expect(undecidedText([{ nodeId: "k", branches: [branch("pass", 3), branch("insufficient", 0)] }])).toBe("");
  });
});

describe("the last result of a run", () => {
  const verdict = (name: string, outcome: "NO_MATCH" | "FULL_MATCH", severity: "ERROR" | null) => ({
    record: { group: [name] },
    outcome,
    severity,
    hasFinding: severity !== null,
    lines: [{ index: 0, outcome, severity }],
  });
  const table = (nodeId: string, results: CheckTable["results"]): CheckTable => ({ nodeId, input: null, total: results.length, results });
  const finding = (ruleCode: string, record: string, message: string) => ({ ruleCode, record, message });

  it("lists every group, passed ones too, with what its own step says", () => {
    const rows = groupVerdicts(
      [table("k1", [verdict("TH2", "NO_MATCH", null), verdict("TH1", "FULL_MATCH", "ERROR")]), table("k2", [verdict("TH1", "NO_MATCH", null)])],
      [
        { nodeId: "k1", ruleCodes: ["r1"] },
        { nodeId: "k2", ruleCodes: ["r2"] },
      ],
      [finding("r1", "TH1", "Thiếu tiền mặt"), finding("r9", "TH1", "của bước khác")],
    );
    expect(rows.map((r) => [r.name, r.nodeId, r.result.outcome, r.messages])).toEqual([
      ["TH1", "k1", "FULL_MATCH", ["Thiếu tiền mặt"]],
      ["TH1", "k2", "NO_MATCH", []],
      ["TH2", "k1", "NO_MATCH", []],
    ]);
  });

  it("finds the message of a group written in lower case, and of the one without a value", () => {
    const blank = { ...verdict("", "NO_MATCH", null), record: { group: null } };
    const rows = groupVerdicts(
      [table("k", [verdict("NGUYỄN A", "FULL_MATCH", "ERROR"), blank])],
      [{ nodeId: "k", ruleCodes: ["r"] }],
      [finding("r", "Nguyễn A", "sai"), finding("r", "Để trống cột “Người bán”", "trống")],
    );
    expect(rows.map((r) => r.messages).sort()).toEqual([["sai"], ["trống"]]);
  });

  it("counts every group of the run, not only the listed ones", () => {
    const branch = (port: string, records: number) => ({ port, label: port, records });
    const steps = [
      { branches: [branch("pass", 599), branch("fail", 1), branch("insufficient", 2)] },
      { branches: [branch("class:a", 7), branch("insufficient", 3)] },
      {},
    ];
    expect(groupCounts(steps)).toEqual({ passed: 599, notPassed: 3 });
  });

  it("leaves out checks that judge line by line", () => {
    const line = { record: { rows: [2] }, outcome: "NO_MATCH" as const, severity: null, hasFinding: false };
    expect(groupVerdicts([table("k", [line])], [], [])).toEqual([]);
  });
});
