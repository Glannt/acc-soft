import { describe, expect, it } from "vitest";

import {
  isColumnLetter,
  messageLines,
  newPair,
  pairFormula,
  sameDefinition,
  versionLabel,
} from "./mapping";
import type { ComparisonPair, MappingCatalog } from "../types";

const catalog: MappingCatalog = {
  dailyFields: [],
  invoiceFields: [],
  reportFields: [
    { key: "net_revenue", label: "Doanh thu", required: false, level: "" },
    { key: "other_income", label: "Thu khác", required: false, level: "" },
    { key: "discount", label: "Giảm giá", required: false, level: "" },
  ],
  detailFields: [{ key: "payable", label: "Khách cần trả", required: false, level: "" }],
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
  it("reads a pair as a sentence of the report sum against the detail field", () => {
    const formula = pairFormula(
      pair("BC04", {
        report: [
          { field: "net_revenue", negate: false },
          { field: "other_income", negate: false },
        ],
      }),
      catalog,
    );
    expect(formula).toBe("Doanh thu + Thu khác = Khách cần trả");
  });

  it("shows a negated term with a minus sign", () => {
    expect(pairFormula(pair("BC03", { report: [{ field: "discount", negate: true }] }), catalog)).toBe(
      "− Giảm giá = Khách cần trả",
    );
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
