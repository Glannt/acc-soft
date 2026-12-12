import { describe, expect, it } from "vitest";

import {
  SET_MESSAGE,
  conditionalProblems,
  emptyConditionalDraft,
  fromConditionalDefinition,
  newCriterionItem,
  newRuleItem,
  toConditionalDefinition,
} from "./conditionalDraft";
import type { ConditionalDraft, CriterionItem } from "./conditionalDraft";
import type { CriteriaSetDefinition, SchemaColumn } from "../types";

const col = (key: string, label: string, type: SchemaColumn["type"]): SchemaColumn => ({
  key,
  label,
  type,
  required: false,
});

// CR-027: the order table after a "Gom nhóm" step (item names joined per order).
const columns = [
  col("ma_hoa_don", "Mã hóa đơn", "CODE"),
  col("ten_hang", "Tên hàng", "TEXT"),
  col("giam_gia", "Giảm giá", "MONEY"),
  col("giam_gia_hoa_don", "Giảm giá hóa đơn", "MONEY"),
];

// The SALE rules of CR-014 §3.5, read on one table: no scope, no quantifier.
const stored: CriteriaSetDefinition = {
  name: "SALE và giảm giá",
  criteria: [
    {
      id: "sale",
      label: "Sản phẩm SALE",
      section: "Tên hàng",
      column: "ten_hang",
      test: { op: "CONTAINS_KEYWORD", keywords: ["SALE"] },
      on_missing: "UNKNOWN",
    },
    {
      id: "giam_sp",
      label: "Có giảm giá sản phẩm",
      section: "Giảm giá",
      column: "giam_gia",
      test: { op: "HAS_VALUE" },
      on_missing: "UNKNOWN",
    },
    {
      id: "giam_hd",
      label: "Có giảm giá hóa đơn",
      section: "Giảm giá",
      column: "giam_gia_hoa_don",
      test: { op: "HAS_VALUE" },
      on_missing: "UNKNOWN",
    },
  ],
  combination: {
    kind: "CONDITIONAL",
    rules: [
      {
        id: "r1",
        name: "R1 · SALE có giảm giá sản phẩm",
        when: [{ criterion: "sale", holds: true }],
        then: [{ criterion: "giam_sp", action: "FORBID", message: "Sản phẩm SALE có giảm giá trên sản phẩm" }],
        severity: "WARNING",
      },
      {
        id: "r2",
        name: "R2 · Đơn có SALE và giảm giá hóa đơn",
        when: [{ criterion: "sale", holds: true }],
        then: [
          { criterion: "giam_hd", action: "FORBID", message: "Đơn có sản phẩm SALE nhưng có giảm giá hóa đơn" },
        ],
        severity: "WARNING",
      },
    ],
  },
  severity: {},
  message: SET_MESSAGE,
};

describe("conditionalDraft (WF-125)", () => {
  it("một bộ đã lưu mở ra rồi lưu lại y nguyên", () => {
    const draft = fromConditionalDefinition("sale", stored);
    expect(conditionalProblems(draft, columns)).toEqual([]);
    expect(toConditionalDefinition(draft)).toEqual(stored);
  });

  it("dựng bộ SALE từ đầu như người dùng làm trên màn hình", () => {
    let draft: ConditionalDraft = { ...emptyConditionalDraft(), key: "sale", name: "SALE và giảm giá" };
    const add = (patch: Partial<CriterionItem>) => {
      draft = { ...draft, criteria: [...draft.criteria, { ...newCriterionItem(draft), ...patch }] };
    };
    add({ label: "Sản phẩm SALE", section: "Tên hàng", column: "ten_hang", op: "CONTAINS_KEYWORD", text: "SALE" });
    add({ label: "Có giảm giá sản phẩm", section: "Giảm giá", column: "giam_gia" });
    add({ label: "Có giảm giá hóa đơn", section: "Giảm giá", column: "giam_gia_hoa_don" });
    const [sale, sp, hd] = draft.criteria.map((c) => c.id);
    const target = (criterion: string, message: string) => ({
      criterion,
      action: "FORBID" as const,
      message,
      otherwiseMessage: "",
    });
    draft = {
      ...draft,
      rules: [{ ...newRuleItem(draft), name: "R1 · SALE có giảm giá sản phẩm", when: [{ criterion: sale, holds: true }], then: [target(sp, "Sản phẩm SALE có giảm giá trên sản phẩm")], severity: "WARNING" }],
    };
    draft = {
      ...draft,
      rules: [
        ...draft.rules,
        { ...newRuleItem(draft), name: "R2 · Đơn có SALE và giảm giá hóa đơn", when: [{ criterion: sale, holds: true }], then: [target(hd, "Đơn có sản phẩm SALE nhưng có giảm giá hóa đơn")], severity: "WARNING" },
      ],
    };
    expect(conditionalProblems(draft, columns)).toEqual([]);
    const ids = { sale, giam_sp: sp, giam_hd: hd };
    // Same set, with the editor's own criterion ids (c1, c2, c3).
    const rename = JSON.stringify(stored).replace(/"(sale|giam_sp|giam_hd)"/g, (_, id: keyof typeof ids) => `"${ids[id]}"`);
    expect(toConditionalDefinition(draft)).toEqual(JSON.parse(rename));
  });

  it("báo những chỗ còn chặn lưu", () => {
    const draft = fromConditionalDefinition("sale", stored);
    const [r1, r2] = draft.rules;
    const broken: ConditionalDraft = {
      ...draft,
      name: " ",
      criteria: [{ ...draft.criteria[0], label: "" }, { ...draft.criteria[1], column: "" }, ...draft.criteria.slice(2)],
      rules: [
        { ...r1, severity: "", otherwise: true, then: [{ ...r1.then[0], message: "Kế toán làm sai" }] },
        { ...r2, then: [...r2.then, r2.then[0]] },
        { ...r1, id: "r9", name: "Luôn", when: [], otherwise: true },
      ],
    };
    expect(conditionalProblems(broken, columns)).toEqual([
      "Chưa đặt tên bộ tiêu chí.",
      "Tiêu chí 1: đặt tên (tối đa 80 ký tự).",
      "Có giảm giá sản phẩm: chọn cột.",
      "R1 · SALE có giảm giá sản phẩm: chọn mức độ.",
      "R1 · SALE có giảm giá sản phẩm: câu báo cần trung tính, ví dụ “Chênh lệch cần kiểm tra”.",
      "R1 · SALE có giảm giá sản phẩm (ngược lại): chưa nhập câu báo.",
      "R2 · Đơn có SALE và giảm giá hóa đơn: một tiêu chí chỉ ở phần “thì” một lần.",
      "Luôn: “Ngược lại” cần ít nhất một điều kiện “Nếu”.",
      "Luôn (ngược lại): chưa nhập câu báo.",
    ]);
  });
});
