import { describe, expect, it } from "vitest";

import { criteriaProblems, emptyCriteriaDraft, fromCriteriaDefinition, toCriteriaDefinition } from "./criteriaSet";
import type { CriteriaDraft } from "./criteriaSet";
import { emptyPrefixTable, newPrefixRow, prefixTableProblems } from "./staffPrefix";
import type { PrefixTableDraft } from "./staffPrefix";
import type { SchemaColumn } from "../types";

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
];

const table = (patch: Partial<PrefixTableDraft> = {}): PrefixTableDraft => ({
  staffColumn: "staff_name",
  rows: [
    { prefix: "DT-", nonZero: "debt_amount", zero: "paid_amount", severity: "WARNING" },
    { prefix: " DN- ", nonZero: "paid_amount", zero: "debt_amount", severity: "ERROR" },
  ],
  reportUnmatched: true,
  unmatchedSeverity: "INFO",
  ...patch,
});

const draft = (prefixTable: PrefixTableDraft | null = table()): CriteriaDraft => ({
  ...emptyCriteriaDraft(),
  key: "loai-don",
  name: "Loại đơn theo mã nhân viên",
  message: "Dữ liệu chưa đủ để kết luận",
  severity: { FULL_MATCH: "ERROR", INSUFFICIENT_DATA: "INFO" },
  prefixTable,
});

describe("staff prefix table (WF-105)", () => {
  it("is stored as a PREFIX_TABLE with no criteria and only the insufficient-data severity", () => {
    const definition = toCriteriaDefinition(draft(), report);
    expect(definition).toEqual({
      name: "Loại đơn theo mã nhân viên",
      grain: { kind: "ROW" },
      criteria: [],
      combination: {
        kind: "PREFIX_TABLE",
        staff_column: "staff_name",
        rows: [
          { prefix: "DT-", non_zero: "debt_amount", zero: "paid_amount", severity: "WARNING" },
          { prefix: "DN-", non_zero: "paid_amount", zero: "debt_amount", severity: "ERROR" },
        ],
        unmatched: { report: true, severity: "INFO" },
      },
      severity: { INSUFFICIENT_DATA: "INFO" },
      message: "Dữ liệu chưa đủ để kết luận",
    });
  });

  it("round-trips draft → definition → draft", () => {
    const definition = toCriteriaDefinition(
      draft(table({ reportUnmatched: false, unmatchedSeverity: "WARNING" })),
      report,
    );
    const back = fromCriteriaDefinition("loai-don", definition);
    expect(back.prefixTable).toEqual(
      table({
        reportUnmatched: false,
        unmatchedSeverity: "WARNING",
        rows: table().rows.map((r) => ({ ...r, prefix: r.prefix.trim() })),
      }),
    );
    expect(back.criteria).toEqual([]);
    expect(toCriteriaDefinition(back, report)).toEqual(definition);
    // An ordinary set opens without a table.
    expect(fromCriteriaDefinition("x", toCriteriaDefinition(draft(null), report)).prefixTable).toBeNull();
  });

  it("has no problems when complete, and needs no criteria", () => {
    expect(criteriaProblems(draft(), report)).toEqual([]);
  });

  it("lists what blocks saving", () => {
    expect(prefixTableProblems(emptyPrefixTable(), report)).toEqual([
      "Chọn cột nhân viên (cột chữ hoặc mã).",
      "Thêm ít nhất một dòng mẫu.",
    ]);
    expect(prefixTableProblems(table({ staffColumn: "paid_amount" }), report)).toContain(
      "Chọn cột nhân viên (cột chữ hoặc mã).",
    );
    expect(prefixTableProblems(table({ rows: [newPrefixRow()] }), report)).toEqual([
      "Dòng mẫu 1: mẫu cần 1–40 ký tự.",
      "Dòng mẫu 1: chọn cột phải khác 0 và cột phải bằng 0 (cột tiền / số).",
      "Dòng mẫu 1: chọn mức độ.",
    ]);
    const row = table().rows[0];
    expect(prefixTableProblems(table({ rows: [{ ...row, prefix: "x".repeat(41) }] }), report)).toEqual([
      "Dòng mẫu 1: mẫu cần 1–40 ký tự.",
    ]);
    expect(prefixTableProblems(table({ rows: [row, { ...row, prefix: "dt-" }] }), report)).toEqual([
      "Dòng mẫu 2: mẫu “dt-” bị trùng.",
    ]);
    expect(prefixTableProblems(table({ rows: [row, { ...row, prefix: "DT-HN" }] }), report)).toEqual([
      "Dòng mẫu 2: mẫu “DT-HN” chồng với mẫu khác (một mã khớp cả hai).",
    ]);
    expect(prefixTableProblems(table({ rows: [{ ...row, zero: "debt_amount" }] }), report)).toEqual([
      "Dòng mẫu 1: hai cột cần khác nhau.",
    ]);
    expect(prefixTableProblems(table({ rows: [{ ...row, zero: "staff_name" }] }), report)).toEqual([
      "Dòng mẫu 1: chọn cột phải khác 0 và cột phải bằng 0 (cột tiền / số).",
    ]);
    const many = Array.from({ length: 51 }, (_, i) => ({ ...row, prefix: `P${String(i).padStart(2, "0")}-` }));
    expect(prefixTableProblems(table({ rows: many }), report)).toEqual(["Tối đa 50 dòng mẫu."]);
    // The set's own checks still apply: name and a neutral message.
    expect(criteriaProblems({ ...draft(), name: "", message: "gian lận" }, report)).toEqual([
      "Chưa đặt tên bộ tiêu chí.",
      "Câu thông báo cần trung tính, ví dụ “Chênh lệch cần kiểm tra”.",
    ]);
  });
});
