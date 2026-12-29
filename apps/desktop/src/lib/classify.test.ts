import { describe, expect, it } from "vitest";

import {
  classTargets,
  classifyDraft,
  classifyParams,
  classifyProblems,
  newClass,
  stepsNaming,
  toClassification,
  undecidedSteps,
  withClasses,
} from "./classify";
import type { ClassifyDraft } from "./classify";
import { SEED_OPTIONS as options } from "./criteriaSet";
import { newCriterionItem } from "./conditionalDraft";
import { columnsAfter, tableSource } from "./tableFilter";
import type { CriterionDefinition, SchemaColumn } from "../types";
import type { Definition } from "./workflowEditor";

const col = (key: string, label: string): SchemaColumn => ({ key, label, type: "TEXT", required: false });
const columns = [col("ma", "Mã"), col("ghi_chu", "Ghi chú")];

const draft = (patch: Partial<ClassifyDraft> = {}): ClassifyDraft => {
  const criterion = {
    ...newCriterionItem({ criteria: [] }),
    label: "Có từ A",
    column: "ghi_chu",
    op: "CONTAINS",
    text: "a, b",
  };
  return {
    name: "Nhóm",
    criteria: [criterion],
    classes: [{ id: "l1", name: "Loại A", when: [{ criterion: criterion.id, holds: true, or: false }] }],
    ...patch,
  };
};

const node = (id: string, type: string, params: Record<string, unknown> = {}) => ({ id, type, params });
const wire = (from: string, port: string, to: string, input = "table") => ({ from: { node: from, port }, to: { node: to, port: input } });
const params = {
  classification: "phan-loai-1",
  classes: [
    { id: "l1", name: "Loại A" },
    { id: "l2", name: "Loại B" },
  ],
  column: "nhom",
  column_name: "Nhóm",
};
const definition: Definition = {
  schema_version: 1,
  name: "x",
  nodes: [
    node("file", "source.excel", { schema: "hd" }),
    node("cls", "table.classify", params),
    node("keep", "table.filter", { columns: ["ma", "nhom"], row_column: "nhom", row_values: ["loại a"] }),
    node("chk", "check.criteria", { criteria: "bo" }),
    node("other", "check.criteria", { criteria: "bo" }),
  ],
  edges: [wire("file", "table", "cls"), wire("cls", "all", "keep"), wire("cls", "class:l1", "chk"), wire("file", "table", "other")],
};

describe("the table after a Phân loại step", () => {
  it("is followed back through any of its outputs and has the class column", () => {
    for (const reader of ["keep", "chk"]) {
      const found = tableSource(definition, reader, "table");
      expect(found?.source.id).toBe("file");
      expect(found?.steps.map((s) => s.id)).toEqual(["cls"]);
      expect(columnsAfter(columns, found!.steps, []).at(-1)).toEqual({ key: "nhom", label: "Nhóm", type: "TEXT", required: false });
    }
  });

  it("has no class column until the step is set up", () => {
    expect(columnsAfter(columns, [node("cls", "table.classify")], [])).toEqual(columns);
  });
});

describe("editing the classes", () => {
  it("round-trips: names from the step, conditions from the saved classification", () => {
    const saved = toClassification(draft());
    expect(saved).toMatchObject({ name: "Nhóm", classes: [{ id: "l1", when: [{ criterion: "c1", holds: true }] }] });
    expect(JSON.stringify(saved.classes)).not.toContain("Loại A");
    expect(classifyDraft({ classes: [{ id: "l1", name: "Loại A" }], column_name: "Nhóm" }, saved)).toEqual(draft());
  });

  it("keeps a class of the step that the saved conditions do not have, without conditions", () => {
    expect(classifyDraft(params, null).classes.map((c) => [c.id, c.when.length])).toEqual([
      ["l1", 0],
      ["l2", 0],
    ]);
  });

  it("saves only the criteria a class uses", () => {
    const d = draft();
    const unused = { ...d.criteria[0], id: "c9", label: "Thừa" };
    expect(toClassification({ ...d, criteria: [...d.criteria, unused] }).criteria.map((c) => c.id)).toEqual(["c1"]);
  });

  it("never gives a new class the id of one the step had, whose wire may still be there", () => {
    const d = { ...draft(), classes: [draft().classes[0]] };
    expect(newClass(d, ["l1", "l2"]).id).toBe("l3");
  });

  it("makes the column key once: a new name keeps it, a clash with the input changes it", () => {
    const first = classifyParams({}, draft({ name: "Ghi chú" }), "k", columns);
    expect(first).toMatchObject({ classification: "k", column: "ghi_chu_2", column_name: "Ghi chú", classes: [{ id: "l1", name: "Loại A" }] });
    expect(classifyParams({ column: "nhom", table: "main", classification_version: 1 }, draft({ name: "Tên mới" }), "k2", columns)).toEqual({
      table: "main",
      classification: "k2",
      column: "nhom",
      column_name: "Tên mới",
      classes: [{ id: "l1", name: "Loại A" }],
    });
    expect(classifyParams({ column: "ma" }, draft(), "k", columns).column).toBe("nhom");
  });
});

describe("what blocks saving", () => {
  const problems = (patch: Partial<ClassifyDraft>) => classifyProblems(draft(patch), columns, options).join(" ");
  const one = draft().classes[0];

  it("is nothing for a complete draft", () => {
    expect(classifyProblems(draft(), columns, options)).toEqual([]);
  });

  it("names each problem", () => {
    expect(problems({ name: " " })).toContain("tên cột kết quả");
    expect(problems({ name: "ghi CHÚ" })).toContain("đã có cột");
    expect(problems({ classes: [] })).toContain("1–12 loại");
    expect(problems({ classes: [{ ...one, name: "" }] })).toContain("Loại 1: đặt tên");
    expect(problems({ classes: [one, { ...one, id: "l2", name: "loại a" }] })).toContain("trùng tên");
    expect(problems({ classes: [{ ...one, name: "Chưa phân loại" }] })).toContain("nhánh có sẵn");
    expect(problems({ classes: [{ ...one, when: [] }] })).toContain("thêm điều kiện");
    expect(problems({ classes: [{ ...one, when: [{ criterion: "", holds: true }] }] })).toContain("chọn tiêu chí");
    expect(problems({ criteria: [{ ...draft().criteria[0], text: "" }] })).toContain("Có từ A");
  });
});

describe("wires and names later steps depend on", () => {
  it("names the steps a class is wired to", () => {
    expect(classTargets(definition, "cls", "l1").map((n) => n.id)).toEqual(["chk"]);
    expect(classTargets(definition, "cls", "l2")).toEqual([]);
  });

  it("keeps every wire on rename and reorder, drops only those of a deleted class", () => {
    const swapped = withClasses(definition, "cls", { ...params, classes: [params.classes[1], { id: "l1", name: "Tên khác" }] });
    expect(swapped.edges).toEqual(definition.edges);
    const less = withClasses(definition, "cls", { ...params, classes: [params.classes[1]] });
    expect(less.edges).toEqual(definition.edges.filter((e) => e.from.port !== "class:l1"));
    expect(less.nodes.find((n) => n.id === "cls")!.params.classes).toEqual([params.classes[1]]);
  });

  it("finds later steps comparing the class column with a name", () => {
    const criterion: CriterionDefinition = {
      id: "c1",
      column: "nhom",
      test: { op: "EQUALS", value: "Loại B" } as unknown as CriterionDefinition["test"],
      on_missing: "UNKNOWN",
    };
    const read = (n: Definition["nodes"][number]) => (n.params.criteria === "bo" ? [criterion] : []);
    expect(stepsNaming(definition, "cls", "Loại A", read).map((n) => n.id)).toEqual(["keep"]);
    // "other" reads the file itself, before the classes exist.
    expect(stepsNaming(definition, "cls", "Loại B", read).map((n) => n.id)).toEqual(["chk"]);
    expect(stepsNaming(definition, "cls", "", read)).toEqual([]);
  });
});

it('a run with undecided rows names the steps and their counts', () => {
  const branch = (port: string, records: number) => ({ port, label: port, records });
  expect(
    undecidedSteps([
      { nodeId: 'file' },
      { nodeId: 'a', branches: [branch('unclassified', 3), branch('insufficient', 0)] },
      { nodeId: 'b', branches: [branch('class:l1', 1), branch('insufficient', 4)] },
      { nodeId: 'c', branches: [branch('undecided_keys', 3000)] },
    ]),
  ).toEqual([
    { nodeId: 'b', records: 4, unit: 'dòng' },
    { nodeId: 'c', records: 3000, unit: 'mã' },
  ]);
});
