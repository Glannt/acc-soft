import { describe, expect, it } from "vitest";

import {
  criteriaProblems,
  emptyCriteriaDraft,
  expressionText,
  fromCriteriaDefinition,
  newCriterion,
  parseExpression,
  suggestedSeverity,
  testsFor,
  toCriteriaDefinition,
} from "./criteriaSet";
import type { CriteriaDraft, CriterionDraft } from "./criteriaSet";
import type { SchemaColumn } from "../types";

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

const criterion = (id: string, column: string, patch: Partial<CriterionDraft> = {}): CriterionDraft => ({
  id,
  column,
  group: "",
  op: "HAS_VALUE",
  text: "",
  min: "",
  max: "",
  quantifier: "ANY_LINE",
  onMissing: "UNKNOWN",
  ...patch,
});

describe("expressions", () => {
  it("parses VÀ / HOẶC / KHÔNG with VÀ binding tighter", () => {
    expect(parseExpression("c1 VÀ (c2 HOẶC c3)")).toEqual({
      expr: {
        op: "AND",
        items: [
          { op: "CRITERION", id: "c1" },
          { op: "OR", items: [{ op: "CRITERION", id: "c2" }, { op: "CRITERION", id: "c3" }] },
        ],
      },
    });
    const loose = parseExpression("c1 và c2 hoặc không c3");
    expect("expr" in loose && expressionText(loose.expr)).toBe("c1 VÀ c2 HOẶC KHÔNG c3");
    const plain = parseExpression("khong c1 va c2 hoac c3");
    expect("expr" in plain && expressionText(plain.expr)).toBe("KHÔNG c1 VÀ c2 HOẶC c3");
  });

  it("round-trips through text and explains mistakes", () => {
    for (const text of ["(c1 HOẶC c2) VÀ c3", "KHÔNG (c1 VÀ c2)", "c1 HOẶC c2 HOẶC c3"]) {
      const parsed = parseExpression(text);
      expect("expr" in parsed && expressionText(parsed.expr)).toBe(text);
    }
    expect(parseExpression("")).toEqual({ error: "Chưa nhập biểu thức." });
    expect(parseExpression("(c1 VÀ c2")).toEqual({ error: "Thiếu dấu đóng ngoặc “)”." });
    expect(parseExpression("c1 c2")).toEqual({ error: "Thừa “c2” ở cuối biểu thức." });
    expect("error" in parseExpression("c1 + c2")).toBe(true);
  });
});

describe("criteria drafts", () => {
  it("offers tests by column type", () => {
    expect(testsFor("MONEY").map((t) => t.op)).toEqual(["HAS_VALUE", "IS_EMPTY", "GT", "LT", "BETWEEN"]);
    expect(testsFor("CODE").map((t) => t.op)).toContain("PREFIX_IN");
    expect(testsFor("TEXT").map((t) => t.op)).not.toContain("PREFIX_IN");
  });

  it("builds the CR-002 SALE example per row", () => {
    const draft: CriteriaDraft = {
      ...emptyCriteriaDraft(),
      name: "SALE không giảm giá dòng",
      criteria: [
        criterion("c1", "item", { op: "CONTAINS_KEYWORD", text: "SALE, khuyến mãi" }),
        criterion("c2", "discount"),
        criterion("c3", "discount_pct"),
      ],
      expression: "c1 VÀ (c2 HOẶC c3)",
      message: "Hàng SALE có giảm giá trên dòng, cần kiểm tra",
    };
    expect(criteriaProblems(draft, lines)).toEqual([]);
    const stored = toCriteriaDefinition(draft, lines);
    expect(stored.grain).toEqual({ kind: "ROW" });
    expect(stored.criteria[0]).toEqual({
      id: "c1",
      column: "item",
      test: { op: "CONTAINS_KEYWORD", keywords: ["SALE", "khuyến mãi"] },
      on_missing: "UNKNOWN",
    });
    expect(stored.severity).toEqual({ FULL_MATCH: "ERROR", INSUFFICIENT_DATA: "INFO" });
    expect(toCriteriaDefinition(fromCriteriaDefinition("sale", stored), lines)).toEqual(stored);
  });

  it("builds the CR-002 double-discount example per invoice", () => {
    const draft: CriteriaDraft = {
      ...emptyCriteriaDraft(["invoice"]),
      name: "Giảm giá hai lần",
      grain: "GROUP",
      criteria: [
        criterion("c1", "discount"),
        criterion("c2", "discount_pct"),
        criterion("c3", "invoice_discount"),
      ],
      expression: "(c1 HOẶC c2) VÀ c3",
      message: "Hóa đơn có giảm giá ở dòng và ở tổng, cần kiểm tra",
    };
    expect(criteriaProblems(draft, lines)).toEqual([]);
    const stored = toCriteriaDefinition(draft, lines);
    expect(stored.grain).toEqual({ kind: "GROUP", key: ["invoice"] });
    // A line column reads "có dòng nào"; the group value column reads the group's value.
    expect(stored.criteria.map((c) => c.quantifier)).toEqual(["ANY_LINE", "ANY_LINE", undefined]);
    expect(toCriteriaDefinition(fromCriteriaDefinition("dg", stored), lines)).toEqual(stored);
  });

  it("explains what blocks saving", () => {
    const draft: CriteriaDraft = {
      ...emptyCriteriaDraft(),
      name: "X",
      grain: "GROUP",
      criteria: [
        criterion("c1", "discount", { op: "GT", text: "50.000" }),
        criterion("c1", "item", { op: "PREFIX_IN" }),
        criterion("c3", ""),
      ],
      expression: "c1 VÀ c9",
      message: "Có gian lận",
    };
    expect(criteriaProblems(draft, lines)).toEqual([
      "Chọn cột nhóm, ví dụ Mã hóa đơn.",
      "Có hai tiêu chí trùng mã.",
      "Tiêu chí c1: số tiền là số nguyên đồng, ví dụ 50000.",
      "Tiêu chí c1: phép thử không dùng được cho cột này.",
      "Tiêu chí c3: chọn cột.",
      "Biểu thức dùng tiêu chí chưa có: c9.",
      "Câu thông báo cần trung tính, ví dụ “Chênh lệch cần kiểm tra”.",
    ]);
  });

  it("numbers new criteria without reuse and suggests severities only per combination", () => {
    const draft = { ...emptyCriteriaDraft(), criteria: [criterion("c2", "item")] };
    expect(newCriterion(draft).id).toBe("c3");
    expect(suggestedSeverity("CLASSIFY")).toEqual({ PARTIAL_MATCH: "WARNING", NO_MATCH: "ERROR", INSUFFICIENT_DATA: "INFO" });
  });
});
