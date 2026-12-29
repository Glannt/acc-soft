import { describe, expect, it } from "vitest";

import { stepsNaming } from "./classify";
import { cardOf, cardParts, headColumns, linkDraft, linkParams, linkProblems, newLink, sameLeft, toggleColumn } from "./tableLink";
import { LINK_KIND, columnsAfter, tableSource } from "./tableFilter";
import { groupedOnKeys } from "./tableGroup";
import type { DefinitionVersion, SchemaColumn, SourceRecord, SourceSchemaDefinition } from "../types";
import type { Definition } from "./workflowEditor";

const col = (key: string, type: SchemaColumn["type"], label = key): SchemaColumn => ({ key, type, label, required: false });
const A = [col("code", "CODE", "Mã"), col("who", "TEXT", "Khách"), col("at", "DATE_TIME", "Giờ")];
const B = [col("code", "CODE", "Mã"), col("money", "MONEY", "Tiền"), col("at", "DATE_TIME", "Giờ")];

const node = (id: string, type: string, params: Record<string, unknown> = {}) => ({ id, type, params });
const edge = (from: string, to: string, port = "table") => ({ from: { node: from, port: "table" }, to: { node: to, port } });
const schema = (key: string, columns: SchemaColumn[]) =>
  ({ key, version: 1, definition: { name: key, columns } }) as unknown as DefinitionVersion<SourceSchemaDefinition>;
const SCHEMAS = [schema("a", A), schema("b", B)];

const link = (id: string, columns: object[]) => ({
  link: { id, name: "Đơn mua", keys: [{ left: "code", right: "code" }], columns },
});
const take = (side: string, column: string, key = column, name = column) => ({ side, column, key, name });

const definition: Definition = {
  schema_version: 1,
  name: "x",
  nodes: [
    node("fa", "source.excel", { schema: "a" }),
    node("fb", "source.excel", { schema: "b" }),
    node("cls", "table.classify", { column: "loai", column_name: "Loại" }),
    node("l1", LINK_KIND, link("g1", [take("left", "code"), take("right", "money", "money", "Tiền đơn"), take("right", "loai", "g1_loai")])),
    node("l2", LINK_KIND, link("g2", [take("left", "g1_loai"), take("right", "at", "g2_at", "Giờ mới")])),
    node("chk", "check.criteria"),
  ],
  edges: [
    edge("fa", "l1", "left"),
    edge("fb", "cls"),
    edge("cls", "l1", "right"),
    edge("l1", "l2", "left"),
    edge("fb", "l2", "right"),
    edge("l2", "chk"),
  ],
};
const after = (id: string, port: string) => {
  const upstream = tableSource(definition, id, port)!;
  return columnsAfter(A, upstream.steps, SCHEMAS);
};

describe("columns after a Dò và ghép bảng step", () => {
  it("takes the chosen columns of both tables, with their types, and the three added ones", () => {
    expect(after("l2", "left").map((c) => [c.key, c.label, c.type])).toEqual([
      ["code", "code", "CODE"],
      ["money", "Tiền đơn", "MONEY"],
      ["g1_loai", "loai", "TEXT"],
      ["g1_result", "Đơn mua · Kết quả ghép", "TEXT"],
      ["g1_matches", "Đơn mua · Số dòng khớp", "QUANTITY"],
      ["g1_uses", "Đơn mua · Số lần dùng", "QUANTITY"],
    ]);
  });

  it("follows a link into a link", () => {
    expect(after("chk", "table").map((c) => c.key)).toEqual(["g1_loai", "g2_at", "g2_result", "g2_matches", "g2_uses"]);
  });

  it("ends on a loop through the right input", () => {
    const loop: Definition = { ...definition, edges: [edge("fa", "l1", "left"), edge("l1", "l2", "left"), edge("l2", "l1", "right"), edge("fb", "l2", "right")] };
    expect(tableSource(loop, "l2", "left")?.steps).toHaveLength(1);
  });

  it("is no longer one line per group", () => {
    const steps = [node("g", "table.group", { group_by: ["code"] })];
    expect(groupedOnKeys(steps, ["code"])).toEqual(["code"]);
    expect(groupedOnKeys([...steps, node("l", LINK_KIND)], ["code"])).toBeUndefined();
  });

  it("finds a later step that names a class, on the right input and under a new key", () => {
    const named: Definition = {
      ...definition,
      nodes: definition.nodes.map((n) => (n.id === "chk" ? node("chk", "table.filter", { row_column: "g1_loai", row_values: ["Giữ"] }) : n)),
    };
    expect(stepsNaming(named, "cls", "Giữ", () => []).map((n) => n.id)).toEqual(["chk"]);
  });
});

describe("the step's draft", () => {
  it("starts with every column; a key or name taken on the left gets the link's own", () => {
    const draft = newLink(definition, A, B);
    expect(draft.id).toBe("g3");
    expect(draft.columns.map((c) => [c.side, c.key, c.name])).toEqual([
      ["left", "code", "Mã"],
      ["left", "who", "Khách"],
      ["left", "at", "Giờ"],
      ["right", "g3_code", "Mã (bảng phải)"],
      ["right", "money", "Tiền"],
      ["right", "g3_at", "Giờ (bảng phải)"],
    ]);
    const without = toggleColumn(draft, "left", A[0]!, false);
    expect(without.columns.map((c) => c.key)).not.toContain("code");
    expect(toggleColumn(without, "left", A[0]!, true).columns.map((c) => c.key)).toContain("code");
  });

  const good = () => ({ ...newLink(definition, A, B), name: "Đơn", keys: [{ left: "code", right: "code" }] });

  it("says what is missing", () => {
    expect(linkProblems(good(), A, B)).toEqual([]);
    expect(linkProblems({ ...good(), name: " " }, A, B)).toEqual(["Đặt tên cho bảng được ghép vào."]);
    expect(linkProblems({ ...good(), keys: [{ left: "code", right: "" }] }, A, B)).toEqual(["Còn ô chọn cột trống."]);
    expect(linkProblems({ ...good(), keys: [{ left: "code", right: "money" }] }, A, B)).toEqual(["“Mã” và “Tiền” không so được với nhau."]);
    expect(linkProblems({ ...good(), conditions: [{ left: "code", op: "GT", right: "code" }] }, A, B)).toEqual([
      "“Mã” và “Mã” không so được với nhau.",
    ]);
    expect(linkProblems({ ...good(), time: { left: "at", right: "at", before: "5,5", after: "" } }, A, B)).toEqual([
      "Số phút phải là số nguyên từ 0 đến 527.040.",
    ]);
    const twice = good();
    twice.columns = twice.columns.map((c) => ({ ...c, name: c.key === "money" ? "mã" : c.name }));
    expect(linkProblems(twice, A, B)).toEqual(["Hai cột lấy ra cùng tên “mã”."]);
    // A column that is gone from the table must not stay unseen.
    expect(linkProblems(good(), A.slice(1), B)[0]).toContain("không còn cột “code”");
  });

  it("goes to the parameters and back; blank minutes are left out", () => {
    const draft = { ...good(), time: { left: "at", right: "at", before: "", after: "5" } };
    const params = linkParams({ left_table: "x" }, draft);
    expect(params.left_table).toBe("x");
    expect(params.link).toMatchObject({ time: { left: "at", right: "at", after_minutes: 5 } });
    expect(params.link).not.toHaveProperty("time.before_minutes");
    expect(params.link).not.toHaveProperty("conditions");
    expect(linkDraft(params)).toEqual(draft);
    expect(linkDraft({ link: "x" })).toBeNull();
  });
});

describe("Thẻ đơn", () => {
  const rec = (rows: SourceRecord["group_rows"], parts: number[]): SourceRecord => ({ row: rows![0]!, cells: {}, group_rows: rows, parts });
  const rows = [rec([2, 3, [1, 5], [1, 9]], [2, 1, 1]), rec([2, 3, [1, 5], [1, 12]], [2, 1, 1]), rec([4], [1, 0, 0])];

  it("puts every match of a left record on one card, each order once", () => {
    const same = sameLeft(rows, rows[1]!);
    expect(same).toHaveLength(2);
    expect(cardParts(same, ["Trả", "Gốc", "Mua"])).toEqual([
      { name: "Trả", orders: [[2, 3]] },
      { name: "Gốc", orders: [[[1, 5]]] },
      { name: "Mua", orders: [[[1, 9]], [[1, 12]]] },
    ]);
    expect(cardParts(sameLeft(rows, rows[2]!), ["Trả", "Gốc", "Mua"])[1]).toEqual({ name: "Gốc", orders: [] });
  });

  it("shows once what the user's Gom dòng steps take once, the rest per line", () => {
    const head = headColumns([{ kind: "table.group", params: { group_by: ["code"], once: ["at"], sum: ["money"] } }]);
    expect(cardOf([A[0]!, B[1]!, A[2]!], head, [])).toEqual({ head: [A[0], A[2]], line: [B[1]] });
    expect(cardOf([A[0]!, B[1]!, A[2]!], head, ["code", "money"])).toEqual({ head: [A[2]], line: [] });
  });
});
