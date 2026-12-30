import { describe, expect, it } from "vitest";

import {
  criterionSummary,
  emptyConditionalDraft,
  fromConditionalDefinition,
  moveItem,
  newRuleItem,
  ruleSummary,
  toConditionalDefinition,
} from "./conditionalDraft";
import type { CriterionItem } from "./conditionalDraft";
import type { OpOption } from "./cells";
import type { SchemaColumn } from "../types";

const columns: SchemaColumn[] = [
  { key: "ten_hang", label: "Tên hàng", type: "TEXT", required: false },
  { key: "trai", label: "Trái", type: "MONEY", required: false },
  { key: "phai", label: "Phải", type: "MONEY", required: false },
];
const options: OpOption[] = [
  { op: "CONTAINS_WORD", label: "chứa từ khóa", types: ["TEXT"], operand: "list", caseOption: true },
  { op: "EQ", label: "= bằng", types: ["MONEY"], operand: "value", caseOption: false },
];
const criterion = (patch: Partial<CriterionItem>): CriterionItem => ({
  id: "c1",
  label: "Sản phẩm SALE",
  section: "",
  column: "",
  onMissing: "UNKNOWN",
  lib: "",
  op: "",
  text: "",
  min: "",
  max: "",
  right: "",
  negate: false,
  more: [],
  caseSensitive: false,
  ...patch,
});

describe("criteria cards", () => {
  it("moves an item and leaves the list alone for a bad index", () => {
    expect(moveItem(["a", "b", "c"], 0, 2)).toEqual(["b", "c", "a"]);
    expect(moveItem(["a", "b", "c"], 2, 0)).toEqual(["c", "a", "b"]);
    expect(moveItem(["a", "b"], 0, 5)).toEqual(["a", "b"]);
  });

  it("says a criterion's column, test and value", () => {
    expect(criterionSummary(criterion({ column: "ten_hang", op: "CONTAINS_WORD" as never, text: "SALE" }), columns, options)).toBe(
      "Tên hàng · chứa từ khóa · SALE",
    );
    expect(
      criterionSummary(criterion({ column: "trai", op: "EQ" as never, right: "phai", onMissing: "FALSE" }), columns, options),
    ).toBe("Trái · = bằng · cột Phải · ô trống tính là sai");
    // A test of an older version, not in the catalog.
    expect(criterionSummary(criterion({ column: "trai", op: "GT", text: "3000000" }), columns, options)).toBe(
      "Trái · lớn hơn · 3000000",
    );
    expect(criterionSummary(criterion({}), columns, options)).toBe("Chưa chọn cột · chưa chọn phép");
  });

  it("reads a rule as a sentence", () => {
    const draft = { ...emptyConditionalDraft(), criteria: [criterion({}), criterion({ id: "c2", label: "Có giảm giá" })] };
    const rule = {
      ...newRuleItem(draft),
      when: [{ criterion: "c1", holds: true, quantifier: "ANY_LINE" as const }],
      then: [{ criterion: "c2", action: "FORBID" as const, quantifier: "ANY_LINE" as const, message: "", otherwiseMessage: "" }],
    };
    expect(ruleSummary(rule, draft.criteria)).toBe("Nếu Sản phẩm SALE đúng thì Có giảm giá phải sai");
    expect(ruleSummary({ ...rule, when: [] }, draft.criteria)).toBe("Luôn luôn thì Có giảm giá phải sai");
  });
});

describe("CR-024: Nếu – Thì – Ngược lại thì", () => {
  it("stores the else branch and reads it back", () => {
    const draft = { ...emptyConditionalDraft(), name: "Trả hàng", criteria: [] };
    const rule = {
      ...newRuleItem(draft),
      when: [{ criterion: "online", holds: true, quantifier: "ANY_LINE" as const }],
      then: [{ criterion: "da_tra_0", action: "REQUIRE" as const, quantifier: "ANY_LINE" as const, message: "Cần kiểm tra", otherwiseMessage: "" }],
      elseThen: [{ criterion: "khop", action: "REQUIRE" as const, quantifier: "ANY_LINE" as const, message: "Cần kiểm tra khớp", otherwiseMessage: "" }],
    };
    const criteria = [
      { ...criterion({ id: "online", label: "Online" }) },
      { ...criterion({ id: "da_tra_0", label: "Đã trả = 0" }) },
      { ...criterion({ id: "khop", label: "Cần trả = −Đã trả" }) },
    ];
    expect(ruleSummary(rule, criteria)).toBe(
      "Nếu Online đúng thì Đã trả = 0 phải đúng; ngược lại thì Cần trả = −Đã trả phải đúng",
    );
  });
});

describe("CR-030: VÀ / HOẶC between conditions", () => {
  it("reads and stores HOẶC; a condition without it stays VÀ", () => {
    const criteria = [criterion({ id: "a", label: "A" }), criterion({ id: "b", label: "B" }), criterion({ id: "c", label: "C" })];
    const draft = { ...emptyConditionalDraft(), name: "X", criteria };
    const rule = {
      ...newRuleItem(draft),
      when: [
        { criterion: "a", holds: true },
        { criterion: "b", holds: false },
        { criterion: "c", holds: true, or: true },
      ],
      then: [{ criterion: "c", action: "FORBID" as const, message: "", otherwiseMessage: "" }],
    };
    expect(ruleSummary(rule, criteria)).toBe("Nếu A đúng VÀ B không đúng HOẶC C đúng thì C phải sai");
    const stored = toConditionalDefinition({ ...draft, rules: [rule] });
    const when = stored.combination.kind === "CONDITIONAL" ? stored.combination.rules[0]!.when : [];
    expect(when).toEqual([
      { criterion: "a", holds: true },
      { criterion: "b", holds: false },
      { criterion: "c", holds: true, or: true },
    ]);
    expect(fromConditionalDefinition("x", stored).rules[0]!.when.map((c) => c.or)).toEqual([false, false, true]);
  });
});
