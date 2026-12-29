import { describe, expect, it } from "vitest";

import { columnsAfter, fileTableColumns, filterParams, parseValues, previewGroup, tableSource, textList } from "./tableFilter";
import { choiceOf, groupOf, groupParams, groupProblems, groupedColumns, groupedOnKeys, hows, splitDraft, splitParam, splitProblems } from "./tableGroup";
import type { ColumnChoice, GroupHow } from "./tableGroup";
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
    expect(columnsAfter(cols, steps, []).map((c) => c.key)).toEqual(["b", "c"]);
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
    expect(filterParams(["a"], "", [], "ngay")).toEqual({ columns: ["a"], range_column: "ngay" });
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

describe("Gom dòng (CR-027)", () => {
  const pick = (how: GroupHow, part: Partial<ColumnChoice> = {}): ColumnChoice => ({ how, min: false, max: false, unit: "time", ...part });
  const cols: SchemaColumn[] = [
    { key: "ma", type: "CODE", required: false },
    { key: "ten", type: "TEXT", required: false },
    { key: "tien", type: "MONEY", required: false },
    { key: "tong", type: "MONEY", required: false },
    { key: "pct", type: "PERCENT", required: false },
  ];
  const params = groupParams({ ma: pick("by"), ten: pick("join"), tien: pick("sum"), tong: pick("once"), pct: pick("drop") }, cols.map((c) => c.key));

  it("writes only the lists in use, in column order", () => {
    expect(params).toEqual({ group_by: ["ma"], once: ["tong"], sum: ["tien"], join: ["ten"] });
    expect(groupParams({ ma: pick("by") }, ["ma"])).toEqual({ group_by: ["ma"] });
  });

  it("gives the grouped columns like the core: chosen ones, a joined one as text", () => {
    const grouped = groupedColumns(cols, params as never);
    expect(grouped.map((c) => `${c.key}:${c.type}`)).toEqual(["ma:CODE", "ten:TEXT", "tien:MONEY", "tong:MONEY"]);
  });

  it("CR-046: names what it adds as the core does, and reads its own parameters back", () => {
    const dated: SchemaColumn[] = [...cols, { key: "gio", label: "Thời gian", type: "DATE_TIME", required: false }];
    const choice = { ma: pick("drop"), tien: pick("sum", { max: true }), tong: pick("drop", { min: true }), gio: pick("by", { unit: "month", min: true }) };
    const made = groupParams(choice, dated.map((c) => c.key), true);
    expect(made).toEqual({ group_by: ["gio"], sum: ["tien"], min: ["tong"], max: ["tien"], by_month: ["gio"], count: "lines" });
    expect(groupedColumns(dated, groupOf(made)).map((c) => `${c.key}:${c.type}:${c.label ?? ""}`)).toEqual([
      "tien:MONEY:",
      "tien_max:MONEY:tien (lớn nhất)",
      "tong_min:MONEY:tong (nhỏ nhất)",
      "gio:TEXT:Thời gian",
      "row_count:QUANTITY:Số dòng",
    ]);
    expect(choiceOf(groupOf(made), "gio")).toEqual(pick("by", { unit: "month" }));
    expect(groupProblems({ group_by: ["ma"], count: "lines" })).toEqual([]);
  });

  it("CR-046 \"Tách thành cột\": columns known before a run; saved ones keep their id", () => {
    const draft = { column: "ten", values: "TM\n ck \n\nTM\nChuyển khoản, QR", how: "sum" as const, measure: "tien" };
    const split = splitParam(draft, undefined);
    expect(split).toEqual({
      column: "ten",
      values: [{ id: "tm", value: "TM" }, { id: "ck", value: "ck" }, { id: "chuyen_khoan_qr", value: "Chuyển khoản, QR" }],
      how: "sum",
      measure: "tien",
    });
    expect(groupedColumns(cols, groupOf({ group_by: ["ma"], split })).map((c) => `${c.key}:${c.type}:${c.label ?? ""}`)).toEqual([
      "ma:CODE:",
      "split_tm:MONEY:TM",
      "split_ck:MONEY:ck",
      "split_chuyen_khoan_qr:MONEY:Chuyển khoản, QR",
      "split_other:MONEY:Ngoài danh sách",
    ]);
    // Moved, added and rewritten in place: the steps after still find their column.
    const ids = (values: string) => splitParam({ ...draft, values }, split).values.map((v) => v.id);
    expect(ids("CK\nVí\nTM\nQR")).toEqual(["ck", "vi", "tm", "qr"]);
    expect(ids("Tiền mặt\nck\nChuyển khoản, QR")).toEqual(["tm", "ck", "chuyen_khoan_qr"]);
    // "Other" is the id of the column for the rest.
    expect(ids("Other")).toEqual(["other_2"]);
    expect(splitDraft(split).values).toBe("TM\nck\nChuyển khoản, QR");
    expect(splitProblems({ ...draft, column: "", measure: "", values: "Ngoài danh sách" })).toHaveLength(3);
    expect(splitProblems(draft)).toEqual([]);
  });

  it("offers a sum only for money and quantities, joining only for text", () => {
    expect(hows("MONEY")).toEqual(["drop", "by", "once", "sum"]);
    expect(hows("TEXT")).toEqual(["drop", "by", "once", "join"]);
    expect(hows("PERCENT")).toEqual(["drop", "by", "once"]);
  });

  it("says what blocks the step", () => {
    expect(groupProblems({ group_by: [] })).toEqual(["Chọn 1–5 cột “Nhóm theo”.", "Chọn ít nhất một cột để lấy, hoặc đếm số dòng."]);
    expect(groupProblems(params as never)).toEqual([]);
  });

  it("a preview applies the one grouping between the file and the step", () => {
    const g = { id: "g", type: "table.group", params };
    expect(previewGroup([g])).toEqual(groupOf(params));
    expect(previewGroup([g, { ...g, id: "g2" }])).toBeUndefined();
  });
});

describe("CR-038: the file table a step reads", () => {
  const col = (key: string): SchemaColumn => ({ key, type: "MONEY", required: false });
  const definition: Definition = {
    schema_version: 1,
    name: "x",
    nodes: [
      node("file", "source.excel", { schema: "eod" }),
      node("f1", "table.filter", { columns: ["paid_amount"], table: "payment_totals" }),
      node("tot", "table.totals", { left_table: "section_totals" }),
      node("chk", "check.criteria"),
    ],
    edges: [edge("file", "f1"), edge("f1", "chk"), edge("file", "tot", "left")],
  };

  it("is the table named by the first step after the file", () => {
    expect(tableSource(definition, "chk", "table")?.tableKey).toBe("payment_totals");
    expect(tableSource(definition, "tot", "left")?.tableKey).toBe("section_totals");
    expect(tableSource(definition, "f1", "table")?.tableKey).toBe("payment_totals");
  });

  it("gives that table's columns; none named is Chứng từ; one not in use has none", () => {
    const schema = {
      definition: { columns: [] },
      tables: [
        { key: "documents", columns: [col("document_code")] },
        { key: "payment_totals", columns: [col("payment_method")] },
      ],
    };
    expect(fileTableColumns(schema).map((c) => c.key)).toEqual(["document_code"]);
    expect(fileTableColumns(schema, "payment_totals").map((c) => c.key)).toEqual(["payment_method"]);
    expect(fileTableColumns(schema, "gone")).toEqual([]);
    expect(fileTableColumns({ definition: { columns: [col("a")] } }).map((c) => c.key)).toEqual(["a"]);
    // "Chứng từ" turned off: no name does not fall to the next table.
    expect(fileTableColumns({ definition: { columns: [] }, tables: [schema.tables[1]] })).toEqual([]);
  });
});
