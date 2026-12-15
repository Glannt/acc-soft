import { describe, expect, it } from "vitest";

import {
  batchStatusTone,
  policyLabel,
  fileTypeLabels,
  formatDate,
  formatDateTime,
  formatMoney,
  formatSignedMoney,
  formatNumber,
  fileNameDate,
  issueLocation,
  validationHeadline,
  invoiceStatusTone,
  paymentMethodLabels,
  recordTypeLabels,
  recordTypeTone,
} from "./format";

describe("formatMoney", () => {
  it("keeps missing amounts explicit", () => {
    expect(formatMoney(null)).toBe("—");
  });

  it("formats whole dong with Vietnamese grouping", () => {
    expect(formatMoney(1_498_000)).toContain("1.498.000");
    expect(formatMoney(1_498_000)).toContain("₫");
  });

  it("keeps negative amounts readable for returns", () => {
    expect(formatMoney(-149_000)).toContain("-");
    expect(formatMoney(-149_000)).toContain("149.000");
  });
});

describe("dates", () => {
  it("renders report dates as dd/mm/yyyy", () => {
    expect(formatDate("2026-12-03")).toBe("03/12/2026");
  });

  it("returns a dash for missing dates", () => {
    expect(formatDate(null)).toBe("—");
  });

  it("renders invoice timestamps in Vietnam time", () => {
    expect(formatDateTime("2026-12-03T19:46:28.797+07:00")).toBe("03/12/2026 19:46");
  });
});

describe("numbers", () => {
  it("formats counts without currency", () => {
    expect(formatNumber(325)).toBe("325");
  });
});

describe("labels and tones", () => {
  it("labels the two source file types", () => {
    expect(fileTypeLabels.DAILY_SUMMARY).toBe("Báo cáo cuối ngày");
    expect(fileTypeLabels.INVOICE_DETAIL).toBe("Chi tiết hóa đơn");
  });

  it("labels record types and payment methods", () => {
    expect(recordTypeLabels.RETURN).toBe("Trả hàng");
    expect(paymentMethodLabels.TRANSFER).toBe("Chuyển khoản");
  });

  it("uses distinct tones for invoice, return and payment rows", () => {
    expect(recordTypeTone("INVOICE")).toBe("info");
    expect(recordTypeTone("RETURN")).toBe("warn");
    expect(recordTypeTone("PAYMENT_METHOD")).toBe("ok");
  });

  it("marks cancelled invoices as danger", () => {
    expect(invoiceStatusTone("Đã hủy")).toBe("error");
    expect(invoiceStatusTone(null)).toBe("muted");
  });

  it("marks failed imports as danger", () => {
    expect(batchStatusTone("FAILED")).toBe("error");
    expect(batchStatusTone("COMPLETED")).toBe("ok");
  });
});

describe("fileNameDate", () => {
  it("reads d.m.yy from KiotViet export names as day before month", () => {
    expect(fileNameDate("BAO CAO CUOI NGAY 3.12.26.xls")).toBe("2026-12-03");
    expect(fileNameDate("HOA DON NGAY 3.12.26.xlsx")).toBe("2026-12-03");
    expect(fileNameDate("HOA DON NGAY 12.3.26.xlsx")).toBe("2026-03-12");
  });

  it("ignores folders and accepts four-digit years", () => {
    expect(fileNameDate("C:\\KiotViet\\BAO CAO CUOI NGAY 4.12.26.xls")).toBe("2026-12-04");
    expect(fileNameDate("/data/HOA DON NGAY 03.12.2026.xlsx")).toBe("2026-12-03");
  });

  it("returns null for names without a real date", () => {
    expect(fileNameDate("daily-summary.xls")).toBeNull();
    expect(fileNameDate("HOA DON NGAY 31.2.26.xlsx")).toBeNull();
    expect(fileNameDate("export v1.2.xlsx")).toBeNull();
  });
});

describe("validation summary", () => {
  const issue = {
    severity: "ERROR" as const,
    code: "INVALID_VALUE",
    sheet: "DanhSachChiTietHoaDon",
    row: 12,
    column: "Khách cần trả",
    message: "…",
  };

  it("locates an issue by sheet, row and column", () => {
    expect(issueLocation(issue)).toBe("DanhSachChiTietHoaDon · dòng 12 · cột Khách cần trả");
    expect(issueLocation({ ...issue, sheet: null, column: null })).toBe("dòng 12");
    expect(issueLocation({ ...issue, sheet: null, row: null, column: null })).toBe("Toàn tệp");
  });

  const report = {
    fileName: "HOA DON NGAY 3.12.26.xlsx",
    sheet: "DanhSachChiTietHoaDon",
    dataRows: 658,
    blankRows: 0,
    fileDate: "2026-12-03",
    errorCount: 0,
    warningCount: 0,
    importable: true,
    issues: [],
  };

  it("says a clean file is ready to import", () => {
    expect(validationHeadline(report)).toBe("Hợp lệ · 658 dòng dữ liệu sẵn sàng nhập");
  });

  it("mentions warnings without blocking", () => {
    expect(validationHeadline({ ...report, warningCount: 2 })).toBe(
      "Có thể nhập · 658 dòng dữ liệu · 2 cảnh báo cần xem lại",
    );
  });

  it("says the file is blocked when there are errors", () => {
    expect(
      validationHeadline({ ...report, importable: false, errorCount: 3, warningCount: 1 }),
    ).toBe("Chưa thể nhập · 3 lỗi cần sửa · 1 cảnh báo");
  });
});

describe("formatSignedMoney (WF-136)", () => {
  it("shows + for in, − for out, no sign for zero, — for missing", () => {
    expect(formatSignedMoney(2_000)).toEqual({ text: `+${formatMoney(2_000)}`, direction: "in" });
    expect(formatSignedMoney(-2_000)).toEqual({ text: `−${formatMoney(2_000)}`, direction: "out" });
    expect(formatSignedMoney(0)).toEqual({ text: formatMoney(0), direction: "zero" });
    expect(formatSignedMoney(null)).toEqual({ text: "—", direction: "none" });
  });
});

describe("policyLabel", () => {
  it("shows no change-request code, only the version number", () => {
    expect(policyLabel("CR-001/1")).toBe("Phiên bản quy tắc 1");
  });
  it("keeps any other text, and shows nothing for none", () => {
    expect(policyLabel("Quy tắc do bạn tạo")).toBe("Quy tắc do bạn tạo");
    expect(policyLabel(null)).toBe("");
  });
});
