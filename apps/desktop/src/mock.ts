import type {
  AppStatus,
  AuditRun,
  BusinessDay,
  Finding,
  FindingDetail,
  KeywordSet,
  ReviewEvent,
  ReviewStatus,
  RunSummary,
  DailySummaryRow,
  ImportBatch,
  ImportKind,
  ImportOutcome,
  InvoiceRow,
  Mapping,
  ProfileKind,
  ProfileSet,
  ValidationReport,
  WorkbookColumns,
  WorkbookHeaders,
  WorkflowCatalog,
} from "./types";
import { fileNameDate, formatDate } from "./lib/format";
import { recordWorkflowRun } from "./mockWorkflow";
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

export async function listDailySummary(query: string): Promise<DailySummaryRow[]> {
  await wait(80);
  const term = query.trim().toLocaleLowerCase("vi");
  return dailyRows
    .filter((row) => !term || (row.documentCode ?? "").toLocaleLowerCase("vi").includes(term))
    .slice(0, 200);
}

export async function listInvoices(query: string): Promise<InvoiceRow[]> {
  await wait(80);
  const term = query.trim().toLocaleLowerCase("vi");
  return invoices
    .filter(
      (row) =>
        !term ||
        row.invoiceCode.toLocaleLowerCase("vi").includes(term) ||
        (row.customerName ?? "").toLocaleLowerCase("vi").includes(term),
    )
    .slice(0, 200);
}

export async function listImportBatches(): Promise<ImportBatch[]> {
  await wait(60);
  return batches;
}

// The synthetic workbooks below all belong to 4 December 2026.
const MOCK_BUSINESS_DATE = "2026-12-04";
// File names imported in this preview session, standing in for content hashes.
const importedFiles = new Set<string>();

export async function validateWorkbook(
  kind: ImportKind,
  path: string,
): Promise<ValidationReport> {
  await wait(300);
  const fileName = path.split(/[\\/]/).pop() ?? path;
  const fileDate = fileNameDate(fileName);
  const sheet = kind === "daily" ? "EndOfDayDocumentLC" : "DanhSachChiTietHoaDon";
  const issues: ValidationReport["issues"] = [];

  // Same rule as the engine: the d.m.yy date in the name must be the content day.
  if (fileDate && fileDate !== MOCK_BUSINESS_DATE) {
    issues.push({
      severity: "ERROR",
      code: "FILE_DATE_MISMATCH",
      sheet,
      row: kind === "daily" ? null : 2,
      column: kind === "daily" ? null : "Thời gian",
      message: `Dữ liệu thuộc ngày ${formatDate(MOCK_BUSINESS_DATE)} nhưng tên tệp ghi ngày ${formatDate(fileDate)}.`,
    });
  }

  if (importedFiles.has(fileName)) {
    issues.push({
      severity: "ERROR",
      code: "DUPLICATE_FILE",
      sheet,
      row: null,
      column: null,
      message: `Nội dung tệp này đã được nhập trong phiên xem trước (tệp “${fileName}”). Nhập lại sẽ tạo dữ liệu trùng.`,
    });
  }

  const errorCount = issues.filter((issue) => issue.severity === "ERROR").length;
  return {
    fileName,
    sheet,
    dataRows: kind === "daily" ? 3 : 4,
    blankRows: 0,
    fileDate,
    errorCount,
    warningCount: issues.length - errorCount,
    importable: errorCount === 0,
    issues,
  };
}

export async function importWorkbook(
  kind: ImportKind,
  path: string,
): Promise<ImportOutcome> {
  await wait(900);
  const fileName = path.split(/[\\/]/).pop() ?? path;
  const completedAt = new Date().toISOString();
  const fileDate = fileNameDate(fileName);

  // Same rule as the engine: the d.m.yy date in the name must be the content day.
  if (fileDate && fileDate !== MOCK_BUSINESS_DATE) {
    throw new Error(
      `Không thể nhập tệp: ngày trên tên tệp (${formatDate(fileDate)}) không khớp ngày trong tệp ` +
        `(${formatDate(MOCK_BUSINESS_DATE)}). Hãy kiểm tra lại đã chọn đúng tệp của ngày cần nhập.`,
    );
  }
  if (importedFiles.has(fileName)) {
    throw new Error("Không thể nhập tệp: tệp có 1 lỗi cần sửa. Nội dung tệp này đã được nhập.");
  }
  importedFiles.add(fileName);
  const dates = { fileDate, periodFrom: MOCK_BUSINESS_DATE, periodTo: MOCK_BUSINESS_DATE };

  if (kind === "daily") {
    const newRows: DailySummaryRow[] = [
      {
        id: id(),
        documentCode: "HD900110",
        recordType: "INVOICE",
        paymentMethod: "ALL",
        reportDate: "2026-12-04",
        quantity: "2",
        grossAmount: 560_000,
        paidAmount: 560_000,
        debtAmount: null,
        sourceRow: 118,
      },
      {
        id: id(),
        documentCode: "TM",
        recordType: "PAYMENT_METHOD",
        paymentMethod: "CASH",
        reportDate: "2026-12-04",
        quantity: null,
        grossAmount: 560_000,
        paidAmount: 560_000,
        debtAmount: null,
        sourceRow: 124,
      },
      {
        id: id(),
        documentCode: "Hóa đơn: 121",
        recordType: "INVOICE",
        paymentMethod: "ALL",
        reportDate: "2026-12-04",
        quantity: "2",
        grossAmount: 560_000,
        paidAmount: 560_000,
        debtAmount: null,
        sourceRow: 130,
      },
    ];
    dailyRows = [...newRows, ...dailyRows];
    batches = [
      {
        id: id(),
        fileName,
        fileType: "DAILY_SUMMARY",
        status: "COMPLETED",
        importedAt: completedAt,
        periodFrom: MOCK_BUSINESS_DATE,
        periodTo: MOCK_BUSINESS_DATE,
        recordCount: newRows.length,
      },
      ...batches,
    ];
    return {
      batchId: id(),
      fileName,
      fileType: "DAILY_SUMMARY",
      rowCount: newRows.length,
      ...dates,
      completedAt,
    };
  }

  const newInvoices: InvoiceRow[] = [
    {
      id: id(),
      invoiceCode: "HD900110",
      invoiceDate: "2026-12-04T09:12:00.000+07:00",
      customerName: "KHÁCH LẺ",
      status: "Hoàn thành",
      payableAmount: 560_000,
      paidAmount: 560_000,
      debtAmount: 0,
      lineCount: 2,
    },
    {
      id: id(),
      invoiceCode: "HD900111",
      invoiceDate: "2026-12-04T09:26:00.000+07:00",
      customerName: "CÔNG TY MINH AN",
      status: "Hoàn thành",
      payableAmount: 1_020_000,
      paidAmount: 1_020_000,
      debtAmount: 0,
      lineCount: 3,
    },
  ];
  invoices = [...newInvoices, ...invoices];
  batches = [
    {
      id: id(),
      fileName,
      fileType: "INVOICE_DETAIL",
      status: "COMPLETED",
      importedAt: completedAt,
      periodFrom: MOCK_BUSINESS_DATE,
      periodTo: MOCK_BUSINESS_DATE,
      recordCount: newInvoices.length,
    },
    ...batches,
  ];
  return {
    batchId: id(),
    fileName,
    fileType: "INVOICE_DETAIL",
    rowCount: newInvoices.length,
    ...dates,
    completedAt,
  };
}

export async function listBusinessDays(): Promise<BusinessDay[]> {
  await wait(80);
  const days = new Map<string, BusinessDay>();
  for (const batch of batches) {
    const date = batch.periodFrom?.slice(0, 10);
    if (!date) {
      continue;
    }
    const day = days.get(date) ?? { date, invoiceFile: null, dailyFile: null };
    if (batch.fileType === "INVOICE_DETAIL") {
      day.invoiceFile ??= batch.fileName;
    } else {
      day.dailyFile ??= batch.fileName;
    }
    days.set(date, day);
  }
  return [...days.values()].sort((a, b) => b.date.localeCompare(a.date));
}

// Synthetic findings that show what each CR-001 rule looks like in the
// browser preview. They are not computed from any workbook.
export async function runAudit(date: string): Promise<AuditRun> {
  await wait(500);
  const days = await listBusinessDays();
  const day = days.find((item) => item.date === date);
  if (!day?.invoiceFile) {
    throw {
      code: "AUDIT_INVOICE_DETAIL_MISSING",
      message: `Chưa nhập chi tiết hóa đơn cho ngày ${formatDate(date)}.`,
    };
  }
  const reconcile = mappingSets.reconcile.active;
  const disabled = new Set(
    reconcile.definition.pairs.filter((pair) => !pair.enabled).map((pair) => pair.code),
  );
  const allFindings: AuditRun["findings"] = [
    {
      id: id(),
      status: "OPEN",
      ruleCode: "DG06",
      severity: "ERROR",
      title: "Sản phẩm SALE vẫn được giảm giá dòng",
      message: "Hóa đơn HD900102 dòng 4: sản phẩm “KEM DƯỠNG MẪU SALE” có chữ “SALE” nhưng vẫn giảm 16.000 ₫ (Giảm giá %: 5).",
      invoiceCode: "HD900102",
      dailyRows: [],
      detailRows: [4],
      productName: "KEM DƯỠNG MẪU SALE",
      expected: null,
      actual: null,
      difference: null,
    },
    {
      id: id(),
      status: "OPEN",
      ruleCode: "DG01",
      severity: "ERROR",
      title: "Bill vừa giảm giá dòng vừa giảm giá hóa đơn",
      message: "Hóa đơn HD900103 có 1 dòng giảm giá sản phẩm và đồng thời giảm 20.000 ₫ ở tổng hóa đơn.",
      invoiceCode: "HD900103",
      dailyRows: [],
      detailRows: [5, 6],
      productName: null,
      expected: null,
      actual: null,
      difference: null,
    },
    {
      id: id(),
      status: "OPEN",
      ruleCode: "BC05",
      severity: "ERROR",
      title: "Thực thu / Khách đã trả lệch giữa báo cáo cuối ngày và chi tiết hóa đơn",
      message: "HD900105: báo cáo cuối ngày (dòng 44) ghi 1.000.000 ₫, chi tiết hóa đơn (dòng 9) ghi 1.100.000 ₫, chênh lệch 100.000 ₫.",
      invoiceCode: "HD900105",
      dailyRows: [44],
      detailRows: [9],
      productName: null,
      expected: 1_000_000,
      actual: 1_100_000,
      difference: 100_000,
    },
    {
      id: id(),
      status: "OPEN",
      ruleCode: "BC01",
      severity: "INFO",
      title: "Chứng từ trả hàng chỉ có trong báo cáo cuối ngày",
      message: "CHHD900001 (dòng 46) là chứng từ trả hàng; tệp chi tiết hóa đơn không chứa trả hàng nên không đối chiếu.",
      invoiceCode: "CHHD900001",
      dailyRows: [46],
      detailRows: [],
      productName: null,
      expected: null,
      actual: null,
      difference: null,
    },
  ];
  if (reconcile.definition.return_pairing.enabled) {
    allFindings.push({
      id: id(),
      status: "OPEN",
      ruleCode: "RT01",
      severity: "ERROR",
      title: "Đơn trả lệch tiền với đơn bán cùng khách",
      message:
        "TH900002 (dòng 47) trả -139.000 ₫; đơn bán gần nhất cùng khách “Khách Mẫu”, nhân viên “NV Mẫu” là HD900106 (dòng 30) ghi 278.000 ₫. Cộng lại còn 139.000 ₫, phải bằng 0.",
      invoiceCode: "TH900002",
      dailyRows: [30, 47],
      detailRows: [],
      productName: null,
      expected: 139_000,
      actual: 278_000,
      difference: 139_000,
    });
  }
  const findings = allFindings.filter((finding) => !disabled.has(finding.ruleCode));
  const run: AuditRun = {
    id: id(),
    businessDate: date,
    invoiceFile: day.invoiceFile,
    dailyFile: day.dailyFile,
    startedAt: new Date().toISOString(),
    policyVersion: "CR-001/1",
    keywordSetVersion: keywordVersions[0].version,
    reconcileProfileVersion: reconcile.version,
    workflowRunId: id(),
    workflowStatus: day.dailyFile ? "COMPLETED" : "PARTIAL",
    workflowVersion: 1,
    errorCount: findings.filter((finding) => finding.severity === "ERROR").length,
    infoCount: findings.filter((finding) => finding.severity === "INFO").length,
    findings,
  };
  runs = [run, ...runs];
  recordWorkflowRun(run, null);
  return structuredClone(run);
}

// --- Review, history and keywords in the browser preview (in memory) ------

let runs: AuditRun[] = [];
const events = new Map<string, ReviewEvent[]>();
let keywordVersions: KeywordSet["history"] = [
  { version: 1, keywords: ["SALE"], note: "Mặc định theo CR-001", createdAt: "2026-12-04T09:00:00.000+07:00" },
];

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

export async function listAuditRuns(date: string): Promise<RunSummary[]> {
  await wait(60);
  return runs.filter((run) => run.businessDate === date).map(summary);
}

export async function loadAuditRun(runId: string): Promise<AuditRun> {
  await wait(120);
  const run = runs.find((item) => item.id === runId);
  return run ? structuredClone(run) : fail("AUDIT_RUN_NOT_FOUND", "Không tìm thấy lần đối soát này.");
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

export async function getSaleKeywords(): Promise<KeywordSet> {
  await wait(60);
  return { active: keywordVersions[0], history: keywordVersions };
}

export async function saveSaleKeywords(keywords: string[], note: string | null): Promise<KeywordSet> {
  await wait(150);
  const cleaned = keywords.map((keyword) => keyword.trim().replace(/\s+/g, " ").toUpperCase());
  if (cleaned.length === 0) {
    fail("KEYWORDS_EMPTY", "Cần ít nhất một từ khóa SALE.");
  }
  if (new Set(cleaned).size !== cleaned.length) {
    fail("KEYWORD_DUPLICATE", "Có từ khóa bị lặp.");
  }
  if (cleaned.join("|") === keywordVersions[0].keywords.join("|")) {
    fail("KEYWORDS_UNCHANGED", "Danh sách từ khóa không thay đổi.");
  }
  keywordVersions = [
    {
      version: keywordVersions[0].version + 1,
      keywords: cleaned,
      note: note?.trim() || null,
      createdAt: new Date().toISOString(),
    },
    ...keywordVersions,
  ];
  return { active: keywordVersions[0], history: keywordVersions };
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

const setKey: Record<ProfileKind, keyof typeof mappingSets> = {
  DAILY_SUMMARY: "daily",
  INVOICE_DETAIL: "invoice",
  RECONCILE: "reconcile",
  RETURN_DETAIL: "returns",
  SOURCE_CODES: "sourceCodes",
};

export async function getMapping(): Promise<Mapping> {
  await wait(60);
  return structuredClone({ ...mappingSets, catalog: mappingCatalog });
}

/** A few of the Rust checks, enough to show the error path in the preview. */
function previewProblems(kind: ProfileKind, definition: unknown): string[] {
  const problems: string[] = [];
  if (kind === "RECONCILE") {
    const { pairs, return_pairing: pairing } = definition as typeof defaultReconcile;
    if (pairing.enabled) {
      if (!pairing.match_customer && !pairing.match_staff) {
        problems.push("Đối chiếu đơn bán – đơn trả: cần ghép theo khách hàng, nhân viên hoặc cả hai.");
      }
      if (pairing.sale.length === 0 || pairing.return.length === 0) {
        problems.push("Đối chiếu đơn bán – đơn trả: chưa chọn cột tiền cho đơn bán hoặc đơn trả.");
      }
    }
    const seen = new Set<string>();
    pairs.forEach((pair, index) => {
      const at = `Cặp thứ ${index + 1} (${pair.code})`;
      if (!/^[A-Z][A-Z0-9]{1,9}$/.test(pair.code)) {
        problems.push(`${at}: mã phải gồm 2–10 chữ in hoa hoặc số, bắt đầu bằng chữ (vd. NO01).`);
      } else if (mappingCatalog.reservedCodes.includes(pair.code)) {
        problems.push(`${at}: mã ${pair.code} đã dùng cho quy tắc khác.`);
      }
      if (seen.has(pair.code)) {
        problems.push(`${at}: mã ${pair.code} bị trùng.`);
      }
      seen.add(pair.code);
      if (!pair.label.trim()) {
        problems.push(`${at}: chưa đặt tên.`);
      }
      if (pair.report.length === 0) {
        problems.push(`${at}: chưa chọn trường nào của báo cáo cuối ngày.`);
      }
    });
  }
  if (kind === "SOURCE_CODES") {
    const { codes } = definition as { codes: Record<string, string> };
    const seen = new Set<string>();
    for (const { kind: fileKind, name } of mappingCatalog.sourceKinds) {
      const code = codes[fileKind] ?? "";
      if (!/^[A-Z0-9]{1,10}$/.test(code)) {
        problems.push(`Mã “${code}” của “${name}” chỉ gồm chữ in hoa A–Z và số, tối đa 10 ký tự.`);
      } else if (seen.has(code)) {
        problems.push(`Mã “${code}” dùng cho hai loại tệp.`);
      }
      seen.add(code);
    }
  }
  if (kind === "INVOICE_DETAIL" || kind === "RETURN_DETAIL") {
    const { fields } = definition as typeof defaultInvoice;
    const catalog = kind === "INVOICE_DETAIL" ? mappingCatalog.invoiceFields : mappingCatalog.returnFields;
    for (const field of catalog.filter((item) => item.required)) {
      if (!fields[field.key]?.trim()) {
        problems.push(`Chưa gán tiêu đề cho trường bắt buộc “${field.label}”.`);
      }
    }
  }
  return problems;
}

export async function saveMapping(
  kind: ProfileKind,
  definition: unknown,
  note: string | null,
): Promise<Mapping> {
  await wait(150);
  const set = mappingSets[setKey[kind]] as ProfileSet<unknown>;
  const problems = previewProblems(kind, definition);
  if (problems.length > 0) {
    fail("PROFILE_INVALID", problems.join("\n"));
  }
  if (JSON.stringify(set.active.definition) === JSON.stringify(definition)) {
    fail("PROFILE_UNCHANGED", "Cấu hình không đổi so với phiên bản đang dùng.");
  }
  const next = {
    version: set.active.version + 1,
    definition: structuredClone(definition),
    note: note?.trim() || null,
    createdAt: new Date().toISOString(),
  };
  set.active = next;
  set.history = [next, ...set.history];
  return getMapping();
}

export async function checkWithMapping(
  kind: ProfileKind,
  path: string,
  definition: unknown,
): Promise<ValidationReport> {
  await wait(300);
  const problems = previewProblems(kind, definition);
  if (problems.length > 0) {
    fail("PROFILE_INVALID", problems.join("\n"));
  }
  const fileName = path.split(/[\\/]/).pop() ?? path;
  return {
    fileName,
    sheet: kind === "DAILY_SUMMARY" ? "EndOfDayDocumentLC" : "Sheet1",
    dataRows: 42,
    blankRows: 0,
    fileDate: fileNameDate(fileName),
    errorCount: 0,
    warningCount: 0,
    importable: true,
    issues: [],
  };
}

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
export {
  activateWorkflowVersion,
  checkWorkflow,
  definitionLifecycle,
  setDefinitionStatus,
  listCriteriaSets,
  listReconcileSets,
  previewCriteria,
  reconcileTableColumns,
  saveCriteriaSet,
  listSourceSchemas,
  previewReconcile,
  previewSourceTable,
  runWorkflowFromEditor,
  saveReconcileSet,
  saveSourceSchema,
  saveWorkflowDraft,
  createWorkflow,
} from "./mockWorkflowEdit";

/** The catalog with the short codes saved in the preview mapping. */
export async function getWorkflowCatalog(): Promise<WorkflowCatalog> {
  const catalog = await editCatalog();
  return { ...catalog, sourceCodes: { ...mappingSets.sourceCodes.active.definition.codes } };
}

/** Header row of a workbook in the preview: the standard columns of each export. */
export async function readWorkbookHeaders(path: string): Promise<WorkbookHeaders> {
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
