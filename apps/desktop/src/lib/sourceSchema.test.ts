import { describe, expect, it } from "vitest";

import {
  blankColumn,
  methodsOf,
  columnsFromInspection,
  draftProblems,
  emptyDraft,
  fromDefinition,
  includedState,
  keyFromLabel,
  mergeInspection,
  setAllIncluded,
  toDefinition,
} from "./sourceSchema";
import type { WorkbookColumns } from "../types";

const headers: WorkbookColumns = {
  fileName: "HOA DON.xlsx",
  sheet: "Sheet1",
  headerRow: 1,
  firstDataRow: 2,
  truncated: false,
  columns: [
    { letter: "A", label: "Mã hóa đơn", examples: [], suggestedType: "CODE" },
    { letter: "B", label: "Giảm giá %", examples: [], suggestedType: "PERCENT" },
    { letter: "C", label: "Đơn giá", examples: [], suggestedType: null },
    { letter: "D", label: "Mã  hóa đơn", examples: [], suggestedType: "CODE" },
  ],
};

/** An end-of-day report: no header row, letters with example values. */
const report: WorkbookColumns = {
  fileName: "BAO CAO.xls",
  sheet: "EndOfDayDocumentLC",
  headerRow: null,
  firstDataRow: 12,
  truncated: false,
  columns: [
    { letter: "B", label: null, examples: ["HD1", "HD2"], suggestedType: "TEXT" },
    { letter: "M", label: null, examples: ["125000"], suggestedType: null },
  ],
};

describe("keyFromLabel", () => {
  it("turns Vietnamese labels into identifiers", () => {
    expect(keyFromLabel("Mã hóa đơn")).toBe("ma_hoa_don");
    expect(keyFromLabel("Giảm giá %")).toBe("giam_gia");
    expect(keyFromLabel("Đơn giá")).toBe("don_gia");
    expect(keyFromLabel("123 Số")).toBe("c_123_so");
    expect(keyFromLabel("%%%")).toBe("cot");
  });

  it("never repeats a taken key and keeps the length limit", () => {
    expect(keyFromLabel("Mã hóa đơn", new Set(["ma_hoa_don"]))).toBe("ma_hoa_don_2");
    expect(keyFromLabel("a".repeat(60)).length).toBe(40);
    expect(keyFromLabel("a".repeat(60), new Set(["a".repeat(40)])).length).toBe(40);
  });
});

describe("schema drafts", () => {
  it("lists every column unticked with its suggested type, or none, and unique keys", () => {
    const columns = columnsFromInspection(headers);
    expect(columns.map((c) => [c.letter, c.key, c.include, c.type, c.suggested])).toEqual([
      ["A", "ma_hoa_don", false, "CODE", true],
      ["B", "giam_gia", false, "PERCENT", true],
      ["C", "don_gia", false, "", false],
      ["D", "ma_hoa_don_2", false, "CODE", true],
    ]);
  });

  it("takes the detected layout for a new draft, with example values", () => {
    const fresh = mergeInspection(emptyDraft(), report);
    expect([fresh.mode, fresh.firstDataRow]).toEqual(["POSITION", 12]);
    expect(fresh.columns.map((c) => [c.letter, c.key, c.examples])).toEqual([
      ["B", "cot_b", ["HD1", "HD2"]],
      ["M", "cot_m", ["125000"]],
    ]);
    expect(mergeInspection(emptyDraft(), headers).mode).toBe("HEADER");
  });

  it("keeps choices when another file is chosen and only adds new columns", () => {
    const first = mergeInspection(emptyDraft(), report);
    first.columns[1] = { ...first.columns[1], include: true, type: "MONEY", suggested: false, label: "Tổng" };
    const again = mergeInspection(first, {
      ...report,
      columns: [...report.columns, { letter: "U", label: null, examples: ["5"], suggestedType: null }],
    });
    expect(again.columns.map((c) => [c.letter, c.include, c.type, c.label])).toEqual([
      ["B", false, "TEXT", ""],
      ["M", true, "MONEY", "Tổng"],
      ["U", false, "", ""],
    ]);
  });

  it("ticks or unticks every column with one box", () => {
    const columns = columnsFromInspection(headers);
    expect(includedState(columns)).toBe("none");
    expect(includedState(setAllIncluded(columns, true))).toBe("all");
    expect(includedState([{ ...columns[0], include: true }, columns[1]])).toBe("some");
    expect(setAllIncluded(columns, true).every((c) => c.include)).toBe(true);
  });

  it("blocks saving while a used column has no type", () => {
    const columns = columnsFromInspection(headers).map((c) => ({ ...c, include: c.letter !== "D" }));
    const draft = { ...emptyDraft(), key: "hdct", name: "HĐ", code: "HDCT", columns };
    expect(draftProblems(draft)).toEqual(["Chưa chọn kiểu cho cột: Đơn giá."]);
    columns[2] = { ...columns[2], type: "MONEY" };
    expect(draftProblems({ ...draft, columns })).toEqual([]);
  });

  it("stores only ticked columns, by label or by letter", () => {
    const columns = columnsFromInspection(headers);
    columns[0] = { ...columns[0], include: true, type: "CODE", required: true };
    columns[2] = { ...columns[2], include: true, type: "MONEY" };
    const draft = { ...emptyDraft(), key: "hdct", name: " Hóa đơn ", code: "hdct", columns };

    expect(toDefinition(draft)).toEqual({
      name: "Hóa đơn",
      code: "HDCT",
      sheet: { kind: "FIRST" },
      layout: { kind: "HEADER", header_row: null },
      columns: [
        { key: "ma_hoa_don", label: "Mã hóa đơn", type: "CODE", required: true },
        { key: "don_gia", label: "Đơn giá", type: "MONEY", required: false },
      ],
    });

    const byLetter = toDefinition({
      ...draft,
      mode: "POSITION",
      firstDataRow: 3,
      columns: [{ ...blankColumn("b"), key: "amount", type: "MONEY" }],
    });
    expect(byLetter.layout).toEqual({ kind: "POSITION", first_data_row: 3 });
    expect(byLetter.columns).toEqual([
      { key: "amount", letter: "B", type: "MONEY", required: false },
    ]);

    const preset = toDefinition({ ...draft, mode: "KIOTVIET_DAILY_REPORT" });
    expect(preset.columns).toEqual([]);
  });

  it("round-trips a stored version and keeps choices when a new sample is read", () => {
    const columns = columnsFromInspection(headers).map((c, i) => ({ ...c, include: i === 0 }));
    const draft = { ...emptyDraft(), key: "hdct", name: "HĐ", code: "HDCT", columns };
    const stored = toDefinition(draft);
    const back = fromDefinition("hdct", stored);
    expect(toDefinition(back)).toEqual(stored);

    const merged = mergeInspection(back, headers).columns;
    expect(merged.map((c) => [c.label, c.include])).toEqual([
      ["Mã hóa đơn", true],
      ["Giảm giá %", false],
      ["Đơn giá", false],
      ["Mã  hóa đơn", false],
    ]);
    expect(new Set(merged.map((c) => c.key)).size).toBe(merged.length);
  });

  it("explains what blocks saving", () => {
    expect(draftProblems(emptyDraft())).toEqual([
      "Chưa đặt tên tệp.",
      "Mã ngắn gồm 1–10 chữ in hoa hoặc số, ví dụ HDCT.",
      "Chưa chọn cột nào.",
    ]);
    const position = {
      ...emptyDraft(),
      name: "Tệp",
      code: "T1",
      mode: "POSITION" as const,
      columns: [
        { ...blankColumn(""), key: "a" },
        { ...blankColumn("B"), key: "a" },
      ],
    };
    expect(draftProblems(position)).toEqual([
      "Chưa chọn kiểu cho cột: a, B.",
      "Có hai cột trùng khóa.",
      "Mỗi cột cần chữ cột, ví dụ A, B, AA.",
    ]);
    expect(draftProblems({ ...emptyDraft(), name: "BC", code: "BC", mode: "KIOTVIET_DAILY_REPORT" })).toEqual([]);
  });
});

describe("CR-038: payment-method labels typed in the schema", () => {
  const defaults = ["TM", "CK", "Ví", "Thẻ", "Khác"];
  it("keeps the defaults as no list, so the stored schema does not change", () => {
    expect(methodsOf(" TM, CK,Ví , Thẻ, Khác ", defaults)).toBeNull();
  });
  it("trims, drops blanks and repeats, keeps the order", () => {
    expect(methodsOf("TM, CK, , Điểm, CK", defaults)).toEqual(["TM", "CK", "Điểm"]);
  });
  it("an empty list stays empty, for the core to refuse", () => {
    expect(methodsOf(" , ", defaults)).toEqual([]);
  });
});
