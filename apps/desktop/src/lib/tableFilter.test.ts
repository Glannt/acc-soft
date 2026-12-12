import { describe, expect, it } from "vitest";

import { columnsAfter, filterParams, parseValues, previewGroup, tableSource, textList } from "./tableFilter";
import { groupParams, groupProblems, groupedColumns, groupedOnKeys, hows } from "./tableGroup";
import type { SchemaColumn } from "../types";
import type { Definition } from "./workflowEditor";

const node = (id: string, type: string, params: Record<string, unknown> = {}) => ({ id, type, params });
const edge = (from: string, to: string, port = "table") => ({ from: { node: from, port: "table" }, to: { node: to, port } });

describe("tableSource", () => {
  const definition: Definition = {
    schema_version: 1,
    name: "x",
    nodes: [
      node("file", "source.excel", { schema: "hdct" }),
      node("f1", "table.filter", { columns: ["a", "b", "c"] }),
      node("f2", "table.filter", { columns: ["b", "c", "d"] }),
      node("chk", "check.criteria"),
    ],
    edges: [edge("file", "f1"), edge("f1", "f2"), edge("f2", "chk")],
  };

  it("follows filters back to the file and lists them from the file on", () => {
    const [file, f1, f2] = definition.nodes;
    expect(tableSource(definition, "chk", "table")).toEqual({ source: file, steps: [f1, f2] });
    expect(tableSource(definition, "f1", "table")).toEqual({ source: file, steps: [] });
  });

  it("gives the columns every filter keeps", () => {
    const cols = ["a", "b", "c", "d"].map((key): SchemaColumn => ({ key, type: "TEXT", required: false }));
    const steps = tableSource(definition, "chk", "table")?.steps ?? [];
    expect(columnsAfter(cols, steps).map((c) => c.key)).toEqual(["b", "c"]);
  });

  it("is null when nothing or something else is connected, or on a loop", () => {
    expect(tableSource(definition, "file", "table")).toBeNull();
    const loop: Definition = { ...definition, edges: [edge("f1", "f2"), edge("f2", "f1")] };
    expect(tableSource(loop, "f1", "table")).toBeNull();
  });
});

describe("filter parameters", () => {
  it("reads values one per line or by commas, without blanks or repeats", () => {
    expect(parseValues(" Hóa đơn \n\nTrả hàng, Hóa đơn ")).toEqual(["Hóa đơn", "Trả hàng"]);
  });

  it("keeps the row filter only with a column and a value", () => {
    expect(filterParams(["a"], "loai", ["Hóa đơn"])).toEqual({ columns: ["a"], row_column: "loai", row_values: ["Hóa đơn"] });
    expect(filterParams(["a"], "loai", [])).toEqual({ columns: ["a"] });
    expect(filterParams(["a"], "", ["x"])).toEqual({ columns: ["a"] });
  });

  it("reads only strings from a list parameter", () => {
    expect(textList(["a", 1, null, "b"])).toEqual(["a", "b"]);
    expect(textList("a")).toEqual([]);
  });
});

describe("groupedOnKeys", () => {
  const group = (by: string[]) => node("g", "table.group", { group_by: by, once: ["tong"] });
  it("is the grouping columns when they are among the keys", () => {
    expect(groupedOnKeys([group(["ma"])], ["ma"])).toEqual(["ma"]);
    expect(groupedOnKeys([group(["ma"]), node("f", "table.filter")], ["ma", "ngay"])).toEqual(["ma"]);
  });
  it("is undefined with no group step or when grouped on another column", () => {
    expect(groupedOnKeys([], ["ma"])).toBeUndefined();
    expect(groupedOnKeys([group(["khach"])], ["ma"])).toBeUndefined();
    expect(groupedOnKeys([group(["ma", "khach"])], ["ma"])).toBeUndefined();
  });
});

describe("Gom nhóm (CR-027)", () => {
  const cols: SchemaColumn[] = [
    { key: "ma", type: "CODE", required: false },
    { key: "ten", type: "TEXT", required: false },
    { key: "tien", type: "MONEY", required: false },
    { key: "tong", type: "MONEY", required: false },
    { key: "pct", type: "PERCENT", required: false },
  ];
  const params = groupParams({ ma: "by", ten: "join", tien: "sum", tong: "once", pct: "drop" }, cols.map((c) => c.key));

  it("writes only the lists in use, in column order", () => {
    expect(params).toEqual({ group_by: ["ma"], once: ["tong"], sum: ["tien"], join: ["ten"] });
    expect(groupParams({ ma: "by" }, ["ma"])).toEqual({ group_by: ["ma"] });
  });

  it("gives the grouped columns like the core: chosen ones, a joined one as text", () => {
    const grouped = groupedColumns(cols, params as never);
    expect(grouped.map((c) => `${c.key}:${c.type}`)).toEqual(["ma:CODE", "ten:TEXT", "tien:MONEY", "tong:MONEY"]);
  });

  it("offers a sum only for money and quantities, joining only for text", () => {
    expect(hows("MONEY")).toEqual(["drop", "by", "once", "sum"]);
    expect(hows("TEXT")).toEqual(["drop", "by", "once", "join"]);
    expect(hows("PERCENT")).toEqual(["drop", "by", "once"]);
  });

  it("says what blocks the step", () => {
    expect(groupProblems({ group_by: [] })).toEqual(["Chọn 1–3 cột “Nhóm theo”.", "Chọn ít nhất một cột để lấy."]);
    expect(groupProblems(params as never)).toEqual([]);
  });

  it("a preview applies the one grouping between the file and the step", () => {
    const g = { id: "g", type: "table.group", params };
    expect(previewGroup([g])).toEqual({ ...params });
    expect(previewGroup([g, { ...g, id: "g2" }])).toBeUndefined();
  });
});
