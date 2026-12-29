import { describe, expect, it } from "vitest";

import type { StepConflict } from "./combine";
import { choicesOf, combineText, idOf, pickForRest, subjectName, withEarlier } from "./combine";
import { pickedFiles } from "./skippedFiles";
import { columnsAfter, tableSource } from "./tableFilter";
import type { Definition } from "./workflowEditor";

const conflict = (step: string, code: string, ...files: string[]): StepConflict => ({
  step,
  subject: "ORDER",
  key: [code],
  day: null,
  columns: [],
  files: files.map((sha256) => ({ fileName: `${sha256}.xlsx`, sha256, total: 1, rows: [] })),
});

describe("Gộp các tệp (CMB-003)", () => {
  it("uses a file for the orders it has and that have no choice yet", () => {
    const all = [conflict("hd", "HD1", "a", "b"), conflict("hd", "HD2", "a", "b"), conflict("bc", "HD1", "b", "c")];
    const picks = pickForRest(all, { [idOf(all[0]!)]: "b" }, "a");
    expect(choicesOf(all, picks)).toEqual({
      hd: [
        { subject: "ORDER", key: ["HD1"], sha256: "b" },
        { subject: "ORDER", key: ["HD2"], sha256: "a" },
      ],
    });
  });

  it("keeps the choices made when another order turns up", () => {
    const [one, two] = [conflict("hd", "HD1", "a", "b"), conflict("hd", "HD2", "a", "c")];
    const picks = { [idOf(one!)]: "a" };
    expect(withEarlier([one!], [two!], picks)).toEqual({ conflicts: [one, two], picks });
    // The file picked is not one of its files now.
    const changed = conflict("hd", "HD1", "x", "b");
    expect(withEarlier([one!], [changed], picks)).toEqual({ conflicts: [changed], picks: {} });
  });

  it("names orders and reports, and always gives the three numbers", () => {
    expect(subjectName("REPORT", ["Quận 1", "2026-12-03"])).toBe("Báo cáo ngày 03/12/2026 · Chi nhánh Quận 1");
    expect(subjectName("REPORT", ["", "2026-12-03"])).toBe("Báo cáo ngày 03/12/2026");
    const none = { files: 3, left_out: 0, identical: 0, chosen: [], keyless: 0, undated: 0, extra: [] };
    expect(combineText(none)).toEqual(["Đọc 3 tệp · Bỏ 0 đơn trùng · 0 đơn trùng chưa xử lý"]);
    expect(combineText({ ...none, left_out: 1 })[0]).toBe("Đọc 3/4 tệp · Bỏ 0 đơn trùng · 0 đơn trùng chưa xử lý");
    const some = { ...none, keyless: 2, chosen: [{ subject: "ORDER" as const, key: ["HD1"], file_name: "b.xlsx" }], extra: [{ label: "Ghi chú", files: ["c.xlsx"] }] };
    expect(combineText(some).slice(1)).toEqual(["HD1: bạn chọn b.xlsx", "2 dòng trống mã đơn, chưa xét trùng được.", "Thêm cột: Ghi chú (có ở c.xlsx)."]);
  });

  it("reads every file whatever its name, but those unticked or without the text", () => {
    const file = (name: string) => ({ path: `x/${name}`, name, date: null, days: null });
    const all = ["HD.xlsx", "HD 2.xlsx", "TH.xlsx"].map(file);
    const { read, leftOut } = pickedFiles(all, { name: "hd", off: ["x/HD.xlsx"] });
    expect(read.map((f) => f.name)).toEqual(["HD 2.xlsx"]);
    expect(leftOut.files).toEqual([
      { path: "x/HD.xlsx", reason: "UNTICKED" },
      { path: "x/TH.xlsx", reason: "NAME_FILTER" },
    ]);
  });

  it("gives later steps the added columns, and the table they name", () => {
    const node = (id: string, type: string, params = {}) => ({ id, type, params });
    const edge = (from: string, port: string, to: string, input: string) => ({ from: { node: from, port }, to: { node: to, port: input } });
    const definition = {
      schema_version: 1,
      name: "x",
      nodes: [node("f", "source.files", { schema: "bc" }), node("all", "table.combine"), node("a", "table.filter", { table: "totals" }), node("b", "check.criteria")],
      edges: [edge("f", "files", "all", "files"), edge("all", "table", "a", "table"), edge("all", "duplicates", "b", "table")],
    } as unknown as Definition;
    const kept = tableSource(definition, "a", "table")!;
    expect([kept.source.id, kept.tableKey]).toEqual(["f", "totals"]);
    const code = { key: "code", label: "Mã", type: "CODE" as const, required: true };
    expect(columnsAfter([code], kept.steps, []).map((c) => c.key)).toEqual(["code", "ten_tep", "ngay_giao_dich"]);
    const left = tableSource(definition, "b", "table")!;
    expect(left.tableKey).toBeUndefined();
    expect(columnsAfter([code], left.steps, []).map((c) => c.key)).toEqual(["code", "ten_tep", "ngay_giao_dich", "ly_do", "giu_o_tep", "cot_khac"]);
  });
});
