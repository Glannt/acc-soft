// WF-090: named column groups in the Excel-file editor and as a criterion
// target in the check editor (CR-004 §4.5, D-5).
import { describe, expect, it } from "vitest";

import {
  conditionalProblems,
  emptyConditionalDraft,
  fromConditionalDefinition,
  newCriterionItem,
  toConditionalDefinition,
} from "./conditionalDraft";
import type { ConditionalDraft, RuleItem } from "./conditionalDraft";
import { GROUP_TESTS, pickTarget, targetOf, usableGroups } from "./criteriaSet";
import { blankColumn, draftProblems, emptyDraft, fromDefinition, newGroup, toDefinition } from "./sourceSchema";
import type { SchemaDraft } from "./sourceSchema";
import type { ColumnGroupDefinition, ConditionalRule, SchemaColumn } from "../types";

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

/** "Nếu `when` thì cấm `then`" — enough to use two criteria in a rule. */
const rule = (scope: RuleItem["scope"], when: string, then: string): RuleItem => ({
  id: "r1",
  name: "Quy tắc",
  scope,
  when: [{ criterion: when, holds: true, quantifier: "ANY_LINE" }],
  then: [{ criterion: then, action: "FORBID", quantifier: "ANY_LINE", message: "Cần kiểm tra", otherwiseMessage: "" }],
  otherwise: false,
  severity: "WARNING",
});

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
    const base = newCriterionItem(emptyConditionalDraft());
    const draft: ConditionalDraft = {
      ...emptyConditionalDraft(),
      name: "SALE có giảm giá sản phẩm",
      criteria: [
        { ...base, id: "c1", label: "SALE", column: "item", op: "CONTAINS_KEYWORD", text: "SALE" },
        { ...base, id: "c2", label: "Giảm giá SP", group: "Giảm giá sản phẩm", op: "HAS_VALUE" },
      ],
      rules: [rule("ROW", "c1", "c2")],
    };
    expect(conditionalProblems(draft, lines, groups)).toEqual([]);
    const stored = toConditionalDefinition(draft, lines, groups);
    expect(stored.criteria[1]).toEqual({
      id: "c2",
      label: "Giảm giá SP",
      column: "",
      group: "Giảm giá sản phẩm",
      test: { op: "HAS_VALUE" },
      on_missing: "UNKNOWN",
    });
    expect("group" in stored.criteria[0]).toBe(false);
    expect(toConditionalDefinition(fromConditionalDefinition("sale", stored), lines, groups)).toEqual(stored);
  });

  it("asks for “ít nhất 1 dòng / mọi dòng” only for a group of line columns", () => {
    const base = newCriterionItem(emptyConditionalDraft());
    const draft: ConditionalDraft = {
      ...emptyConditionalDraft(["invoice"]),
      name: "Giảm giá hai lần",
      criteria: [
        { ...base, id: "c1", label: "Giảm giá SP", group: "Giảm giá sản phẩm" },
        { ...base, id: "c2", label: "Giảm giá HĐ", group: "Giảm giá hóa đơn" },
      ],
      rules: [rule("GROUP", "c1", "c2")],
    };
    expect(conditionalProblems(draft, lines, groups)).toEqual([]);
    const [stored] = (toConditionalDefinition(draft, lines, groups).combination as { rules: ConditionalRule[] }).rules;
    expect(stored.when[0].quantifier).toBe("ANY_LINE");
    expect(stored.then[0].quantifier).toBeUndefined();
  });

  it("explains a group that cannot be used", () => {
    const base = newCriterionItem(emptyConditionalDraft());
    const draft: ConditionalDraft = {
      ...emptyConditionalDraft(["invoice"]),
      name: "X",
      criteria: [
        { ...base, id: "c1", label: "A", group: "Giảm giá sản phẩm" },
        { ...base, id: "c2", label: "B", group: "Giảm giá hóa đơn", op: "GT", text: "0" },
        { ...base, id: "c3", label: "C", group: "Trộn" },
      ],
      rules: [rule("GROUP", "c1", "c3")],
    };
    expect(conditionalProblems(draft, orders, groups)).toEqual([
      "A: nhóm cột “Giảm giá sản phẩm” không có trong bảng đang đọc.",
      "B: nhóm cột chỉ dùng “có giá trị” hoặc “để trống”.",
      "C: nhóm cột “Trộn” không có trong bảng đang đọc.",
    ]);
    expect(conditionalProblems(draft, lines, groups)).toEqual([
      "B: nhóm cột chỉ dùng “có giá trị” hoặc “để trống”.",
      "C: nhóm “Trộn” trộn cột theo dòng và cột giá trị của nhóm.",
    ]);
  });
});
