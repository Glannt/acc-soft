import { describe, expect, it } from "vitest";

import {
  amountColumns,
  missingColumnsHint,
  cellText,
  emptySetDraft,
  fromSetDefinition,
  keyColumns,
  newComparison,
  setProblems,
  toSetDefinition,
} from "./reconcileSet";
import type { SchemaColumn } from "../types";

const col = (key: string, type: SchemaColumn["type"], label?: string): SchemaColumn => ({
  key,
  label,
  type,
  required: false,
  group_value: false,
});

const left = [col("invoice", "CODE", "Mã hóa đơn"), col("total", "MONEY", "Tổng tiền hàng"), col("qty", "QUANTITY")];
const right = [col("code", "CODE"), col("amount", "MONEY")];

describe("reconcile set drafts", () => {
  it("offers only text/code columns as keys and money/quantity columns to compare", () => {
    expect(keyColumns(left).map((c) => c.key)).toEqual(["invoice"]);
    expect(amountColumns(left).map((c) => c.key)).toEqual(["total", "qty"]);
  });

  it("requires a choice of summing on both sides and keys on both sides", () => {
    expect(setProblems(emptySetDraft(), left, right)).toEqual([
      "Chưa đặt tên cấu hình đối soát.",
      "Chọn cột khóa ở cả hai bên.",
      "Chọn cộng theo mã hay so từng dòng cho từng bên.",
    ]);
  });

  it("builds the CR-002 invoice ↔ report example and round-trips it", () => {
    const base = {
      ...emptySetDraft(),
      key: "hdct_bc",
      name: " HDCT ↔ BC ",
      keys: [{ left: "invoice", right: "code", trim: true, ignoreCase: false }],
      leftAggregation: "SUM_BY_KEY" as const,
      rightAggregation: "SUM_BY_KEY" as const,
    };
    const draft = { ...base, comparisons: [newComparison(base, left, right)] };
    expect(setProblems(draft, left, right)).toEqual([]);
    const stored = toSetDefinition(draft);
    expect(stored).toEqual({
      name: "HDCT ↔ BC",
      keys: [{ left: "invoice", right: "code", trim: true, ignore_case: false }],
      left_aggregation: "SUM_BY_KEY",
      right_aggregation: "SUM_BY_KEY",
      comparisons: [
        {
          id: "total",
          left: [{ column: "total", negate: false }],
          right: [{ column: "amount", negate: false }],
          blank_as: "UNKNOWN",
        },
      ],
    });
    expect(toSetDefinition(fromSetDefinition("hdct_bc", stored))).toEqual(stored);
    // A second comparison never reuses the id.
    expect(newComparison(draft, left, right).id).toBe("total_2");
  });

  it("refuses mixed money and quantity, duplicate ids and empty sides", () => {
    const draft = {
      ...emptySetDraft(),
      name: "X",
      keys: [{ left: "invoice", right: "code", trim: true, ignoreCase: false }],
      leftAggregation: "NONE" as const,
      rightAggregation: "NONE" as const,
      comparisons: [
        { id: "a", left: [{ column: "qty", negate: false }], right: [{ column: "amount", negate: false }], blankAsZero: false },
        { id: "a", left: [], right: [{ column: "amount", negate: false }], blankAsZero: false },
      ],
    };
    expect(setProblems(draft, left, right)).toEqual([
      "Có hai phép so trùng mã.",
      "Phép so “a”: không trộn cột tiền với cột số lượng.",
      "Phép so “a”: chọn cột ở cả hai bên.",
    ]);
  });

  it("shows blanks and invalid cells as such, never as 0", () => {
    expect(cellText({ kind: "MISSING" })).toBe("—");
    expect(cellText(null)).toBe("—");
    expect(cellText({ kind: "INVALID", value: "NOT_MONEY" })).toBe("không hợp lệ");
    expect(cellText({ kind: "DECIMAL", value: "1.5" })).toBe("1.5");
    expect(cellText({ kind: "MONEY", value: 0 })).not.toBe("—");
  });
});

describe("missingColumnsHint (WF-084)", () => {

  it("says why a file offers nothing to pick", () => {
    // Regression 06/12/2026: every column declared as text left the comparison list empty.
    expect(missingColumnsHint("HDCT", [col("ma", "TEXT"), col("tien", "TEXT")])).toBe(
      "Tệp HDCT chưa có cột Tiền hoặc Số lượng để so. Mở khai báo cột của tệp để chọn đúng kiểu.",
    );
    expect(missingColumnsHint("BC", [col("tien", "MONEY")])).toBe(
      "Tệp BC chưa có cột Chữ hoặc Mã để ghép. Mở khai báo cột của tệp để chọn đúng kiểu.",
    );
    expect(missingColumnsHint("BC", [])).toContain("cột Chữ hoặc Mã để ghép và cột Tiền hoặc Số lượng để so");
    expect(missingColumnsHint("HDCT", [col("ma", "CODE"), col("sl", "QUANTITY")])).toBeNull();
  });
});
