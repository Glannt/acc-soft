import { describe, expect, it } from "vitest";

import {
  DEFAULT_MISSING_SEVERITY,
  amountColumns,
  missingColumnsHint,
  cellText,
  signedCellText,
  emptySetDraft,
  fromSetDefinition,
  keyColumns,
  newComparison,
  newTextComparison,
  oneSidedCounts,
  setProblems,
  textColumns,
  toSetDefinition,
  newGroup,
  withComparisonId,
  withoutComparison,
} from "./reconcileSet";
import type { SchemaColumn } from "../types";

const col = (key: string, type: SchemaColumn["type"], label?: string): SchemaColumn => ({
  key,
  label,
  type,
  required: false,
});

const left = [
  col("invoice", "CODE", "Mã hóa đơn"),
  col("total", "MONEY", "Tổng tiền hàng"),
  col("qty", "QUANTITY"),
  col("tien_mat", "MONEY", "Tiền mặt"),
  col("label", "TEXT", "Nhãn phương thức"),
];
const right = [col("code", "CODE"), col("amount", "MONEY"), col("payment_group", "TEXT", "Nhóm thanh toán")];

describe("reconcile set drafts", () => {
  it("offers every column as a key (Tiền mặt included) and money/quantity columns to compare", () => {
    // WF-092 (CR-004 D-1): the key list is no longer filtered to Chữ / Mã.
    expect(keyColumns(left).map((c) => c.key)).toEqual(["invoice", "total", "qty", "tien_mat", "label"]);
    expect(keyColumns(left).map((c) => c.label)).toContain("Tiền mặt");
    expect(amountColumns(left).map((c) => c.key)).toEqual(["total", "qty", "tien_mat"]);
    expect(textColumns(left).map((c) => c.key)).toEqual(["invoice", "label"]);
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
        { id: "a", left: [{ column: "qty", negate: false }], right: [{ column: "amount", negate: false }], blankAsZero: false, text: null, report: null, label: "" },
        { id: "a", left: [], right: [{ column: "amount", negate: false }], blankAsZero: false, text: null, report: null, label: "" },
      ],
    };
    expect(setProblems(draft, left, right)).toEqual([
      "Có hai phép so trùng mã.",
      "Phép so “a”: không trộn cột tiền với cột số lượng.",
      "Phép so “a”: chọn cột ở cả hai bên.",
    ]);
  });

  it("builds a text comparison (WF-092) that only writes `text` when it is one", () => {
    const base = {
      ...emptySetDraft(),
      name: "HDCT ↔ BC",
      keys: [{ left: "invoice", right: "code", trim: true, ignoreCase: false }],
      leftAggregation: "NONE" as const,
      rightAggregation: "SUM_BY_KEY" as const,
    };
    const text = newTextComparison(base, left, right);
    expect(text).toEqual({
      id: "invoice",
      left: [{ column: "invoice", negate: false }],
      right: [{ column: "code", negate: false }],
      blankAsZero: false,
      text: { trim: true, ignoreCase: false },
      report: null,
      label: "",
    });
    const draft = {
      ...base,
      comparisons: [
        newComparison(base, left, right),
        {
          ...text,
          id: "pttt",
          left: [{ column: "label", negate: false }],
          right: [{ column: "payment_group", negate: false }],
          text: { trim: true, ignoreCase: true },
        },
      ],
    };
    expect(setProblems(draft, left, right)).toEqual([]);
    const stored = toSetDefinition(draft);
    expect(stored.comparisons[0]).not.toHaveProperty("text");
    expect(stored.comparisons[1]).toEqual({
      id: "pttt",
      left: [{ column: "label", negate: false }],
      right: [{ column: "payment_group", negate: false }],
      blank_as: "UNKNOWN",
      text: { trim: true, ignore_case: true },
    });
    expect(toSetDefinition(fromSetDefinition("x", stored))).toEqual(stored);
  });

  it("refuses a text comparison on money or with several columns", () => {
    const draft = {
      ...emptySetDraft(),
      name: "X",
      keys: [{ left: "tien_mat", right: "amount", trim: true, ignoreCase: false }],
      leftAggregation: "NONE" as const,
      rightAggregation: "NONE" as const,
      comparisons: [
        {
          id: "m",
          left: [{ column: "tien_mat", negate: false }],
          right: [{ column: "payment_group", negate: false }],
          blankAsZero: false,
          text: { trim: true, ignoreCase: false },
          report: null,
          label: "",
        },
        {
          id: "two",
          left: [
            { column: "label", negate: false },
            { column: "invoice", negate: false },
          ],
          right: [{ column: "payment_group", negate: false }],
          blankAsZero: false,
          text: { trim: true, ignoreCase: false },
          report: null,
          label: "",
        },
      ],
    };
    expect(setProblems(draft, left, right)).toEqual([
      "Phép so chữ “m”: chỉ so cột Chữ hoặc Mã.",
      "Phép so chữ “two”: mỗi bên đúng một cột.",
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
    // WF-092: a money column can be the key, so it is enough to ghép.
    expect(missingColumnsHint("BC", [col("tien", "MONEY")])).toBeNull();
    expect(missingColumnsHint("BC", [])).toContain("cột để ghép và cột Tiền hoặc Số lượng để so");
    expect(missingColumnsHint("HDCT", [col("ma", "CODE"), col("sl", "QUANTITY")])).toBeNull();
  });
});

describe("WF-104: báo đơn chỉ có ở một tệp", () => {
  const base = {
    ...emptySetDraft(),
    key: "s",
    name: "HDCT ↔ BC",
    keys: [{ left: "invoice", right: "code", trim: true, ignoreCase: false }],
    leftAggregation: "NONE" as const,
    rightAggregation: "SUM_BY_KEY" as const,
  };

  it("writes nothing while both sides are off, so older sets keep their content", () => {
    expect(toSetDefinition(base)).not.toHaveProperty("missing");
    expect(fromSetDefinition("s", toSetDefinition(base))).toMatchObject({ missingLeft: null, missingRight: null });
  });

  it("starts a ticked side at Cảnh báo and keeps the severity chosen", () => {
    expect(DEFAULT_MISSING_SEVERITY).toBe("WARNING");
    const stored = toSetDefinition({ ...base, missingLeft: "ERROR", missingRight: null });
    expect(stored.missing).toEqual({ left_only: "ERROR" });
    expect(toSetDefinition(fromSetDefinition("s", stored))).toEqual(stored);
    const both = toSetDefinition({ ...base, missingLeft: "INFO", missingRight: "WARNING" });
    expect(both.missing).toEqual({ left_only: "INFO", right_only: "WARNING" });
  });

  it("counts keys found on one side only, never keyless rows", () => {
    const row = (key: string, presence: "BOTH" | "LEFT_ONLY" | "RIGHT_ONLY") => ({
      key: [key],
      presence,
      left_rows: [],
      right_rows: [],
      left_duplicate: false,
      right_duplicate: false,
      comparisons: [],
      outcome: "INSUFFICIENT_DATA" as const,
    });
    const table = {
      rows: [row("HD1", "BOTH"), row("HD3", "LEFT_ONLY"), row("CHHD9", "RIGHT_ONLY"), row("CHHD8", "RIGHT_ONLY")],
      keyless_left: [7, 8],
      keyless_right: [9],
    };
    expect(oneSidedCounts(table)).toEqual({ leftOnly: 1, rightOnly: 2 });
  });
});

describe("signedCellText (WF-136)", () => {
  it("signs money and decimal differences without recomputing them", () => {
    expect(signedCellText({ kind: "MONEY", value: -500 }).direction).toBe("out");
    expect(signedCellText({ kind: "DECIMAL", value: "-1.5" })).toEqual({ text: "−1.5", direction: "out" });
    expect(signedCellText({ kind: "DECIMAL", value: "2" })).toEqual({ text: "+2", direction: "in" });
    expect(signedCellText({ kind: "DECIMAL", value: "-0.00" })).toEqual({ text: "0.00", direction: "zero" });
  });

  it("leaves missing and invalid cells unsigned", () => {
    expect(signedCellText(null)).toEqual({ text: "—", direction: "none" });
    expect(signedCellText({ kind: "MISSING" })).toEqual({ text: "—", direction: "none" });
    expect(signedCellText({ kind: "INVALID", value: "NOT_MONEY" })).toEqual({ text: "không hợp lệ", direction: "none" });
  });

  it("CR-022: writes a comparison's report only when on, and reads it back", () => {
    const base = {
      ...emptySetDraft(),
      name: "HDCT ↔ BC",
      keys: [{ left: "invoice", right: "code", trim: true, ignoreCase: false }],
      leftAggregation: "NONE" as const,
      rightAggregation: "NONE" as const,
    };
    const off = newComparison(base, left, right);
    const on = { ...off, id: "bao", report: "WARNING" as const };
    const definition = toSetDefinition({ ...base, comparisons: [off, on] });
    expect("report" in definition.comparisons[0]).toBe(false);
    expect(definition.comparisons[1].report).toBe("WARNING");
    expect(fromSetDefinition("k", definition).comparisons.map((c) => c.report)).toEqual([null, "WARNING"]);
  });
});

describe("comparison groups (CR-029)", () => {
  const comparison = (id: string) => ({
    id,
    left: [{ column: "a", negate: false }],
    right: [{ column: "b", negate: false }],
    blankAsZero: false,
    text: null,
    report: null,
    label: "",
  });
  const draft = () => ({
    ...emptySetDraft(),
    name: "Thử",
    comparisons: [comparison("tien"), comparison("no")],
    groups: [
      { id: "nhom_1", name: "Tiền", comparisons: ["tien"], report: null },
      { id: "nhom_2", name: "Cả hai", comparisons: ["tien", "no"], report: "WARNING" as const },
    ],
  });

  it("a renamed comparison stays in its groups; a removed one leaves them", () => {
    const renamed = withComparisonId(draft(), 0, "tien_hang");
    expect(renamed.groups.map((g) => g.comparisons)).toEqual([["tien_hang"], ["tien_hang", "no"]]);
    const removed = withoutComparison(draft(), 0);
    expect(removed.groups.map((g) => g.comparisons)).toEqual([[], ["no"]]);
    // The emptied group is reported, not dropped.
    expect(setProblems({ ...draft(), ...removed }, [], [])).toContain("Nhóm “Tiền” chưa có phép so nào.");
  });

  it("round-trips groups and labels; a set without them writes neither", () => {
    const withLabel = { ...draft(), comparisons: [{ ...comparison("tien"), label: " Tiền hàng " }, comparison("no")] };
    const definition = toSetDefinition(withLabel);
    expect(definition.comparisons[0].label).toBe("Tiền hàng");
    expect(definition.groups).toEqual([
      { id: "nhom_1", name: "Tiền", comparisons: ["tien"] },
      { id: "nhom_2", name: "Cả hai", comparisons: ["tien", "no"], report: "WARNING" },
    ]);
    expect(fromSetDefinition("k", definition).groups).toEqual(withLabel.groups);
    const plain = toSetDefinition({ ...draft(), groups: [] });
    expect("groups" in plain || "label" in plain.comparisons[0]).toBe(false);
    expect(newGroup(draft()).id).toBe("nhom_3");
  });
});
