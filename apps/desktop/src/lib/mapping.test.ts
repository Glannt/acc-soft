import { describe, expect, it } from "vitest";

import {
  autoMatch,
  fieldDescription,
  inFile,
  isColumnLetter,
  messageLines,
  newPair,
  pairFormula,
  pairingSentence,
  sameDefinition,
  termsText,
  unusedColumns,
  versionLabel,
} from "./mapping";
import type { ComparisonPair, MappingCatalog } from "../types";

const catalog: MappingCatalog = {
  dailyFields: [],
  invoiceFields: [],
  returnFields: [],
  sourceKinds: [],
  reportFields: [
    { key: "net_revenue", label: "Doanh thu", description: "", required: false, level: "" },
    { key: "other_income", label: "Thu khác", description: "Phụ thu, thường là phí ship.", required: false, level: "" },
    { key: "discount", label: "Giảm giá", description: "", required: false, level: "" },
    { key: "gross", label: "Tổng tiền hàng", description: "", required: false, level: "" },
  ],
  detailFields: [
    { key: "payable", label: "Khách cần trả", description: "", required: false, level: "" },
  ],
  reservedCodes: ["BC01", "DG01", "DG06"],
  maxPairs: 20,
};

const pair = (code: string, overrides: Partial<ComparisonPair> = {}): ComparisonPair => ({
  code,
  label: "Cặp",
  enabled: true,
  report: [{ field: "net_revenue", negate: false }],
  detail: "payable",
  ...overrides,
});

describe("pairFormula", () => {
  it("reads a pair as a plain sentence naming both files", () => {
    const formula = pairFormula(
      pair("BC04", {
        report: [
          { field: "net_revenue", negate: false },
          { field: "other_income", negate: false },
        ],
      }),
      catalog,
    );
    expect(formula).toBe(
      "Với mỗi hóa đơn: (Doanh thu + Thu khác) trong báo cáo cuối ngày phải bằng Khách cần trả trong chi tiết hóa đơn.",
    );
  });

  it("says “đổi dấu” for a negated single column", () => {
    expect(pairFormula(pair("BC03", { report: [{ field: "discount", negate: true }] }), catalog)).toBe(
      "Với mỗi hóa đơn: Giảm giá (đổi dấu) trong báo cáo cuối ngày phải bằng Khách cần trả trong chi tiết hóa đơn.",
    );
  });
});

describe("termsText and pairingSentence", () => {
  it("writes a sum of columns in words", () => {
    expect(
      termsText(
        [
          { field: "gross", negate: false },
          { field: "other_income", negate: false },
          { field: "discount", negate: true },
        ],
        catalog,
      ),
    ).toBe("Tổng tiền hàng + Thu khác − Giảm giá");
  });

  it("describes how a return is paired with a sale", () => {
    expect(
      pairingSentence(
        {
          enabled: true,
          match_customer: true,
          match_staff: false,
          sale: [
            { field: "gross", negate: false },
            { field: "other_income", negate: false },
          ],
          return: [{ field: "gross", negate: false }],
        },
        catalog,
      ),
    ).toBe(
      "Mỗi đơn trả phải có một đơn bán cùng khách hàng, sao cho (Tổng tiền hàng + Thu khác) của đơn bán cộng Tổng tiền hàng của đơn trả bằng 0.",
    );
  });

  it("finds a field description", () => {
    expect(fieldDescription(catalog.reportFields, "other_income")).toBe("Phụ thu, thường là phí ship.");
    expect(fieldDescription(catalog.reportFields, "nope")).toBe("");
  });
});

describe("newPair", () => {
  it("takes the next free user code and starts enabled", () => {
    const created = newPair([pair("BC02"), pair("U01"), pair("U03")], catalog);
    expect(created.code).toBe("U02");
    expect(created.enabled).toBe(true);
    expect(created.report).toEqual([{ field: "net_revenue", negate: false }]);
    expect(created.detail).toBe("payable");
  });
});

describe("helpers", () => {
  it("accepts Excel column letters only", () => {
    expect(isColumnLetter("M")).toBe(true);
    expect(isColumnLetter("aa")).toBe(true);
    expect(isColumnLetter("XFD")).toBe(true);
    expect(isColumnLetter("XFE")).toBe(false);
    expect(isColumnLetter("1B")).toBe(false);
    expect(isColumnLetter("")).toBe(false);
  });

  it("compares definitions by value", () => {
    expect(sameDefinition({ pairs: [pair("A1")] }, { pairs: [pair("A1")] })).toBe(true);
    expect(sameDefinition({ pairs: [pair("A1")] }, { pairs: [pair("A2")] })).toBe(false);
  });

  it("splits a multi-reason error into lines and keeps the code", () => {
    expect(messageLines({ code: "PROFILE_INVALID", message: "Lỗi 1.\nLỗi 2." })).toEqual([
      "Lỗi 1.",
      "Lỗi 2.",
      "Mã lỗi PROFILE_INVALID",
    ]);
    expect(messageLines("hỏng")).toEqual(["hỏng"]);
  });

  it("labels the built-in version", () => {
    expect(versionLabel(1)).toBe("v1 · mặc định");
    expect(versionLabel(3)).toBe("v3");
  });
});

describe("mapping from the file's header row", () => {
  const fields = [
    { key: "return_code", label: "Mã trả hàng" },
    { key: "discount_amount", label: "Giảm giá phiếu trả" },
    { key: "unit_discount", label: "Giảm giá" },
    { key: "delivery_status", label: "Trạng thái giao hàng" },
  ];
  const headers = ["Mã  trả hàng", "Giảm giá phiếu trả", "Giảm giá", "Ghi chú"];

  it("matches by name loosely and keeps what the file does not have", () => {
    const { fields: next, changed } = autoMatch(
      fields,
      { return_code: "Mã trả hàng", discount_amount: "Giảm giá", delivery_status: "Trạng thái giao hàng" },
      headers,
    );
    expect(next).toEqual({
      return_code: "Mã  trả hàng",
      // Already a column of the file: kept, even though another column has the field's name.
      discount_amount: "Giảm giá",
      unit_discount: "Giảm giá",
      delivery_status: "Trạng thái giao hàng",
    });
    expect(changed).toEqual(["return_code", "unit_discount"]);
  });

  it("lists the columns no field reads", () => {
    const columns = headers.map((label, index) => ({ column: "ABCD"[index], label }));
    expect(unusedColumns(columns, { a: "mã trả hàng", b: "Giảm giá", c: " " }).map((c) => c.column)).toEqual([
      "B",
      "D",
    ]);
    expect(inFile("GIẢM GIÁ", headers)).toBe(true);
    expect(inFile("Thẻ", headers)).toBe(false);
  });
});
