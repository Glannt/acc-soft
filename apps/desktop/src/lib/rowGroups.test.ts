import { describe, expect, it } from "vitest";
import { undecidedSteps, undecidedText } from "./classify";
import { groupLines, rowGroupsOf, withRowGroups } from "./rowGroups";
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
