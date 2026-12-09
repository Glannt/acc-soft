import { describe, expect, it } from "vitest";

import fixture from "../../../../crates/audit-core/tests/fixtures/sale_rules_conditional.json";
import {
  SET_MESSAGE,
  conditionalProblems,
  emptyConditionalDraft,
  fromConditionalDefinition,
  newCriterionItem,
  newRuleItem,
  ruleNeedsQuantifier,
  toConditionalDefinition,
} from "./conditionalDraft";
import type { ConditionalDraft, CriterionItem } from "./conditionalDraft";
import type { ColumnGroupDefinition, CriteriaSetDefinition, SchemaColumn } from "../types";

const col = (key: string, label: string, type: SchemaColumn["type"], group_value = false): SchemaColumn => ({
  key,
  label,
  type,
  required: false,
  group_value,
});

// The columns and groups of the `hdct_theo_don` schema the SALE rules read.
const columns = [
  col("ma_hoa_don", "Mã hóa đơn", "CODE"),
  col("ten_hang", "Tên hàng", "TEXT"),
  col("giam_gia_pct", "Giảm giá %", "PERCENT"),
  col("giam_gia", "Giảm giá", "MONEY"),
  col("giam_gia_hoa_don", "Giảm giá hóa đơn", "MONEY", true),
];
const groups: ColumnGroupDefinition[] = [
  { name: "Giảm giá sản phẩm", columns: ["giam_gia_pct", "giam_gia"] },
  { name: "Giảm giá hóa đơn", columns: ["giam_gia_hoa_don"] },
];

const stored = fixture.criteria_set as unknown as CriteriaSetDefinition;

describe("conditionalDraft (WF-125)", () => {
  it("bộ SALE (CR-014 §3.5) mở ra rồi lưu lại đúng như lõi WF-124 đọc", () => {
    const draft = fromConditionalDefinition("sale", stored);
    expect(conditionalProblems(draft, columns, groups)).toEqual([]);
    expect(toConditionalDefinition(draft, columns, groups)).toEqual({
      ...stored,
      // The set's own outcome text: never a finding since CR-014 §3.7.
      severity: {},
      message: SET_MESSAGE,
    });
  });

  it("dựng bộ SALE từ đầu như người dùng làm trên màn hình", () => {
    let draft: ConditionalDraft = { ...emptyConditionalDraft(["ma_hoa_don"]), key: "sale", name: "SALE và giảm giá" };
    const add = (patch: Partial<CriterionItem>) => {
      draft = { ...draft, criteria: [...draft.criteria, { ...newCriterionItem(draft), ...patch }] };
    };
    add({ label: "Sản phẩm SALE", section: "Tên hàng", column: "ten_hang", op: "CONTAINS_KEYWORD", text: "SALE" });
    add({ label: "Có giảm giá sản phẩm", section: "Giảm giá", group: "Giảm giá sản phẩm" });
    add({ label: "Có giảm giá hóa đơn", section: "Giảm giá", group: "Giảm giá hóa đơn" });
    const [sale, sp, hd] = draft.criteria.map((c) => c.id);
    const rule = () => newRuleItem(draft);
    draft = {
      ...draft,
      rules: [
        {
          ...rule(),
          name: "R1 · SALE có giảm giá sản phẩm",
          when: [{ criterion: sale, holds: true, quantifier: "ANY_LINE" }],
          then: [{ criterion: sp, action: "FORBID", quantifier: "ANY_LINE", message: "Sản phẩm SALE có giảm giá trên sản phẩm", otherwiseMessage: "" }],
          severity: "WARNING",
        },
      ],
    };
    draft = {
      ...draft,
      rules: [
        ...draft.rules,
        {
          ...rule(),
          name: "R2 · Đơn có SALE và giảm giá hóa đơn",
          scope: "GROUP",
          when: [{ criterion: sale, holds: true, quantifier: "ANY_LINE" }],
          then: [
            { criterion: sp, action: "OPTIONAL", quantifier: "ANY_LINE", message: "", otherwiseMessage: "" },
            { criterion: hd, action: "FORBID", quantifier: "ANY_LINE", message: "Đơn có sản phẩm SALE nhưng có giảm giá hóa đơn", otherwiseMessage: "" },
          ],
          severity: "WARNING",
        },
      ],
    };
    draft = {
      ...draft,
      rules: [
        ...draft.rules,
        {
          ...rule(),
          name: "R3 · Giảm giá hai lần",
          when: [
            { criterion: sale, holds: false, quantifier: "ANY_LINE" },
            { criterion: sp, holds: true, quantifier: "ANY_LINE" },
          ],
          then: [{ criterion: hd, action: "FORBID", quantifier: "ANY_LINE", message: "Giảm giá hai lần (sản phẩm và hóa đơn)", otherwiseMessage: "" }],
          severity: "WARNING",
        },
      ],
    };
    expect(draft.rules.map((r) => r.id)).toEqual(["r1", "r2", "r3"]);
    expect(conditionalProblems(draft, columns, groups)).toEqual([]);
    const ids = { sale, giam_sp: sp, giam_hd: hd };
    // Same set as the fixture, with the editor's own criterion ids (c1, c2, c3).
    const rename = JSON.stringify(stored).replace(/"(sale|giam_sp|giam_hd)"/g, (_, id: keyof typeof ids) => `"${ids[id]}"`);
    expect(toConditionalDefinition(draft, columns, groups)).toEqual({
      ...(JSON.parse(rename) as CriteriaSetDefinition),
      severity: {},
      message: SET_MESSAGE,
    });
  });

  it("“ít nhất 1 dòng / mọi dòng” chỉ khi xét theo nhóm và cột theo dòng", () => {
    const [sale, sp, hd] = fromConditionalDefinition("sale", stored).criteria;
    expect(ruleNeedsQuantifier({ scope: "ROW" }, sale, columns, groups)).toBe(false);
    expect(ruleNeedsQuantifier({ scope: "GROUP" }, sale, columns, groups)).toBe(true);
    expect(ruleNeedsQuantifier({ scope: "GROUP" }, sp, columns, groups)).toBe(true);
    // A whole-group column is read once per group.
    expect(ruleNeedsQuantifier({ scope: "GROUP" }, hd, columns, groups)).toBe(false);
  });

  it("báo những chỗ còn chặn lưu", () => {
    const draft = fromConditionalDefinition("sale", stored);
    const [r1, r2] = draft.rules;
    const broken: ConditionalDraft = {
      ...draft,
      name: " ",
      groupKey: [],
      criteria: [{ ...draft.criteria[0], label: "" }, ...draft.criteria.slice(1)],
      rules: [
        { ...r1, severity: "", otherwise: true, then: [{ ...r1.then[0], message: "Kế toán làm sai" }] },
        { ...r2, then: [...r2.then, r2.then[1]] },
        { ...r1, id: "r9", name: "Luôn", when: [], otherwise: true },
      ],
    };
    expect(conditionalProblems(broken, columns, groups)).toEqual([
      "Chưa đặt tên bộ tiêu chí.",
      "Tiêu chí 1: đặt tên (tối đa 80 ký tự).",
      "R1 · SALE có giảm giá sản phẩm: chọn mức độ.",
      "R1 · SALE có giảm giá sản phẩm: câu báo cần trung tính, ví dụ “Chênh lệch cần kiểm tra”.",
      "R1 · SALE có giảm giá sản phẩm (ngược lại): chưa nhập câu báo.",
      "R2 · Đơn có SALE và giảm giá hóa đơn: xét theo nhóm cần chọn cột nhóm của bộ.",
      "R2 · Đơn có SALE và giảm giá hóa đơn: một tiêu chí chỉ ở phần “thì” một lần.",
      "Luôn: “Ngược lại” cần ít nhất một điều kiện “Nếu”.",
      "Luôn (ngược lại): chưa nhập câu báo.",
    ]);
  });
});
