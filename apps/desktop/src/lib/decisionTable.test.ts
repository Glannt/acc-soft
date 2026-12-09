import { describe, expect, it } from "vitest";

import { cellOf, cellTest, emptyCell, optionsFor } from "./cells";
import {
  SEED_OPTIONS,
  criteriaProblems,
  emptyCriteriaDraft,
  fromCriteriaDefinition,
  toCriteriaDefinition,
} from "./criteriaSet";
import type { CriteriaDraft } from "./criteriaSet";
import { DEFAULT_ROW_MESSAGE, columnLabel, emptyExpr, emptyTable, newTableColumn, newTableRow } from "./decisionTable";
import type { TableDraft } from "./decisionTable";
import type { CriteriaTest, SchemaColumn } from "../types";

const col = (key: string, label: string, type: SchemaColumn["type"]): SchemaColumn => ({
  key,
  label,
  type,
  required: false,
  group_value: false,
});

const report = [
  col("document_code", "Mã chứng từ", "CODE"),
  col("staff_name", "Nhân viên", "TEXT"),
  col("paid_amount", "Thực thu", "MONEY"),
  col("debt_amount", "Ghi nợ", "MONEY"),
  col("total", "Tổng tiền", "MONEY"),
];

/** DT- (Ghi nợ ≠ 0, Thực thu = 0) and DN- (Thực thu ≠ 0, Ghi nợ = 0). */
const staffTable = (): TableDraft => ({
  keyColumn: "staff_name",
  columns: [
    { id: "c1", column: "debt_amount", expr: null, onMissing: "", quantifier: "ANY_LINE" },
    { id: "c2", column: "paid_amount", expr: null, onMissing: "", quantifier: "ANY_LINE" },
  ],
  rows: [
    {
      id: "r1",
      priority: "10",
      name: "Đơn ghi nợ",
      key: { ...emptyCell("STARTS_WITH"), text: "DT-" },
      cells: { c1: { ...emptyCell("CMP_NE"), text: "0" }, c2: { ...emptyCell("CMP_EQ"), text: "0" } },
      message: "Ghi nợ cần khác 0 và Thực thu cần bằng 0 — cần kiểm tra",
      severity: "WARNING",
    },
    {
      id: "r2",
      priority: "20",
      name: "Đơn thu ngay",
      key: { ...emptyCell("STARTS_WITH"), text: "DN-" },
      cells: { c2: { ...emptyCell("CMP_NE"), text: "0" }, c1: emptyCell() },
      message: "Thực thu cần khác 0 — cần kiểm tra",
      severity: "ERROR",
    },
  ],
  reportUnmatched: true,
  unmatchedSeverity: "INFO",
});

const draft = (table: TableDraft | null = staffTable()): CriteriaDraft => ({
  ...emptyCriteriaDraft(),
  key: "loai-don",
  name: "Loại đơn theo mã nhân viên",
  message: "Dữ liệu chưa đủ để kết luận — cần xác minh với chứng từ nguồn",
  severity: { FULL_MATCH: "ERROR", INSUFFICIENT_DATA: "INFO" },
  decisionTable: table,
});

describe("cells", () => {
  it("stores text tests with values and the case option, comparisons as COMPARE", () => {
    expect(cellTest({ ...emptyCell("STARTS_WITH"), text: "DT-, DN-" })).toEqual({
      op: "STARTS_WITH",
      values: ["DT-", "DN-"],
    });
    expect(cellTest({ ...emptyCell("MATCHES"), text: "DT-??-*", caseSensitive: true })).toEqual({
      op: "MATCHES",
      values: ["DT-??-*"],
      case_sensitive: true,
    });
    expect(cellTest({ ...emptyCell("CMP_GTE"), text: " 50000 " })).toEqual({
      op: "COMPARE",
      cmp: "GTE",
      right: { const: "50000" },
    });
    expect(cellTest({ ...emptyCell("CMP_EQ"), right: "total" })).toEqual({
      op: "COMPARE",
      cmp: "EQ",
      right: { column: "total" },
    });
    expect(cellTest({ ...emptyCell("CMP_BETWEEN"), min: "1", max: "9" })).toEqual({
      op: "COMPARE",
      cmp: "BETWEEN",
      right: { const: "1" },
      high: { const: "9" },
    });
  });

  it("opens every stored test as the cell it came from", () => {
    const tests: CriteriaTest[] = [
      { op: "TEXT_NE", values: ["A", "B"], case_sensitive: true },
      { op: "COMPARE", cmp: "LT", right: { column: "total" } },
      { op: "COMPARE", cmp: "BETWEEN", right: { const: "1" }, high: { const: "2" } },
      { op: "GT", value: "5" },
      { op: "PREFIX_IN", prefixes: ["HD", "CHHD"] },
      { op: "CONTAINS_KEYWORD", keywords: ["SALE"] },
      { op: "IS_EMPTY" },
    ];
    for (const test of tests) {
      expect(cellTest(cellOf(test))).toEqual(test);
    }
  });

  it("offers the catalog's tests by column type and keeps an older test when it is in use", () => {
    const money = optionsFor("MONEY", SEED_OPTIONS).map((o) => o.op);
    expect(money).toEqual(
      expect.arrayContaining(["CMP_EQ", "CMP_NE", "CMP_GTE", "CMP_BETWEEN", "HAS_VALUE", "IS_EMPTY"]),
    );
    expect(money).not.toContain("STARTS_WITH");
    expect(money).not.toContain("GT");
    expect(optionsFor("MONEY", SEED_OPTIONS, "GT").map((o) => o.op)).toContain("GT");
    expect(optionsFor("TEXT", SEED_OPTIONS).map((o) => o.op)).toContain("MATCHES");
    expect(SEED_OPTIONS.find((o) => o.op === "STARTS_WITH")?.caseOption).toBe(true);
    expect(SEED_OPTIONS.find((o) => o.op === "IN_LIST")?.caseOption).toBe(false);
  });
});

describe("decision table", () => {
  it("round-trips through the stored definition, leaving unchecked cells out", () => {
    const definition = toCriteriaDefinition(draft(), report);
    expect(definition.criteria).toEqual([]);
    expect(definition.severity).toEqual({ INSUFFICIENT_DATA: "INFO" });
    expect(definition.combination).toEqual({
      kind: "DECISION_TABLE",
      key_column: "staff_name",
      columns: [
        { id: "c1", column: "debt_amount" },
        { id: "c2", column: "paid_amount" },
      ],
      rows: [
        {
          id: "r1",
          priority: 10,
          name: "Đơn ghi nợ",
          key: { op: "STARTS_WITH", values: ["DT-"] },
          cells: {
            c1: { op: "COMPARE", cmp: "NE", right: { const: "0" } },
            c2: { op: "COMPARE", cmp: "EQ", right: { const: "0" } },
          },
          message: "Ghi nợ cần khác 0 và Thực thu cần bằng 0 — cần kiểm tra",
          severity: "WARNING",
        },
        {
          id: "r2",
          priority: 20,
          name: "Đơn thu ngay",
          key: { op: "STARTS_WITH", values: ["DN-"] },
          cells: { c2: { op: "COMPARE", cmp: "NE", right: { const: "0" } } },
          message: "Thực thu cần khác 0 — cần kiểm tra",
          severity: "ERROR",
        },
      ],
      unmatched: { report: true, severity: "INFO" },
    });
    const back = fromCriteriaDefinition("loai-don", definition);
    expect(toCriteriaDefinition(back, report)).toEqual(definition);
  });

  it("stores an expression column and its division rounding", () => {
    const table = staffTable();
    table.columns.push({
      id: "c3",
      column: "",
      expr: { ...emptyExpr(), left: "paid_amount", op: "DIV", number: "3", rounding: "DOWN", scale: 2 },
      onMissing: "UNKNOWN",
      quantifier: "ANY_LINE",
    });
    table.rows[0].cells.c3 = { ...emptyCell("CMP_EQ"), right: "total" };
    const definition = toCriteriaDefinition(draft(table), report);
    const combination = definition.combination as Extract<typeof definition.combination, { kind: "DECISION_TABLE" }>;
    expect(combination.columns[2]).toEqual({
      id: "c3",
      column: "",
      expr: {
        op: "DIV",
        left: { column: "paid_amount" },
        right: { const: "3" },
        rounding: { mode: "DOWN", scale: 2 },
      },
      on_missing: "UNKNOWN",
    });
    expect(columnLabel(table.columns[2], report)).toBe("Thực thu ÷ 3");
    expect(toCriteriaDefinition(fromCriteriaDefinition("x", definition), report)).toEqual(definition);
    expect(criteriaProblems(draft(table), report)).toEqual([]);
  });

  it("suggests priorities 10, 20, 30… and fresh ids", () => {
    const table = emptyTable();
    const first = newTableRow(table);
    expect(first.priority).toBe("10");
    expect(first.message).toBe(DEFAULT_ROW_MESSAGE);
    const second = newTableRow({ ...table, rows: [first, { ...first, id: "r2", priority: "25" }] });
    expect(second).toMatchObject({ id: "r3", priority: "30" });
    expect(newTableColumn({ ...table, columns: [{ ...newTableColumn(table), id: "c2" }] }).id).toBe("c3");
  });

  it("lists what blocks saving", () => {
    expect(criteriaProblems(draft(), report)).toEqual([]);
    expect(criteriaProblems(draft(emptyTable()), report)).toEqual([
      "Chọn cột chính.",
      "Cần 1–10 cột điều kiện.",
      "Cần 1–50 dòng.",
    ]);
    const twice = staffTable();
    twice.rows[1].priority = "10";
    expect(criteriaProblems(draft(twice), report)).toEqual(["Dòng 2: ưu tiên 10 trùng với dòng 1."]);
    const bad = staffTable();
    bad.rows[0] = {
      ...bad.rows[0],
      priority: "1000",
      name: " ",
      severity: "",
      message: "gian lận",
      key: { ...emptyCell("STARTS_WITH"), text: " " },
      cells: { c1: { ...emptyCell("CMP_NE"), text: "1.5" }, c2: { ...emptyCell("STARTS_WITH"), text: "x" } },
    };
    expect(criteriaProblems(draft(bad), report)).toEqual([
      "Dòng 1: ưu tiên là số 1–999.",
      "Dòng 1: tên cần 1–80 ký tự.",
      "Dòng 1: cột chính: nhập ít nhất một giá trị.",
      "Dòng 1: cột điều kiện 1: số tiền là số nguyên đồng, ví dụ 50000.",
      "Dòng 1: cột điều kiện 2: phép thử không dùng được cho cột này.",
      "Dòng 1: chọn mức độ.",
      "Dòng 1: Câu thông báo cần trung tính, ví dụ “Chênh lệch cần kiểm tra”.",
    ]);
    const expr = staffTable();
    expr.columns[0] = { ...expr.columns[0], column: "", expr: { ...emptyExpr(), left: "staff_name", number: "x" } };
    expect(criteriaProblems(draft(expr), report)).toEqual([
      "Cột điều kiện 1: chọn cột số bên trái phép tính.",
      "Cột điều kiện 1: vế phải là cột số hoặc số viết dạng 12.5.",
    ]);
  });
});
