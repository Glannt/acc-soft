// WF-090: named column groups in the Excel-file editor and as a criterion
// target in the check editor (CR-004 §4.5, D-5).
import { describe, expect, it } from "vitest";

import {
  GROUP_TESTS,
  criteriaProblems,
  emptyCriteriaDraft,
  fromCriteriaDefinition,
  newCriterion,
  pickTarget,
  targetOf,
  toCriteriaDefinition,
  usableGroups,
} from "./criteriaSet";
import type { CriteriaDraft } from "./criteriaSet";
import { blankColumn, draftProblems, emptyDraft, fromDefinition, newGroup, toDefinition } from "./sourceSchema";
import type { SchemaDraft } from "./sourceSchema";
import type { ColumnGroupDefinition, SchemaColumn } from "../types";

const invoice = (): SchemaDraft => ({
  ...emptyDraft(),
  key: "hdct",
  name: "Hóa đơn chi tiết",
  code: "HDCT",
  columns: [
    { ...blankColumn("A"), key: "invoice", label: "Mã hóa đơn", type: "CODE", groupKey: true },
    { ...blankColumn("B"), key: "discount_pct", label: "Giảm giá %", type: "PERCENT" },
    { ...blankColumn("C"), key: "discount", label: "Giảm giá", type: "MONEY" },
    { ...blankColumn("D"), key: "invoice_discount", label: "Giảm giá hóa đơn", type: "MONEY", groupValue: true },
  ],
});

const col = (key: string, type: SchemaColumn["type"], group_value = false): SchemaColumn => ({
  key,
  label: key,
  type,
  required: false,
  group_value,
});

const lines = [
  col("invoice", "CODE"),
  col("item", "TEXT"),
  col("discount", "MONEY"),
  col("discount_pct", "PERCENT"),
  col("invoice_discount", "MONEY", true),
];
const orders = [col("invoice", "CODE"), col("invoice_discount", "MONEY")];

const groups: ColumnGroupDefinition[] = [
  { name: "Giảm giá sản phẩm", columns: ["discount_pct", "discount"] },
  { name: "Giảm giá hóa đơn", columns: ["invoice_discount"] },
  { name: "Trộn", columns: ["discount", "invoice_discount"] },
];

describe("column groups in the file schema (WF-090)", () => {
  it("stores groups only when there are some, so old schemas keep their hash", () => {
    const draft = invoice();
    expect("column_groups" in toDefinition(draft)).toBe(false);
    const grouped = { ...draft, groups: [{ name: " Giảm giá sản phẩm ", columns: ["discount_pct", "discount"] }] };
    expect(draftProblems(grouped)).toEqual([]);
    const stored = toDefinition(grouped);
    expect(stored.column_groups).toEqual([{ name: "Giảm giá sản phẩm", columns: ["discount_pct", "discount"] }]);
    expect(toDefinition(fromDefinition("hdct", stored))).toEqual(stored);
    expect(fromDefinition("hdct", toDefinition(draft)).groups).toEqual([]);
  });

  it("names a new group with an unused name", () => {
    const draft = { ...invoice(), groups: [{ name: "nhóm  CỘT 1", columns: [] }] };
    expect(newGroup(draft).name).toBe("Nhóm cột 2");
  });

  it("explains what blocks saving", () => {
    const draft = invoice();
    draft.columns[2].include = false;
    draft.groups = [
      { name: "Giảm giá sản phẩm", columns: ["discount_pct", "discount"] },
      { name: "giảm giá  SẢN PHẨM", columns: ["discount_pct"] },
      { name: "invoice", columns: ["invoice"] },
      { name: " ", columns: [] },
    ];
    expect(draftProblems(draft)).toEqual([
      "Nhóm cột “Giảm giá sản phẩm”: cột discount không còn được dùng.",
      "Tên nhóm cột “giảm giá  SẢN PHẨM” bị trùng.",
      "Tên nhóm cột “invoice” trùng khóa của một cột.",
      "Có nhóm cột chưa đặt tên.",
      "Nhóm cột “” chưa có cột nào.",
    ]);
  });
});

describe("a column group as a criterion target (WF-090)", () => {
  it("offers only groups whose columns the table has, with only the two allowed tests", () => {
    expect(usableGroups(groups, lines).map((g) => g.name)).toEqual(["Giảm giá sản phẩm", "Giảm giá hóa đơn", "Trộn"]);
    // The order table has no line columns: a group over them is not offered there.
    expect(usableGroups(groups, orders).map((g) => g.name)).toEqual(["Giảm giá hóa đơn"]);
    expect(GROUP_TESTS.map((t) => t.op)).toEqual(["HAS_VALUE", "IS_EMPTY"]);
  });

  it("switches between a column and a group in one picker", () => {
    const picked = pickTarget(targetOf({ column: "", group: "Giảm giá sản phẩm" }), "GT", lines);
    expect(picked).toEqual({ column: "", group: "Giảm giá sản phẩm", op: "HAS_VALUE" });
    expect(pickTarget(targetOf({ column: "", group: "X" }), "IS_EMPTY", lines).op).toBe("IS_EMPTY");
    expect(pickTarget("item", "IS_EMPTY", lines)).toEqual({ column: "item", group: "", op: "IS_EMPTY" });
  });

  it("stores a group criterion without a column and round-trips it", () => {
    const draft: CriteriaDraft = {
      ...emptyCriteriaDraft(),
      name: "SALE có giảm giá sản phẩm",
      criteria: [
        { ...newCriterion(emptyCriteriaDraft()), id: "c1", column: "item", op: "CONTAINS_KEYWORD", text: "SALE" },
        { ...newCriterion(emptyCriteriaDraft()), id: "c2", group: "Giảm giá sản phẩm", op: "HAS_VALUE" },
      ],
      expression: "c1 VÀ c2",
      message: "Sản phẩm SALE có giảm giá trên sản phẩm",
    };
    expect(criteriaProblems(draft, lines, groups)).toEqual([]);
    const stored = toCriteriaDefinition(draft, lines, groups);
    expect(stored.criteria[1]).toEqual({
      id: "c2",
      column: "",
      group: "Giảm giá sản phẩm",
      test: { op: "HAS_VALUE" },
      on_missing: "UNKNOWN",
    });
    // A column criterion is stored exactly as before WF-090.
    expect("group" in stored.criteria[0]).toBe(false);
    expect(toCriteriaDefinition(fromCriteriaDefinition("sale", stored), lines, groups)).toEqual(stored);
  });

  it("asks for “có dòng nào / mọi dòng” only for a group of line columns", () => {
    const draft: CriteriaDraft = {
      ...emptyCriteriaDraft(["invoice"]),
      name: "Giảm giá hai lần",
      grain: "GROUP",
      criteria: [
        { ...newCriterion(emptyCriteriaDraft()), id: "c1", group: "Giảm giá sản phẩm" },
        { ...newCriterion(emptyCriteriaDraft()), id: "c2", group: "Giảm giá hóa đơn" },
      ],
      expression: "c1 VÀ c2",
      message: "Giảm giá hai lần, cần kiểm tra",
    };
    expect(criteriaProblems(draft, lines, groups)).toEqual([]);
    expect(toCriteriaDefinition(draft, lines, groups).criteria.map((c) => c.quantifier)).toEqual([
      "ANY_LINE",
      undefined,
    ]);
  });

  it("explains a group that cannot be used", () => {
    const base = newCriterion(emptyCriteriaDraft());
    const draft: CriteriaDraft = {
      ...emptyCriteriaDraft(["invoice"]),
      name: "X",
      grain: "GROUP",
      criteria: [
        { ...base, id: "c1", group: "Giảm giá sản phẩm" },
        { ...base, id: "c2", group: "Giảm giá hóa đơn", op: "GT", text: "0" },
        { ...base, id: "c3", group: "Trộn" },
      ],
      expression: "c1 VÀ c2 VÀ c3",
      message: "Chênh lệch cần kiểm tra",
    };
    expect(criteriaProblems(draft, orders, groups)).toEqual([
      "Tiêu chí c1: nhóm cột “Giảm giá sản phẩm” không có trong bảng đang đọc.",
      "Tiêu chí c2: nhóm cột chỉ dùng “có giá trị” hoặc “để trống”.",
      "Tiêu chí c3: nhóm cột “Trộn” không có trong bảng đang đọc.",
    ]);
    expect(criteriaProblems(draft, lines, groups)).toContain(
      "Tiêu chí c3: nhóm “Trộn” trộn cột theo dòng và cột giá trị của nhóm.",
    );
  });
});
