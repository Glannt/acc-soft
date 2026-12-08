import type {
  AppStatus,
  AuditRun,
  Finding,
  FindingDetail,
  ReviewEvent,
  ReviewStatus,
  RunResults,
  RunSummary,
  DailySummaryRow,
  ImportBatch,
  InvoiceRow,
  Mapping,
  ProfileKind,
  ProfileSet,
  WorkbookColumns,
  WorkbookHeaders,
  WorkflowCatalog,
  OperatorInfo,
} from "./types";
import operatorsJson from "./seeds/operators.json";
import { recordWorkflowRun } from "./mockWorkflow";
import { SEEDED_RUN_ID, seededAuditRun, seededResults } from "./mockRunResults";
import { getWorkflowCatalog as editCatalog } from "./mockWorkflowEdit";
export { getWorkflowGraph, getWorkflowRun, listWorkflowRuns, listWorkflows } from "./mockWorkflow";
import {
  defaultDaily,
  defaultInvoice,
  defaultReconcile,
  defaultReturns,
  mappingCatalog,
} from "./mockMapping";

// Every value in this file is synthetic preview data. It is intentionally
// unrelated to any real workbook so a browser preview can never be mistaken
// for imported customer data.

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const id = () => globalThis.crypto?.randomUUID?.() ?? `mock-${Math.random()}`;

const seedDaily: DailySummaryRow[] = [
  {
    id: id(),
    documentCode: "HD900101",
    recordType: "INVOICE",
    paymentMethod: "ALL",
    reportDate: "2026-12-03",
    quantity: "3",
    grossAmount: 1_250_000,
    paidAmount: 1_250_000,
    debtAmount: null,
    sourceRow: 41,
  },
  {
    id: id(),
    documentCode: "HD900102",
    recordType: "INVOICE",
    paymentMethod: "ALL",
    reportDate: "2026-12-03",
    quantity: "1",
    grossAmount: 320_000,
    paidAmount: 320_000,
    debtAmount: null,
    sourceRow: 42,
  },
  {
    id: id(),
    documentCode: "HD900103",
    recordType: "INVOICE",
    paymentMethod: "ALL",
    reportDate: "2026-12-03",
    quantity: "2",
    grossAmount: 780_000,
    paidAmount: 0,
    debtAmount: 780_000,
    sourceRow: 43,
  },
  {
    id: id(),
    documentCode: "CHHD900001",
    recordType: "RETURN",
    paymentMethod: "ALL",
    reportDate: "2026-12-03",
    quantity: "1",
    grossAmount: -120_000,
    paidAmount: -120_000,
    debtAmount: null,
    sourceRow: 55,
  },
  {
    id: id(),
    documentCode: "Hóa đơn: 120",
    recordType: "INVOICE",
    paymentMethod: "ALL",
    reportDate: "2026-12-03",
    quantity: "240",
    grossAmount: 62_400_000,
    paidAmount: 48_200_000,
    debtAmount: 14_200_000,
    sourceRow: 60,
  },
  {
    id: id(),
    documentCode: "TM",
    recordType: "PAYMENT_METHOD",
    paymentMethod: "CASH",
    reportDate: "2026-12-03",
    quantity: null,
    grossAmount: 22_500_000,
    paidAmount: 22_500_000,
    debtAmount: null,
    sourceRow: 68,
  },
  {
    id: id(),
    documentCode: "CK",
    recordType: "PAYMENT_METHOD",
    paymentMethod: "TRANSFER",
    reportDate: "2026-12-03",
    quantity: null,
    grossAmount: 25_700_000,
    paidAmount: 25_700_000,
    debtAmount: null,
    sourceRow: 69,
  },
  {
    id: id(),
    documentCode: "Khác",
    recordType: "OTHER",
    paymentMethod: "OTHER",
    reportDate: "2026-12-03",
    quantity: null,
    grossAmount: 150_000,
    paidAmount: null,
    debtAmount: null,
    sourceRow: 71,
  },
];

const seedInvoices: InvoiceRow[] = [
  {
    id: id(),
    invoiceCode: "HD900101",
    invoiceDate: "2026-12-03T09:12:00.000+07:00",
    customerName: "KHÁCH LẺ",
    status: "Hoàn thành",
    payableAmount: 420_000,
    paidAmount: 420_000,
    debtAmount: 0,
    lineCount: 3,
  },
  {
    id: id(),
    invoiceCode: "HD900102",
    invoiceDate: "2026-12-03T09:40:00.000+07:00",
    customerName: "CÔNG TY MINH AN",
    status: "Hoàn thành",
    payableAmount: 320_000,
    paidAmount: 320_000,
    debtAmount: 0,
    lineCount: 1,
  },
  {
    id: id(),
    invoiceCode: "HD900103",
    invoiceDate: "2026-12-03T10:05:00.000+07:00",
    customerName: "CHỊ HỒNG",
    status: "Hoàn thành",
    payableAmount: 780_000,
    paidAmount: 0,
    debtAmount: 780_000,
    lineCount: 2,
  },
  {
    id: id(),
    invoiceCode: "HD900104",
    invoiceDate: "2026-12-03T10:25:00.000+07:00",
    customerName: "ANH TUẤN",
    status: "Đã hủy",
    payableAmount: 150_000,
    paidAmount: 0,
    debtAmount: 150_000,
    lineCount: 1,
  },
  {
    id: id(),
    invoiceCode: "HD900105",
    invoiceDate: "2026-12-03T11:02:00.000+07:00",
    customerName: "NHÀ THUỐC SỐ 4",
    status: "Hoàn thành",
    payableAmount: 2_100_000,
    paidAmount: 1_000_000,
    debtAmount: 1_100_000,
    lineCount: 4,
  },
];

const seedBatches: ImportBatch[] = [
  {
    id: id(),
    fileName: "HOA DON NGAY (mau).xlsx",
    fileType: "INVOICE_DETAIL",
    status: "COMPLETED",
    importedAt: "2026-12-04T10:18:00.000+07:00",
    periodFrom: "2026-12-03",
    periodTo: "2026-12-03",
    recordCount: 5,
  },
  {
    id: id(),
    fileName: "BAO CAO CUOI NGAY (mau).xls",
    fileType: "DAILY_SUMMARY",
    status: "COMPLETED",
    importedAt: "2026-12-04T10:13:00.000+07:00",
    periodFrom: "2026-12-03",
    periodTo: "2026-12-03",
    recordCount: 8,
  },
];

let dailyRows = [...seedDaily];
let invoices = [...seedInvoices];
let batches = [...seedBatches];

export async function getStatus(): Promise<AppStatus> {
  await wait(120);
  return {
    databasePath: "C:\\Users\\...\\AppData\\Roaming\\com.accsoft.kiotviet-audit\\audit.sqlite",
    dailySummaryRows: dailyRows.length,
    invoices: invoices.length,
    importBatches: batches.length,
  };
}

// Synthetic findings that show what each CR-001 rule looks like in the
// browser preview. They are not computed from any workbook.
// --- Review, history and keywords in the browser preview (in memory) ------

// WF-093: one stored run of the order-grain workflow, to show its result table.
let runs: AuditRun[] = [structuredClone(seededAuditRun)];
const events = new Map<string, ReviewEvent[]>();

const fail = (code: string, message: string) => {
  throw { code, message };
};

function summary(run: AuditRun): RunSummary {
  return {
    id: run.id,
    businessDate: run.businessDate,
    startedAt: run.startedAt,
    invoiceFile: run.invoiceFile,
    dailyFile: run.dailyFile,
    policyVersion: run.policyVersion,
    keywordSetVersion: run.keywordSetVersion,
    errorCount: run.errorCount,
    infoCount: run.infoCount,
    openCount: run.findings.filter((f) => f.status === "OPEN" && f.severity !== "INFO").length,
  };
}

function locate(findingId: string): [AuditRun, Finding] {
  for (const run of runs) {
    const finding = run.findings.find((item) => item.id === findingId);
    if (finding) {
      return [run, finding];
    }
  }
  return fail("FINDING_NOT_FOUND", "Không tìm thấy kết quả đối soát này.");
}

export async function loadAuditRun(runId: string): Promise<AuditRun> {
  await wait(120);
  const run = runs.find((item) => item.id === runId);
  return run ? structuredClone(run) : fail("AUDIT_RUN_NOT_FOUND", "Không tìm thấy lần đối soát này.");
}

/** WF-093: the seeded run has result tables; other preview runs store none. */
export async function loadRunResults(runId: string): Promise<RunResults> {
  await wait(80);
  if (!runs.some((run) => run.id === runId)) {
    return fail("AUDIT_RUN_NOT_FOUND", "Không tìm thấy lần đối soát này.");
  }
  return runId === SEEDED_RUN_ID ? structuredClone(seededResults) : { reconciles: [], checks: [] };
}

export async function getFindingDetail(findingId: string): Promise<FindingDetail> {
  await wait(120);
  const [run, finding] = locate(findingId);
  const row = finding.detailRows[0] ?? 2;
  return {
    finding: structuredClone(finding),
    evidence: { policy_version: run.policyVersion, keyword_set_version: run.keywordSetVersion },
    run: summary(run),
    events: events.get(findingId) ?? [],
    bill: finding.invoiceCode?.startsWith("HD")
      ? {
          code: finding.invoiceCode,
          sourceRow: row,
          status: "Hoàn thành",
          gross: 320_000,
          discount: finding.ruleCode === "DG01" ? 20_000 : 0,
          otherIncome: 0,
          payable: 300_000,
          paid: 300_000,
          lines: [
            {
              sourceRow: row,
              productCode: "SP0001",
              productName: finding.productName ?? "SẢN PHẨM MẪU A",
              quantity: "1",
              unitPrice: 320_000,
              discountPercent: "5",
              unitDiscount: 16_000,
              netUnitPrice: 304_000,
              lineTotal: 304_000,
            },
          ],
        }
      : null,
    dailyRows: finding.dailyRows.map((sourceRow) => ({
      sourceRow,
      gross: 1_000_000,
      discount: 0,
      netRevenue: 1_000_000,
      otherIncome: 0,
      paid: finding.expected,
      debt: 0,
    })),
  };
}

export async function setFindingStatus(
  findingId: string,
  status: ReviewStatus,
  note: string | null,
): Promise<Finding> {
  await wait(120);
  const [, finding] = locate(findingId);
  const text = note?.trim() || null;
  if (finding.status === status) {
    fail("REVIEW_STATUS_UNCHANGED", "Kết quả đã ở trạng thái này.");
  }
  if ((status === "RESOLVED" || status === "IGNORED") && !text) {
    fail("REVIEW_NOTE_REQUIRED", "Cần ghi chú lý do khi chuyển sang “Đã xử lý” hoặc “Không phải sai lệch”.");
  }
  events.set(findingId, [
    ...(events.get(findingId) ?? []),
    { fromStatus: finding.status, toStatus: status, note: text, createdAt: new Date().toISOString() },
  ]);
  finding.status = status;
  return structuredClone(finding);
}

// --- Mapping (WF-003) in the browser preview (in memory) -------------------

const seededAt = "2026-12-04T09:00:00.000+07:00";

function seedSet<T>(kind: ProfileKind, definition: T, note: string): ProfileSet<T> {
  const first = { version: 1, definition, note, createdAt: seededAt };
  return { kind, active: first, history: [first] };
}

const mappingSets: Omit<Mapping, "catalog"> = {
  daily: seedSet("DAILY_SUMMARY", defaultDaily, "Mặc định: bố cục đã kiểm chứng trên tệp 3.12.26"),
  invoice: seedSet("INVOICE_DETAIL", defaultInvoice, "Mặc định: tiêu đề cột chuẩn của KiotViet"),
  reconcile: seedSet("RECONCILE", defaultReconcile, "Mặc định: CR-001 BC02–BC05"),
  returns: seedSet("RETURN_DETAIL", defaultReturns, "Theo tệp trả hàng chuẩn (05/12/2026): 40 cột"),
  sourceCodes: seedSet(
    "SOURCE_CODES",
    { codes: { DAILY_SUMMARY: "BC", INVOICE_DETAIL: "HDCT", RETURN_DETAIL: "HDTH" } },
    "Mặc định: BC báo cáo cuối ngày, HDCT hóa đơn chi tiết, HDTH hóa đơn trả hàng",
  ),
};

// --- Workflow runs (WF-020/021) in the browser preview -----------------------

export async function rerunWorkflowRun(workflowRunId: string): Promise<AuditRun> {
  await wait(300);
  const original = runs.find((run) => run.workflowRunId === workflowRunId);
  if (!original) {
    return fail("WORKFLOW_RUN_NOT_FOUND", "Không tìm thấy lần chạy này để chạy lại.");
  }
  const again: AuditRun = {
    ...structuredClone(original),
    id: id(),
    workflowRunId: id(),
    startedAt: new Date().toISOString(),
    findings: original.findings.map((finding) => ({ ...finding, id: id(), status: "OPEN" })),
  };
  runs = [again, ...runs];
  recordWorkflowRun(again, workflowRunId);
  return structuredClone(again);
}

export { listWorkflowVersions } from "./mockWorkflow";

/** WF-113: the Rust catalog, copied by `operators_test.rs` (which fails when it drifts). */
export async function listOperators(): Promise<OperatorInfo[]> {
  return structuredClone(operatorsJson as OperatorInfo[]);
}
export {
  checkWorkflow,
  listCriteriaSets,
  listReconcileSets,
  previewCriteria,
  reconcileTableColumns,
  saveCriteriaSet,
  criteriaAsTable,
  criteriaWarnings,
  listSourceSchemas,
  previewReconcile,
  previewSourceTable,
  readSourceRows,
  runWorkflowFromEditor,
  saveReconcileSet,
  saveSourceSchema,
  saveWorkflowDraft,
  getVersionDraft,
  saveVersionDraft,
  discardVersionDraft,
  createWorkflow,
} from "./mockWorkflowEdit";

/** The catalog with the short codes saved in the preview mapping. */
export async function getWorkflowCatalog(): Promise<WorkflowCatalog> {
  const catalog = await editCatalog();
  return { ...catalog, sourceCodes: { ...mappingSets.sourceCodes.active.definition.codes } };
}


async function readWorkbookHeaders(path: string): Promise<WorkbookHeaders> {
  await wait(120);
  const returns = /TRA ?HANG/i.test(path);
  const fields = returns ? mappingCatalog.returnFields.slice(0, 40) : mappingCatalog.invoiceFields;
  const letter = (index: number) =>
    (index >= 26 ? String.fromCharCode(64 + Math.floor(index / 26)) : "") + String.fromCharCode(65 + (index % 26));
  return {
    fileName: path.split(/[\\/]/).pop() ?? path,
    sheet: "Sheet1",
    headerRow: 1,
    columns: fields.map((field, index) => ({ column: letter(index), label: field.label })),
  };
}
/** Preview mode: an invoice file with a header row, or an end-of-day report without one. */
export async function inspectWorkbookColumns(path: string): Promise<WorkbookColumns> {
  await wait(120);
  const fileName = path.split(/[\/]/).pop() ?? path;
  if (/BAO ?CAO/i.test(path)) {
    return {
      fileName,
      sheet: "EndOfDayDocumentLC",
      headerRow: null,
      firstDataRow: 12,
      truncated: false,
      columns: [
        { letter: "B", label: null, examples: ["HD300293", "HD300294", "CHHD000123"], suggestedType: "TEXT" },
        { letter: "K", label: null, examples: ["1", "2"], suggestedType: null },
        { letter: "M", label: null, examples: ["125000", "280000", "0"], suggestedType: null },
        { letter: "U", label: null, examples: ["125000", "280000"], suggestedType: null },
      ],
    };
  }
  const headers = await readWorkbookHeaders(path);
  const guess = (label: string): WorkbookColumns["columns"][number]["suggestedType"] =>
    /%/.test(label)
      ? "PERCENT"
      : /^Mã/.test(label)
        ? "CODE"
        : /Thời gian|Ngày/.test(label)
          ? "DATE_TIME"
          : /Số lượng/.test(label)
            ? "QUANTITY"
            : /tiền|giá|Giảm|Tổng|trả|Thu/i.test(label)
              ? "MONEY"
              : /Tên|Ghi chú/.test(label)
                ? "TEXT"
                : null;
  return {
    fileName,
    sheet: headers.sheet,
    headerRow: headers.headerRow,
    firstDataRow: headers.headerRow + 1,
    truncated: false,
    columns: headers.columns.map((c) => ({ letter: c.column, label: c.label, examples: [], suggestedType: guess(c.label) })),
  };
}
