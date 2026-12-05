import { describe, expect, it } from "vitest";

import {
  blankColumn,
  columnsFromHeaders,
  draftProblems,
  emptyDraft,
  fromDefinition,
  keyFromLabel,
  mergeHeaders,
  toDefinition,
} from "./sourceSchema";
import type { WorkbookHeaders } from "../types";

const headers: WorkbookHeaders = {
  fileName: "HOA DON.xlsx",
  sheet: "Sheet1",
  headerRow: 1,
  columns: [
    { column: "A", label: "Mã hóa đơn" },
    { column: "B", label: "Giảm giá %" },
    { column: "C", label: "Đơn giá" },
    { column: "D", label: "Mã  hóa đơn" },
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
  it("lists every header cell unticked as text, with unique keys", () => {
    const columns = columnsFromHeaders(headers);
    expect(columns.map((c) => [c.letter, c.key, c.include, c.type])).toEqual([
      ["A", "ma_hoa_don", false, "TEXT"],
      ["B", "giam_gia", false, "TEXT"],
      ["C", "don_gia", false, "TEXT"],
      ["D", "ma_hoa_don_2", false, "TEXT"],
    ]);
  });

  it("stores only ticked columns, by label or by letter", () => {
    const columns = columnsFromHeaders(headers);
    columns[0] = { ...columns[0], include: true, type: "CODE", required: true, groupKey: true };
    columns[2] = { ...columns[2], include: true, type: "MONEY", groupValue: true };
    const draft = { ...emptyDraft(), key: "hdct", name: " Hóa đơn ", code: "hdct", columns };

    expect(toDefinition(draft)).toEqual({
      name: "Hóa đơn",
      code: "HDCT",
      sheet: { kind: "FIRST" },
      layout: { kind: "HEADER", header_row: null },
      columns: [
        { key: "ma_hoa_don", label: "Mã hóa đơn", type: "CODE", required: true, group_value: false },
        { key: "don_gia", label: "Đơn giá", type: "MONEY", required: false, group_value: true },
      ],
      group_key: ["ma_hoa_don"],
    });

    const byLetter = toDefinition({
      ...draft,
      mode: "POSITION",
      firstDataRow: 3,
      columns: [{ ...blankColumn("b"), key: "amount", type: "MONEY" }],
    });
    expect(byLetter.layout).toEqual({ kind: "POSITION", first_data_row: 3 });
    expect(byLetter.columns).toEqual([
      { key: "amount", letter: "B", type: "MONEY", required: false, group_value: false },
    ]);

    const preset = toDefinition({ ...draft, mode: "KIOTVIET_DAILY_REPORT" });
    expect([preset.columns, preset.group_key]).toEqual([[], []]);
  });

  it("round-trips a stored version and keeps choices when a new sample is read", () => {
    const columns = columnsFromHeaders(headers).map((c, i) => ({ ...c, include: i === 0 }));
    const draft = { ...emptyDraft(), key: "hdct", name: "HĐ", code: "HDCT", columns };
    const stored = toDefinition(draft);
    const back = fromDefinition("hdct", stored);
    expect(toDefinition(back)).toEqual(stored);

    const merged = mergeHeaders(back.columns, headers);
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
        { ...blankColumn(""), key: "a", groupValue: true },
        { ...blankColumn("B"), key: "a" },
      ],
    };
    expect(draftProblems(position)).toEqual([
      "Có hai cột trùng khóa.",
      "Mỗi cột cần chữ cột, ví dụ A, B, AA.",
      "Có cột “giá trị của nhóm” nhưng chưa chọn cột nhóm.",
    ]);
    expect(draftProblems({ ...emptyDraft(), name: "BC", code: "BC", mode: "KIOTVIET_DAILY_REPORT" })).toEqual([]);
  });
});
