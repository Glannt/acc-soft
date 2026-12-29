import { describe, expect, it } from "vitest";
import type { WorkflowEdge, WorkflowNode } from "../types";
import { rangeColumn, rangeReady, rangeText, rangeTitles } from "./dayRange";

describe("day range", () => {
  it("is ready with both days in order, one day included", () => {
    expect(rangeReady({ from: "2026-12-01", to: "2026-12-01" })).toBe(true);
    expect(rangeReady({ from: "2026-12-02", to: "2026-12-01" })).toBe(false);
    expect(rangeReady({ from: "2026-12-02" })).toBe(false);
    expect(rangeReady(undefined)).toBe(false);
  });

  it("is of a filter step only", () => {
    expect(rangeColumn("table.filter", { range_column: "time" })).toBe("time");
    expect(rangeColumn("table.filter", {})).toBe("");
    expect(rangeColumn("table.group", { range_column: "time" })).toBe("");
  });

  it("names each step by its files, numbered when alike", () => {
    const node = (id: string, kind: string, params = {}) => ({ id, kind, label: kind, params }) as unknown as WorkflowNode;
    const edge = (fromNode: string, toNode: string) => ({ fromNode, toNode }) as WorkflowEdge;
    const ranged = { range_column: "time" };
    const nodes = [node("hd", "source.excel"), node("th", "source.excel"), node("a", "table.filter", ranged), node("b", "table.filter", ranged), node("c", "table.filter", ranged)];
    const edges = [edge("hd", "a"), edge("th", "b"), edge("th", "c")];
    const names = { hd: "Hóa đơn", th: "Trả hàng" } as Record<string, string>;
    expect(rangeTitles(nodes, edges, (n) => names[n.id]!)).toEqual({
      a: "Lọc dòng · Hóa đơn",
      b: "Lọc dòng · Trả hàng (1)",
      c: "Lọc dòng · Trả hàng (2)",
    });
  });

  it("tells what is left out and a range wider than the data", () => {
    const all = { from: "2026-12-01", to: "2026-12-31", kept: 5, outside: 0, undated: 0, first: "2026-12-01", last: "2026-12-31" };
    expect(rangeText(all)).toEqual(["01/12/2026 – 31/12/2026"]);
    expect(rangeText({ ...all, kept: 0, outside: 3 })[1]).toBe("Không có dòng nào trong khoảng ngày này.");
    expect(rangeText({ ...all, outside: 3, undated: 2, last: "2026-12-30" })).toEqual([
      "01/12/2026 – 31/12/2026",
      "3 dòng ngoài khoảng ngày.",
      "2 dòng trống hoặc sai ngày, chưa được xét.",
      "Khoảng ngày rộng hơn dữ liệu của tệp (tới 30/12/2026).",
    ]);
  });
});
