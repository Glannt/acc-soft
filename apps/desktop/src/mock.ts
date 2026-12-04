import type {
  AppStatus,
  AuditRun,
  BusinessDay,
  DailySummaryRow,
  ImportBatch,
  ImportKind,
  ImportOutcome,
  InvoiceRow,
  ValidationReport,
} from "./types";
import { fileNameDate, formatDate } from "./lib/format";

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
  const findings: AuditRun["findings"] = [
    {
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
  return {
    id: id(),
    businessDate: date,
    invoiceFile: day.invoiceFile,
    dailyFile: day.dailyFile,
    startedAt: new Date().toISOString(),
    policyVersion: "CR-001/1",
    errorCount: findings.filter((finding) => finding.severity === "ERROR").length,
    infoCount: findings.filter((finding) => finding.severity === "INFO").length,
    findings,
  };
}
