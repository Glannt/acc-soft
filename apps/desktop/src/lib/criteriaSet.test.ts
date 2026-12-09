import { describe, expect, it } from "vitest";

import {
  MAX_RULES,
  criteriaProblems,
  emptyCriteriaDraft,
  expressionText,
  fromCriteriaDefinition,
  newCriterion,
  newRule,
  outcomesFor,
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
  right: "",
  caseSensitive: false,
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

// WF-091 (CR-004 §4.5, D-6): several rules, each with its own message and severity.
describe("rules", () => {
  const groups = [
    { name: "Giảm giá sản phẩm", columns: ["discount", "discount_pct"] },
    { name: "Giảm giá hóa đơn", columns: ["invoice_discount"] },
  ];
  /** R1 and R3 of D-6 per line, built like a user does in the modal. */
  const r1r3 = (): CriteriaDraft => ({
    ...emptyCriteriaDraft(),
    name: "SALE và giảm giá theo dòng",
    criteria: [
      criterion("sale", "item", { op: "CONTAINS_KEYWORD", text: "SALE" }),
      criterion("giam_sp", "", { group: "Giảm giá sản phẩm" }),
      criterion("giam_hd", "", { group: "Giảm giá hóa đơn" }),
    ],
    expression: "sale VÀ giam_sp",
    message: "Sản phẩm SALE có giảm giá trên sản phẩm",
    severity: { FULL_MATCH: "WARNING", INSUFFICIENT_DATA: "INFO" },
    rules: [
      {
        id: "r3",
        name: "Giảm giá hai lần",
        expression: "KHÔNG sale VÀ giam_sp VÀ giam_hd",
        message: "Giảm giá hai lần (sản phẩm và hóa đơn)",
        severity: "WARNING",
      },
    ],
  });

  it("saves one rule as a plain expression, as before WF-091", () => {
    const draft = { ...r1r3(), rules: [] };
    const stored = toCriteriaDefinition(draft, lines, groups);
    expect(stored.combination.kind).toBe("EXPRESSION");
    expect(stored.severity).toEqual({ FULL_MATCH: "WARNING", INSUFFICIENT_DATA: "INFO" });
    expect(fromCriteriaDefinition("r1", stored).rules).toEqual([]);
  });

  it("saves several rules with the first one as the set's own expression, and reads them back", () => {
    const draft = r1r3();
    expect(criteriaProblems(draft, lines, groups)).toEqual([]);
    const stored = toCriteriaDefinition(draft, lines, groups);
    expect(stored.combination).toEqual({
      kind: "RULES",
      rules: [
        {
          id: "r1",
          name: "SALE và giảm giá theo dòng",
          expr: { op: "AND", items: [{ op: "CRITERION", id: "sale" }, { op: "CRITERION", id: "giam_sp" }] },
          message: "Sản phẩm SALE có giảm giá trên sản phẩm",
          severity: "WARNING",
        },
        {
          id: "r3",
          name: "Giảm giá hai lần",
          expr: {
            op: "AND",
            items: [
              { op: "NOT", item: { op: "CRITERION", id: "sale" } },
              { op: "CRITERION", id: "giam_sp" },
              { op: "CRITERION", id: "giam_hd" },
            ],
          },
          message: "Giảm giá hai lần (sản phẩm và hóa đơn)",
          severity: "WARNING",
        },
      ],
    });
    // The failing severity lives in each rule; FULL_MATCH is not kept at set level.
    expect(stored.severity).toEqual({ INSUFFICIENT_DATA: "INFO" });
    const reopened = fromCriteriaDefinition("sale_theo_dong", stored);
    expect(reopened.combination).toBe("EXPRESSION");
    expect(reopened.expression).toBe("sale VÀ giam_sp");
    expect(reopened.severity.FULL_MATCH).toBe("WARNING");
    expect(reopened.rules).toEqual(draft.rules);
    expect(toCriteriaDefinition(reopened, lines, groups)).toEqual(stored);
  });

  it("numbers new rules after r1 without reuse", () => {
    const draft = r1r3();
    expect(newRule({ ...draft, rules: [] }).id).toBe("r2");
    expect(newRule(draft)).toEqual({ id: "r4", name: "", expression: "", message: "", severity: "" });
    expect(newRule({ ...draft, rules: [...draft.rules, { ...draft.rules[0], id: "r2" }] }).id).toBe("r4");
    expect(newRule(draft, "INFO").severity).toBe("INFO");
  });

  it("explains what blocks saving a rule", () => {
    const draft: CriteriaDraft = {
      ...r1r3(),
      severity: {},
      rules: [
        { id: "r2", name: " ", expression: "sale VÀ", message: "", severity: "" },
        { id: "r2", name: "B", expression: "c9", message: "Có gian lận", severity: "INFO" },
      ],
    };
    expect(criteriaProblems(draft, lines, groups)).toEqual([
      "Có hai luật trùng mã.",
      "Luật r1: chọn mức độ khi biểu thức đúng.",
      "Luật r2: chưa đặt tên.",
      "Luật r2: chọn mức độ.",
      "Luật r2: Biểu thức chưa xong.",
      "Luật r2: Chưa nhập câu thông báo.",
      "Luật r2: Biểu thức dùng tiêu chí chưa có: c9.",
      "Luật r2: Câu thông báo cần trung tính, ví dụ “Chênh lệch cần kiểm tra”.",
    ]);
    const many = { ...r1r3(), rules: Array.from({ length: MAX_RULES }, (_, i) => ({ ...r1r3().rules[0], id: `r${i + 2}` })) };
    expect(criteriaProblems(many, lines, groups)).toEqual([`Tối đa ${MAX_RULES} luật.`]);
  });

  it("names the first rule's severity when there are several", () => {
    expect(outcomesFor("EXPRESSION", true)[0].label).toBe("Luật r1 (biểu thức trên) đúng");
    expect(outcomesFor("EXPRESSION")[0].label).toBe("Biểu thức đúng");
  });
});
