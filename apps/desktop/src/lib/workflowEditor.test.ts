import { describe, expect, it } from "vitest";

import { catalog } from "../mockWorkflowEdit";
import { portLabel } from "./plainWorkflow";
import {
  addNode,
  compatibleTargets,
  connect,
  definitionFromGraph,
  diffDefinitions,
  dropTarget,
  dropWire,
  outputsOf,
  repairWires,
  freeId,
  isEmptyDiff,
  moveNode,
  removeEdge,
  removeNode,
  renameNode,
  sameDefinition,
  setParam,
  specOf,
} from "./workflowEditor";
import type { Definition } from "./workflowEditor";
import type { WorkflowGraph } from "../types";

const base = (): Definition => ({
  schema_version: 1,
  name: "Thử",
  nodes: [
    { id: "start", type: "trigger.manual", params: {}, position: { x: 0, y: 0 } },
    { id: "invoices", type: "source.excel", params: { schema: "hdct" }, position: { x: 200, y: 0 } },
    { id: "daily", type: "source.excel", params: { schema: "bc" }, position: { x: 200, y: 100 } },
    { id: "merge", type: "flow.merge_findings", params: {}, position: { x: 600, y: 0 } },
    { id: "save", type: "output.store_run", params: {} },
  ],
  edges: [
    { from: { node: "start", port: "start" }, to: { node: "invoices", port: "start" } },
    { from: { node: "merge", port: "findings" }, to: { node: "save", port: "findings" } },
  ],
});

const spec = (kind: string) => {
  const found = specOf(catalog, kind);
  if (!found) {
    throw new Error(kind);
  }
  return found;
};

describe("definitionFromGraph", () => {
  it("turns a diagram back into the stored definition", () => {
    const graph: WorkflowGraph = {
      key: "k",
      name: "N",
      description: null,
      version: { version: 1, status: "ACTIVE", origin: "BUILTIN", sha256: "", note: null, createdAt: "" },
      nodes: [
        { id: "a", kind: "trigger.manual", label: "", description: "", isRule: false, params: {}, x: 1, y: 2 },
        { id: "b", kind: "source.ledger", label: "", description: "", isRule: false, params: { file: "daily_report" }, x: null, y: null },
      ],
      edges: [{ fromNode: "a", fromPort: "start", toNode: "b", toPort: "start", dataLabel: "Tín hiệu" }],
    };
    expect(definitionFromGraph(graph, 1)).toEqual({
      schema_version: 1,
      name: "N",
      nodes: [
        { id: "a", type: "trigger.manual", params: {}, position: { x: 1, y: 2 } },
        { id: "b", type: "source.ledger", params: { file: "daily_report" } },
      ],
      edges: [{ from: { node: "a", port: "start" }, to: { node: "b", port: "start" } }],
    });
  });
});

describe("editing steps", () => {
  it("adds a step with a free id, a snapped position and required choices filled", () => {
    const first = addNode(base(), spec("source.excel"), { x: 13, y: 27 });
    expect(first.id).toBe("excel");
    const added = first.definition.nodes.find((n) => n.id === "excel");
    expect(added?.position).toEqual({ x: 10, y: 30 });
    // A text parameter is left for the user; only choices get a first value.
    expect(added?.params).toEqual({});
    expect(addNode(first.definition, spec("source.excel"), { x: 0, y: 0 }).id).toBe("excel_2");
    expect(freeId(base(), "output.store_run")).toBe("store_run");
  });

  it("moves, removes with its connections, and renames with its connections", () => {
    expect(moveNode(base(), "save", 104, 96).nodes.find((n) => n.id === "save")?.position).toEqual({ x: 100, y: 100 });

    const removed = removeNode(base(), "merge");
    expect(removed.nodes.some((n) => n.id === "merge")).toBe(false);
    expect(removed.edges).toHaveLength(1);

    const renamed = renameNode(base(), "merge", "gop");
    expect(renamed?.edges[1]).toEqual({ from: { node: "gop", port: "findings" }, to: { node: "save", port: "findings" } });
    expect(renameNode(base(), "merge", "save")).toBeNull();
    expect(renameNode(base(), "merge", "Gộp")).toBeNull();
  });

  it("sets and clears parameters", () => {
    const set = setParam(base(), "merge", "x", 3);
    expect(set.nodes.find((n) => n.id === "merge")?.params).toEqual({ x: 3 });
    expect(setParam(set, "merge", "x", undefined).nodes.find((n) => n.id === "merge")?.params).toEqual({});
  });
});

describe("connections", () => {
  it("replaces the connection of a single input and keeps several on a collecting input", () => {
    let def = addNode(base(), spec("check.criteria"), { x: 400, y: 0 }).definition;
    def = connect(def, catalog, { node: "criteria", port: "findings" }, { node: "save", port: "findings" });
    const intoSave = def.edges.filter((e) => e.to.node === "save");
    expect(intoSave).toEqual([{ from: { node: "criteria", port: "findings" }, to: { node: "save", port: "findings" } }]);

    def = connect(def, catalog, { node: "criteria", port: "findings" }, { node: "merge", port: "findings" });
    def = connect(def, catalog, { node: "invoices", port: "table" }, { node: "criteria", port: "table" });
    const again = connect(def, catalog, { node: "criteria", port: "findings" }, { node: "merge", port: "findings" });
    expect(again).toBe(def);
    expect(removeEdge(def, 0).edges).toHaveLength(def.edges.length - 1);
  });

  it("offers only inputs of the same data type", () => {
    const def = addNode(base(), spec("reconcile.tables"), { x: 400, y: 0 }).definition;
    const fromFile = compatibleTargets(def, catalog, { node: "invoices", port: "table" }).map((t) => `${t.node}.${t.port}`);
    expect(fromFile).toEqual(["tables.left", "tables.right"]);
    const fromFindings = compatibleTargets(def, catalog, { node: "merge", port: "findings" }).map((t) => `${t.node}.${t.port}`);
    expect(fromFindings).not.toContain("tables.left");
  });
});

describe("dropTarget (CR-019)", () => {
  it("connects a wire dropped on a step to its first free input of the right type", () => {
    let def = addNode(base(), spec("reconcile.tables"), { x: 400, y: 0 }).definition;
    expect(dropTarget(def, catalog, { node: "invoices", port: "table" }, "tables")).toEqual({ node: "tables", port: "left" });
    def = connect(def, catalog, { node: "invoices", port: "table" }, { node: "tables", port: "left" });
    expect(dropTarget(def, catalog, { node: "daily", port: "table" }, "tables")).toEqual({ node: "tables", port: "right" });
    // Nothing of that type on the step.
    expect(dropTarget(def, catalog, { node: "merge", port: "findings" }, "tables")).toBeNull();
  });
});

describe("dropWire", () => {
  it("takes the step's other output when the one the wire starts from does not fit", () => {
    const def = addNode(base(), spec("reconcile.tables"), { x: 400, y: 0 }).definition;
    // From the table dot onto "Gộp kết quả": the findings output connects.
    expect(dropWire(def, catalog, { node: "tables", port: "table" }, "merge")).toEqual({
      from: { node: "tables", port: "findings" },
      to: { node: "merge", port: "findings" },
    });
    expect(dropWire(def, catalog, { node: "tables", port: "table" }, "merge", "findings")?.from.port).toBe("findings");
    // Nothing of either type on a file step.
    expect(dropWire(def, catalog, { node: "tables", port: "table" }, "invoices")).toBeNull();
  });

  it("never draws a wire that cannot carry the data, and an old one moves to the output that fits", () => {
    const def = addNode(base(), spec("reconcile.tables"), { x: 400, y: 0 }).definition;
    const wrong = { from: { node: "tables", port: "table" }, to: { node: "merge", port: "findings" } };
    expect(connect(def, catalog, wrong.from, wrong.to)).toBe(def);
    const old = { ...def, edges: [...def.edges, wrong] };
    expect(repairWires(old, catalog).edges.at(-1)).toEqual({ ...wrong, from: { node: "tables", port: "findings" } });
    expect(repairWires(def, catalog)).toBe(def);
  });
});

describe("diffDefinitions", () => {
  it("lists added, removed and changed steps and connections", () => {
    const before = base();
    let after = removeNode(base(), "daily");
    after = setParam(after, "invoices", "schema", "bc");
    after = moveNode(after, "merge", 700, 0);
    after = addNode(after, spec("check.criteria"), { x: 0, y: 300 }).definition;
    after = connect(after, catalog, { node: "invoices", port: "table" }, { node: "criteria", port: "table" });
    after = { ...after, name: "Mới" };

    const diff = diffDefinitions(before, after);
    expect(diff.nameChanged).toBe(true);
    expect(diff.added).toEqual(["criteria"]);
    expect(diff.removed).toEqual(["daily"]);
    expect(diff.changed).toEqual([
      { id: "invoices", fields: ["params"] },
      { id: "merge", fields: ["position"] },
    ]);
    expect(diff.edgesAdded).toHaveLength(1);
    expect(diff.edgesRemoved).toHaveLength(0);
  });

  it("ignores parameter key order", () => {
    const a = setParam(setParam(base(), "merge", "a", 1), "merge", "b", 2);
    const b = setParam(setParam(base(), "merge", "b", 2), "merge", "a", 1);
    expect(isEmptyDiff(diffDefinitions(a, b))).toBe(true);
    expect(sameDefinition(a, b)).toBe(true);
    expect(sameDefinition(a, base())).toBe(false);
  });
});


describe("WF-104: cổng Kết quả của bước Đối soát", () => {
  it("is offered by the preview catalog", () => {
    expect(specOf(catalog, "reconcile.tables")?.outputs.map((p) => p.name)).toEqual(["table", "findings"]);
  });
});

describe("CR-044 §5.1: outputs worked out from a step's parameters", () => {
  const classes = [
    { id: "k1", name: "Loại một" },
    { id: "k2", name: "Loại hai" },
  ];
  const branched = () => {
    let def = addNode(base(), spec("table.classify"), { x: 400, y: 0 }).definition;
    def = setParam(def, "classify", "classes", classes);
    def = addNode(def, spec("reconcile.tables"), { x: 700, y: 0 }).definition;
    return connect(def, catalog, { node: "classify", port: "class:k1" }, { node: "tables", port: "left" });
  };
  const step = (def: Definition) => def.nodes.find((n) => n.id === "classify")!;

  it("gives one output per class in the user's order, then the fixed ones", () => {
    const shown = outputsOf(catalog, step(branched())).map((p) => [p.name, portLabel(step(branched()), p.name, catalog)]);
    expect(shown).toEqual([
      ["class:k1", "Loại một"],
      ["class:k2", "Loại hai"],
      ["unclassified", "Chưa phân loại"],
      ["insufficient", "Chưa đủ dữ liệu"],
      ["all", "Tất cả"],
    ]);
    expect(outputsOf(catalog, { type: "table.classify", params: { classes: "x" } })).toHaveLength(3);
  });

  it("keeps the wire of a class that is renamed or moved", () => {
    const def = setParam(branched(), "classify", "classes", [classes[1], { id: "k1", name: "Tên khác" }]);
    expect(repairWires(def, catalog)).toBe(def);
    expect(portLabel(step(def), def.edges.at(-1)!.from.port, catalog)).toBe("Tên khác");
  });

  it("never moves the wire of a class that is gone to another class", () => {
    const def = setParam(branched(), "classify", "classes", [classes[1]]);
    expect(repairWires(def, catalog)).toBe(def);
    expect(dropWire(def, catalog, { node: "classify", port: "class:k1" }, "tables")).toBeNull();
  });
});
