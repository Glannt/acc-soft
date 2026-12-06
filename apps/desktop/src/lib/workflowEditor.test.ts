import { describe, expect, it } from "vitest";

import { catalog } from "../mockWorkflowEdit";
import {
  addNode,
  columnFileOf,
  compatibleTargets,
  completedCompare,
  connect,
  definitionFromGraph,
  diffDefinitions,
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
    { id: "invoices", type: "source.ledger", params: { file: "invoice_detail" }, position: { x: 200, y: 0 } },
    { id: "daily", type: "source.ledger", params: { file: "daily_report" }, position: { x: 200, y: 100 } },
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
    const first = addNode(base(), spec("source.ledger"), { x: 13, y: 27 });
    expect(first.id).toBe("ledger");
    const added = first.definition.nodes.find((n) => n.id === "ledger");
    expect(added?.position).toEqual({ x: 10, y: 30 });
    expect(added?.params).toEqual({ file: "daily_report" });
    expect(addNode(first.definition, spec("source.ledger"), { x: 0, y: 0 }).id).toBe("ledger_2");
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
    let def = addNode(base(), spec("rule.dg01_stacked_discount"), { x: 400, y: 0 }).definition;
    def = connect(def, catalog, { node: "dg01_stacked_discount", port: "findings" }, { node: "save", port: "findings" });
    const intoSave = def.edges.filter((e) => e.to.node === "save");
    expect(intoSave).toEqual([{ from: { node: "dg01_stacked_discount", port: "findings" }, to: { node: "save", port: "findings" } }]);

    def = connect(def, catalog, { node: "dg01_stacked_discount", port: "findings" }, { node: "merge", port: "findings" });
    def = connect(def, catalog, { node: "invoices", port: "data" }, { node: "dg01_stacked_discount", port: "invoices" });
    const again = connect(def, catalog, { node: "dg01_stacked_discount", port: "findings" }, { node: "merge", port: "findings" });
    expect(again).toBe(def);
    expect(removeEdge(def, 0).edges).toHaveLength(def.edges.length - 1);
  });

  it("offers only inputs of the same data type", () => {
    const def = addNode(base(), spec("rule.bc_reconcile"), { x: 400, y: 0 }).definition;
    const fromInvoices = compatibleTargets(def, catalog, { node: "invoices", port: "data" }).map((t) => `${t.node}.${t.port}`);
    expect(fromInvoices).toEqual(["bc_reconcile.invoices"]);
    const fromDaily = compatibleTargets(def, catalog, { node: "daily", port: "data" }).map((t) => `${t.node}.${t.port}`);
    expect(fromDaily).toEqual(["bc_reconcile.daily"]);
  });
});

describe("diffDefinitions", () => {
  it("lists added, removed and changed steps and connections", () => {
    const before = base();
    let after = removeNode(base(), "daily");
    after = setParam(after, "invoices", "file", "daily_report");
    after = moveNode(after, "merge", 700, 0);
    after = addNode(after, spec("flow.if_findings"), { x: 0, y: 300 }).definition;
    after = connect(after, catalog, { node: "merge", port: "findings" }, { node: "if_findings", port: "findings" });
    after = { ...after, name: "Mới" };

    const diff = diffDefinitions(before, after);
    expect(diff.nameChanged).toBe(true);
    expect(diff.added).toEqual(["if_findings"]);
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

describe("opening the reconcile configuration", () => {
  it("names the compare step once its last input is connected", () => {
    const { definition: withStep, id } = addNode(base(), spec("rule.bc_reconcile"), { x: 400, y: 0 });
    const one = connect(withStep, catalog, { node: "daily", port: "data" }, { node: id, port: "daily" });
    expect(completedCompare(withStep, one, catalog)).toBeNull();
    const both = connect(one, catalog, { node: "invoices", port: "data" }, { node: id, port: "invoices" });
    expect(completedCompare(one, both, catalog)).toBe(id);
    // Already complete before: moving it or reconnecting does not reopen.
    expect(completedCompare(both, moveNode(both, id, 10, 10), catalog)).toBeNull();
  });

  it("knows which steps have file columns", () => {
    expect(columnFileOf({ type: "source.return_detail", params: {} })).toBe("return_detail");
    expect(columnFileOf({ type: "import.map_columns", params: { file: "daily_report" } })).toBe("daily_report");
    expect(columnFileOf({ type: "import.map_columns", params: {} })).toBeNull();
    expect(columnFileOf({ type: "rule.bc_reconcile", params: {} })).toBeNull();
  });
});
