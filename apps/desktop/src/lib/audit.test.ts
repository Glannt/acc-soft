import { describe, expect, it } from "vitest";

import { findingLocation, ruleLabel, ruleSummary, severityTone } from "./audit";
import type { Finding } from "../types";

const finding = (overrides: Partial<Finding>): Finding => ({
  ruleCode: "DG06",
  severity: "ERROR",
  title: "t",
  message: "m",
  invoiceCode: "HD300381",
  dailyRows: [],
  detailRows: [9],
  productName: "DẦU VÀNG EAGLE BRAND 24ML SALE",
  expected: null,
  actual: null,
  difference: null,
  ...overrides,
});

describe("audit labels", () => {
  it("names every CR-001 rule in Vietnamese", () => {
    expect(ruleLabel("DG06")).toBe("SALE vẫn giảm giá dòng");
    expect(ruleLabel("DG01")).toBe("Giảm cả dòng lẫn hóa đơn");
    expect(ruleLabel("BC01")).toBe("Thiếu hóa đơn ở một nguồn");
    expect(ruleLabel("BC05")).toBe("Lệch thực thu");
    expect(ruleLabel("XYZ")).toBe("XYZ");
  });

  it("locates a finding in both files", () => {
    expect(findingLocation(finding({}))).toBe("Chi tiết: dòng 9");
    expect(findingLocation(finding({ dailyRows: [127, 288], detailRows: [198] }))).toBe(
      "Báo cáo: dòng 127, 288 · Chi tiết: dòng 198",
    );
    expect(findingLocation(finding({ detailRows: [] }))).toBe("—");
  });

  it("uses danger for errors and muted for information", () => {
    expect(severityTone("ERROR")).toBe("danger");
    expect(severityTone("WARNING")).toBe("amber");
    expect(severityTone("INFO")).toBe("muted");
  });

  it("counts findings per rule, errors first", () => {
    const summary = ruleSummary([
      finding({}),
      finding({ detailRows: [3] }),
      finding({ ruleCode: "BC01", severity: "INFO" }),
      finding({ ruleCode: "DG01" }),
    ]);
    expect(summary).toEqual([
      { ruleCode: "DG06", label: "SALE vẫn giảm giá dòng", errors: 2, total: 2 },
      { ruleCode: "DG01", label: "Giảm cả dòng lẫn hóa đơn", errors: 1, total: 1 },
      { ruleCode: "BC01", label: "Thiếu hóa đơn ở một nguồn", errors: 0, total: 1 },
    ]);
  });
});
