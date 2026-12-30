// WF-093: one stored run of the order-grain workflow (CR-004) for the
// browser preview, so its result table can be clicked through. Synthetic
// values, unrelated to any real workbook; the real run is stored by Rust.

import type { AuditRun, CellValue, ReconcileRow, RunRecords, RunResults, Truth } from "./types";

export const SEEDED_RUN_ID = "mock-run-order-grain";

const money = (value: number): CellValue => ({ kind: "MONEY", value });
const missing: CellValue = { kind: "MISSING" };

function row(
  key: string,
  presence: ReconcileRow["presence"],
  values: [number | null, number | null][],
  leftRows: number[],
  rightRows: number[],
  rightDuplicate = false,
): ReconcileRow {
  const comparisons = ["tong_don", "sau_giam_gia"].map((id, i) => {
    const [l, r] = values[i];
    const truth: Truth = l === null || r === null ? "UNKNOWN" : l === r ? "TRUE" : "FALSE";
    return {
      id,
      left: l === null ? missing : money(l),
      right: r === null ? missing : money(r),
      difference: l !== null && r !== null ? money(l - r) : null,
      truth,
    };
  });
  const truths = comparisons.map((c) => c.truth);
  const outcome =
    presence !== "BOTH" || rightDuplicate || truths.includes("UNKNOWN")
      ? "INSUFFICIENT_DATA"
      : truths.every((t) => t === "TRUE")
        ? "FULL_MATCH"
        : truths.every((t) => t === "FALSE")
          ? "NO_MATCH"
          : "PARTIAL_MATCH";
  return {
    key: [key],
    presence,
    left_rows: leftRows,
    right_rows: rightRows,
    left_duplicate: false,
    right_duplicate: rightDuplicate,
    comparisons,
    outcome,
  };
}

const left = { fileName: "HDCT-mau.xlsx", sheet: "Sheet1", name: "Hóa đơn chi tiết (theo đơn)" };
const right = { fileName: "BC-mau.xls", sheet: "EndOfDayDocumentLC", name: "Báo cáo cuối ngày (hóa đơn)" };

export const seededResults: RunResults = {
  reconciles: [
    {
      nodeId: "doi_soat",
      setKey: "hdct_bc_theo_don",
      setVersion: 1,
      left,
      right,
      table: {
        rows: [
          row("HD1", "BOTH", [[500_000, 500_000], [450_000, 450_000]], [2, 3], [13]),
          row("HD2", "BOTH", [[300_000, 280_000], [300_000, 300_000]], [4], [16]),
          row("HD3", "LEFT_ONLY", [[150_000, null], [150_000, null]], [5], []),
          row("CHHD9", "RIGHT_ONLY", [[null, 100_000], [null, 100_000]], [], [17]),
          row("HD4", "BOTH", [[200_000, 200_000], [200_000, 200_000]], [6], [18, 19], true),
        ],
        keyless_left: [],
        keyless_right: [],
      },
    },
  ],
  checks: [
    {
      findingId: "mock-finding-lech",
      ruleCode: "lech_hdct_bc",
      title: "Đơn lệch giữa HDCT và BC",
      message: "Chênh lệch cần kiểm tra",
      severity: "ERROR",
      outcome: "FULL_MATCH",
      record: "HD2",
      failedRules: [],
      sources: [
        { fileName: left.fileName, sheet: left.sheet, rows: [4] },
        { fileName: right.fileName, sheet: right.sheet, rows: [16] },
      ],
    },
    {
      findingId: "mock-finding-r1",
      ruleCode: "sale_r1",
      title: "R1 · SALE không giảm giá sản phẩm",
      message: "Cần xác minh với chứng từ nguồn",
      severity: "WARNING",
      outcome: "FULL_MATCH",
      record: "HD2 · Dòng 4",
      rowsText: "4",
      failedRules: [],
      sources: [{ fileName: left.fileName, sheet: left.sheet, rows: [4] }],
    },
  ],
};

/** The sample's step of each check. */
const STEP_OF: Record<string, string> = { lech_hdct_bc: "lech", sale_r1: "sale_r1" };

const record = (label: string, steps: string[], rowsLeft: number[], rowsRight: number[]) => ({
  label,
  steps,
  sources: [...(rowsLeft.length ? [{ file_name: left.fileName, rows: rowsLeft }] : []), ...(rowsRight.length ? [{ file_name: right.fileName, rows: rowsRight }] : [])],
});

/** HD1 matches; HD3, CHHD9 and HD4 cannot be compared. */
export const seededRecords: RunRecords = {
  passed: { total: 1, records: [record("HD1", ["doi_soat", "lech"], [2, 3], [13])] },
  undecided: { total: 3, records: [record("HD3", ["doi_soat"], [5], []), record("CHHD9", ["doi_soat"], [], [17]), record("HD4", ["doi_soat"], [6], [18, 19])] },
};

export const seededAuditRun: AuditRun = {
  id: SEEDED_RUN_ID,
  businessDate: "2026-12-03",
  startedAt: "2026-12-04T09:00:00+07:00",
  policyVersion: "Quy tắc do bạn tạo",
  errorCount: 1,
  infoCount: 0,
  findings: seededResults.checks.map((check) => ({
    id: check.findingId,
    status: "OPEN",
    ruleCode: check.ruleCode,
    severity: check.severity,
    title: check.title,
    message: check.message,
    invoiceCode: null,
    dailyRows: [],
    detailRows: [],
    productName: null,
    expected: null,
    actual: null,
    difference: null,
    origin: "USER_DEFINED",
    record: check.record,
    rowsText: check.rowsText,
    sources: check.sources,
    nodeId: STEP_OF[check.ruleCode],
  })),
};
