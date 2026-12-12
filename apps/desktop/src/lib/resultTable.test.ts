import { describe, expect, it } from "vitest";

import { cellText } from "./reconcileSet";
import {
  codeChoices,
  NO_FILTER,
  checkItemFromPreview,
  checkMark,
  filterRows,
  groupChecks,
  isMismatch,
  presenceLabel,
  ruleMark,
  shownComparisons,
  sourceLine,
  truthMark,
} from "./resultTable";
import type { CheckItem } from "./resultTable";
import type { CellValue, CheckRow, CriteriaSetDefinition, ReconcileRow, Truth } from "../types";

const money = (value: number): CellValue => ({ kind: "MONEY", value });

function row(key: string, truths: Truth[], extra: Partial<ReconcileRow> = {}): ReconcileRow {
  return {
    key: [key],
    presence: "BOTH",
    left_rows: [2],
    right_rows: [3],
    left_duplicate: false,
    right_duplicate: false,
    comparisons: truths.map((truth, i) => ({
      id: ["tong", "pttt"][i],
      left: money(100),
      right: money(100),
      difference: money(0),
      truth,
    })),
    outcome: "FULL_MATCH",
    ...extra,
  };
}

const rows = [
  row("HD1", ["TRUE", "TRUE"]),
  row("HD2", ["FALSE", "TRUE"]),
  row("HD3", ["UNKNOWN", "FALSE"]),
  row("HD4", ["UNKNOWN", "UNKNOWN"], { presence: "LEFT_ONLY", right_rows: [] }),
  row("HD5", ["TRUE", "TRUE"], { right_duplicate: true, right_rows: [3, 4] }),
];
const keys = (list: ReconcileRow[]) => list.map((r) => r.key[0]);

describe("truthMark: colour and symbol per outcome", () => {
  it("is green ✓ for true, red ✗ for false, grey ? for unknown, always with words", () => {
    expect(truthMark("TRUE")).toEqual({ symbol: "✓", tone: "ok", label: "Khớp" });
    expect(truthMark("FALSE")).toEqual({ symbol: "✗", tone: "error", label: "Lệch" });
    expect(truthMark("UNKNOWN")).toEqual({ symbol: "?", tone: "muted", label: "Chưa đủ dữ liệu" });
  });

  it("reads a rule the other way round: true means the record fails it", () => {
    expect(ruleMark("TRUE").symbol).toBe("✗");
    expect(ruleMark("TRUE").tone).toBe("error");
    expect(ruleMark("FALSE").symbol).toBe("✓");
    expect(ruleMark("UNKNOWN").symbol).toBe("?");
  });

  it("marks a checked record: ? without data, ✗ with a finding, ✓ otherwise", () => {
    expect(checkMark("INSUFFICIENT_DATA", "INFO").symbol).toBe("?");
    expect(checkMark("FULL_MATCH", "ERROR").symbol).toBe("✗");
    expect(checkMark("NO_MATCH", null).symbol).toBe("✓");
    expect(checkMark(null, "WARNING").tone).toBe("error");
  });
});

describe("filterRows", () => {
  it("keeps every row with no filter on", () => {
    expect(keys(filterRows(rows, NO_FILTER))).toEqual(["HD1", "HD2", "HD3", "HD4", "HD5"]);
  });

  it("chỉ đơn lệch: a key with at least one ✗", () => {
    expect(keys(filterRows(rows, { ...NO_FILTER, mismatchOnly: true }))).toEqual(["HD2", "HD3"]);
  });

  it("theo phép so: the mismatch is read on that comparison only, and only its cells show", () => {
    const filter = { ...NO_FILTER, mismatchOnly: true, comparison: "pttt" };
    expect(keys(filterRows(rows, filter))).toEqual(["HD3"]);
    expect(shownComparisons(rows[2], filter).map((c) => c.id)).toEqual(["pttt"]);
    expect(isMismatch(rows[1], "tong")).toBe(true);
    expect(isMismatch(rows[1], "pttt")).toBe(false);
  });

  it("chỉ có ở một tệp: keys missing on a side", () => {
    expect(keys(filterRows(rows, { ...NO_FILTER, oneSided: true }))).toEqual(["HD4"]);
  });

  it("mã trùng: keys repeated on a side", () => {
    expect(keys(filterRows(rows, { ...NO_FILTER, duplicates: true }))).toEqual(["HD5"]);
  });

  it("filters combine with and", () => {
    expect(filterRows(rows, { ...NO_FILTER, mismatchOnly: true, duplicates: true })).toEqual([]);
  });
});

describe("money is shown exactly as the core gives it", () => {
  it("formats whole VND integers without rounding", () => {
    expect(cellText(money(1_234_567))).toContain("1.234.567");
    expect(cellText(money(-20_000))).toContain("20.000");
    expect(cellText(money(-20_000))).toContain("-");
    expect(cellText(money(9_007_199_254_740_991))).toContain("9.007.199.254.740.991");
  });

  it("keeps a decimal string and a text value as given", () => {
    expect(cellText({ kind: "DECIMAL", value: "1.50" })).toBe("1.50");
    expect(cellText({ kind: "TEXT", value: "tm " })).toBe("tm ");
    expect(cellText({ kind: "INVALID", value: "x" })).toBe("không hợp lệ");
  });
});

describe("source rows", () => {
  it("names the file, sheet and rows, or says none", () => {
    expect(sourceLine({ fileName: "a.xlsx", sheet: "Sheet1", rows: [2, 3] })).toBe("a.xlsx · trang Sheet1 · dòng 2, 3");
    expect(sourceLine({ fileName: "b.xls", sheet: "S", rows: [] })).toBe("b.xls · trang S · không có dòng");
    expect(presenceLabel(rows[3], "HDCT", "BC")).toBe("Chỉ HDCT");
    expect(presenceLabel(rows[0], "HDCT", "BC")).toBe("Cả hai");
  });
});

describe("check results by order", () => {
  const item = (label: string, extra: Partial<CheckItem>): CheckItem => ({
    label,
    outcome: "FULL_MATCH",
    severity: null,
    failed: [],
    sources: [],
    ...extra,
  });

  it("merges two checks on one order: every failing rule, every row, the most severe level", () => {
    const grouped = groupChecks([
      item("HD2", {
        severity: "WARNING",
        failed: [{ name: "R1", message: "Cần xác minh với chứng từ nguồn" }],
        sources: [{ fileName: "a.xlsx", sheet: "S", rows: [4] }],
      }),
      item("HD7", { severity: "INFO" }),
      item("HD2", {
        severity: "ERROR",
        failed: [{ name: "Lệch", message: "Chênh lệch cần kiểm tra" }],
        sources: [
          { fileName: "a.xlsx", sheet: "S", rows: [5, 4] },
          { fileName: "b.xls", sheet: "T", rows: [16] },
        ],
      }),
    ]);
    expect(grouped.map((g) => g.label)).toEqual(["HD2", "HD7"]);
    expect(grouped[0].severity).toBe("ERROR");
    expect(grouped[0].failed.map((f) => f.name)).toEqual(["R1", "Lệch"]);
    expect(grouped[0].sources).toEqual([
      { fileName: "a.xlsx", sheet: "S", rows: [4, 5] },
      { fileName: "b.xls", sheet: "T", rows: [16] },
    ]);
  });

  it("keeps ? when any part of an order lacked data", () => {
    const grouped = groupChecks([item("HD1", {}), item("HD1", { outcome: "INSUFFICIENT_DATA" })]);
    expect(grouped).toHaveLength(1);
    expect(grouped[0].outcome).toBe("INSUFFICIENT_DATA");
  });

  it("lists a preview row's failing rules with their own messages", () => {
    const definition: CriteriaSetDefinition = {
      name: "SALE",
      criteria: [{ id: "c1", column: "x", test: { op: "HAS_VALUE" }, on_missing: "UNKNOWN" }],
      combination: {
        kind: "RULES",
        rules: [
          { id: "r1", name: "R1", expr: { op: "CRITERION", id: "c1" }, message: "Tin nhắn 1", severity: "ERROR" },
          { id: "r2", name: "R2", expr: { op: "CRITERION", id: "c1" }, message: "Tin nhắn 2", severity: "INFO" },
        ],
      },
      severity: {},
      message: "Cần xác minh với chứng từ nguồn",
    };
    const previewRow: CheckRow = {
      label: "HD1",
      rows: [2, 3],
      group: ["HD1"],
      criteria: [["c1", "TRUE"]],
      rules: [
        ["r1", "FALSE"],
        ["r2", "TRUE"],
      ],
      outcome: "FULL_MATCH",
      severity: "INFO",
      sources: [{ fileName: "a.xlsx", sheet: "S", rows: [2, 3] }],
    };
    const result = checkItemFromPreview(previewRow, definition);
    expect(result.failed).toEqual([{ name: "R2", message: "Tin nhắn 2" }]);
    expect(result.truths?.map((t) => [t.name, t.text])).toEqual([
      ["c1", "Đúng"],
      ["Luật r1", "Đạt"],
      ["Luật r2", "Không đạt"],
    ]);
    expect(result.sources[0].rows).toEqual([2, 3]);

    const plain = { ...definition, combination: { kind: "EXPRESSION" as const, expr: { op: "CRITERION" as const, id: "c1" } } };
    const flagged = checkItemFromPreview({ ...previewRow, rules: undefined, severity: "ERROR" }, plain);
    expect(flagged.failed).toEqual([{ name: "", message: "Cần xác minh với chứng từ nguồn" }]);
    expect(checkItemFromPreview({ ...previewRow, rules: undefined, severity: null }, plain).failed).toEqual([]);
  });
});

describe("codeChoices (owner 11/12/2026)", () => {
  it("names a reconciliation table's codes in Vietnamese; other columns have none", () => {
    expect(codeChoices("presence", "HDCT", "BC")?.map((c) => c.label)).toEqual([
      "Có ở cả hai tệp",
      "Chỉ có ở HDCT",
      "Chỉ có ở BC",
    ]);
    expect(codeChoices("nhom_1_outcome", "HDCT", "BC")?.[0]).toEqual({ value: "FULL_MATCH", label: "Khớp hết" });
    expect(codeChoices("tong_result", "HDCT", "BC")?.map((c) => c.value)).toEqual(["TRUE", "FALSE", "UNKNOWN"]);
    expect(codeChoices("tong_left", "HDCT", "BC")).toBeNull();
  });
});
