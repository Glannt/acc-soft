import { describe, expect, it } from "vitest";

import { pageLabel, sourceCellText } from "./sourceRows";

describe("sourceCellText", () => {
  it("shows typed values, raw text of invalid cells and a dash for nothing", () => {
    expect(sourceCellText({ raw: "500000", value: { kind: "MONEY", value: 500000 }, column: "C" })).toBe(
      "500.000 ₫",
    );
    expect(sourceCellText({ raw: "HD1", value: { kind: "TEXT", value: "HD1" }, column: "A" })).toBe("HD1");
    expect(sourceCellText({ raw: "abc", value: { kind: "INVALID", value: "NOT_MONEY" }, column: "C" })).toBe(
      "abc (không hợp lệ)",
    );
    expect(sourceCellText({ raw: null, value: { kind: "MISSING" }, column: "C" })).toBe("—");
    expect(sourceCellText(undefined)).toBe("—");
  });
});

describe("pageLabel", () => {
  it("counts rows from one", () => {
    expect(pageLabel(0, 50, 312)).toBe("Dòng 1–50 / 312");
    expect(pageLabel(300, 12, 312)).toBe("Dòng 301–312 / 312");
    expect(pageLabel(0, 0, 0)).toBe("Không có dòng");
  });
});
