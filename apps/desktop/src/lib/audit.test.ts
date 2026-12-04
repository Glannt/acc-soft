import { describe, expect, it } from "vitest";

import {
  findingLocation,
  nextStatuses,
  parseKeywords,
  reviewStatusLabels,
  reviewStatusTone,
  ruleLabel,
  ruleStep,
  ruleSummary,
  severityTone,
  statusNeedsNote,
} from "./audit";
import type { Finding } from "../types";

const finding = (overrides: Partial<Finding>): Finding => ({
  id: "f1",
  status: "OPEN",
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

describe("review status", () => {
  it("uses the spec's Vietnamese names", () => {
    expect(reviewStatusLabels.OPEN).toBe("Mới phát hiện");
    expect(reviewStatusLabels.REVIEWED).toBe("Đang xác minh");
    expect(reviewStatusLabels.RESOLVED).toBe("Đã xử lý");
    expect(reviewStatusLabels.IGNORED).toBe("Không phải sai lệch");
  });

  it("offers every other status as the next step", () => {
    expect(nextStatuses("OPEN")).toEqual(["REVIEWED", "RESOLVED", "IGNORED"]);
    expect(nextStatuses("RESOLVED")).toEqual(["OPEN", "REVIEWED", "IGNORED"]);
  });

  it("asks for a note before closing, like the backend", () => {
    expect(statusNeedsNote("RESOLVED")).toBe(true);
    expect(statusNeedsNote("IGNORED")).toBe(true);
    expect(statusNeedsNote("REVIEWED")).toBe(false);
  });

  it("colours open findings as attention and closed ones as calm", () => {
    expect(reviewStatusTone("OPEN")).toBe("accent");
    expect(reviewStatusTone("RESOLVED")).toBe("teal");
    expect(reviewStatusTone("IGNORED")).toBe("muted");
  });
});

describe("parseKeywords", () => {
  it("splits on commas and new lines and drops empty entries", () => {
    expect(parseKeywords("SALE, xả kho\n\nKM ,")).toEqual(["SALE", "xả kho", "KM"]);
  });
});

describe("ruleLabel for pairs the user added", () => {
  it("uses the finding title when the code is not built in", () => {
    expect(ruleLabel("NO01", "Ghi nợ lệch giữa báo cáo cuối ngày và chi tiết hóa đơn")).toBe(
      "Ghi nợ lệch giữa báo cáo cuối ngày và chi tiết hóa đơn",
    );
    expect(ruleLabel("BC05", "bất kỳ")).toBe("Lệch thực thu");
  });
});

describe("ruleStep", () => {
  it("places each rule in its workflow step", () => {
    expect(ruleStep("DG06")).toBe(1);
    expect(ruleStep("DG01")).toBe(1);
    expect(ruleStep("BC01")).toBe(2);
    expect(ruleStep("NO01")).toBe(2);
    expect(ruleStep("RT01")).toBe(4);
    expect(ruleStep("SOURCE_MISSING")).toBe(0);
    expect(ruleLabel("RT01")).toBe("Đơn trả chưa khớp đơn bán");
  });
});
