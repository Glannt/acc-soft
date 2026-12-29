import type {
  CriterionUse,
  AppStatus,
  AuditRun,
  Finding,
  FindingDetail,
  ReviewEvent,
  ReviewStatus,
  ListedRecords, RunRecords, RunResults,
  RunSummary,
  Mapping,
  ProfileKind,
  ProfileSet,
  WorkbookColumns,
  WorkbookHeaders,
  WorkflowCatalog,
  OperatorInfo,
  LicenseView,
} from "./types";
import operatorsJson from "./seeds/operators.json";
import { recordWorkflowRun } from "./mockWorkflow";
import * as flow from "./mockWorkflow";
import * as edit from "./mockWorkflowEdit";
import { SEEDED_RUN_ID, seededAuditRun, seededRecords, seededResults } from "./mockRunResults";
import { getWorkflowCatalog as editCatalog } from "./mockWorkflowEdit";
export {
  archiveWorkflow,
  createWorkflow,
  getWorkflowGraph,
  getWorkflowRun,
  getWorkflowStats,
  listWorkflowRuns,
  listWorkflows,
  renameWorkflow,
  restoreWorkflow,
} from "./mockWorkflow";
export {
  dismissReceivedWorkflow,
  findRecipient,
  listReceivedWorkflows,
  prepareWorkflowCopy,
  receiveWorkflow,
  sendWorkflowCopy,
  sharingSettings,
} from "./mockTransfers";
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


export async function getStatus(): Promise<AppStatus> {
  await wait(120);
  return {
    databasePath: "C:\\Users\\...\\AppData\\Roaming\\com.accsoft.kiotviet-audit\\audit.sqlite",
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
    policyVersion: run.policyVersion,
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

export async function loadRunRecords(runId: string, nodeId: string | null): Promise<RunRecords> {
  await wait(80);
  const of = ({ records }: ListedRecords): ListedRecords => {
    const kept = runId === SEEDED_RUN_ID ? records.filter((r) => !nodeId || r.steps.includes(nodeId)) : [];
    return { total: kept.length, records: structuredClone(kept) };
  };
  return { passed: of(seededRecords.passed), undecided: of(seededRecords.undecided) };
}

export async function getFindingDetail(findingId: string): Promise<FindingDetail> {
  await wait(120);
  const [run, finding] = locate(findingId);
  return {
    finding: structuredClone(finding),
    evidence: { policy_version: run.policyVersion },
    run: summary(run),
    events: events.get(findingId) ?? [],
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
  reconcile: seedSet("RECONCILE", defaultReconcile, "Mặc định: BC02–BC05"),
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

/** Mirrors `workflow_store::criterion_usage` over the mock workflows. */
export async function criterionUsage(key: string): Promise<CriterionUse[]> {
  const sets = await edit.definitionsCopying(key);
  const workflows = await flow.listWorkflows();
  const out: CriterionUse[] = [];
  for (const set of sets) {
    const using: CriterionUse["workflows"] = [];
    for (const w of workflows) {
      const versions: number[] = [];
      for (const v of await flow.listWorkflowVersions(w.key)) {
        const graph = await flow.getWorkflowGraph(w.key, v.version);
        const param = set.kind === "CLASSIFICATION" ? "classification" : "criteria";
        if (graph.nodes.some((n) => n.params[param] === set.key)) {
          versions.push(v.version);
        }
      }
      if (versions.length > 0) {
        using.push({ key: w.key, name: w.name, versions });
      }
    }
    if (set.kind === "CLASSIFICATION" && using.length === 0) {
      continue; // Every change of a step makes a new one.
    }
    out.push({ kind: set.kind, set_key: set.key, set_name: set.name, workflows: using });
  }
  return out;
}

/** WF-113: the Rust catalog, copied by `operators_test.rs` (which fails when it drifts). */
export async function listOperators(): Promise<OperatorInfo[]> {
  return structuredClone(operatorsJson as OperatorInfo[]);
}
export {
  checkWorkflow,
  listCriteriaSets,
  listCriteriaLibrary,
  listClassifications,
  saveClassification,
  previewClassification,
  saveLibraryCriterion,
  archiveLibraryCriterion,
  listReconcileSets,
  previewCriteria,
  reconcileTableColumns,
  saveCriteriaSet,
  listSourceSchemas,
  previewReconcile,
  previewSourceTable,
  readSourceRows,
  readCardLines,
  previewLink,
  reportTableCatalog,
  runWorkflowFromEditor,
  readRunFiles,
  scanRunFolder,
  runWorkflowDraft,
  saveReconcileSet,
  saveSourceSchema,
  overwriteWorkflowVersion,
  getVersionDraft,
  saveVersionDraft,
  discardVersionDraft,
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

// ---- licensing preview (LIC-006): a full-rights session, or one picked by ?license=…

const ALL_PERMS = [
  "workflow.view",
  "workflow.edit",
  "workflow.run",
  "run.view",
  "run.export",
  "config.reconcile.edit",
  "config.criteria.edit",
  "settings.edit",
  "license.view",
];

const SIGNED_OUT: LicenseView = {
  signedIn: false,
  accountId: null,
  displayName: null,
  perms: [],
  expiresAt: null,
  mode: null,
  reason: null,
};

function mockSession(reason: LicenseView["reason"]): LicenseView {
  return {
    signedIn: true,
    accountId: "ketoan01",
    displayName: "Người dùng cục bộ",
    perms: reason
      ? ["run.view", "license.view"]
      : flag === "account"
        ? ["workflow.view", "workflow.run", "run.view", "run.export", "license.view"]
        : ALL_PERMS,
    expiresAt: "2026-12-21T00:00:00Z",
    mode: reason ? "READ_ONLY" : "FULL",
    reason,
  };
}

const MOCK_READ_ONLY: Record<string, LicenseView["reason"]> = {
  expired: "EXPIRED",
  blocked: "BLOCKED",
  clock: "CLOCK_ROLLBACK",
};

// `?license=signedout` shows the waiting screen (open from PortableSoftwareHub); `expired|blocked|clock` the read-only banner; `account` the role of that name.
const flag = new URLSearchParams(typeof location === "undefined" ? "" : location.search).get("license");
let mockView: LicenseView =
  flag === "signedout" ? SIGNED_OUT : mockSession(flag ? (MOCK_READ_ONLY[flag] ?? null) : null);

export async function licenseStatus(): Promise<LicenseView> {
  return mockView;
}

/** `?license=offline`: a full session whose "Làm mới" fails, to show the error toast. */
export async function licenseRefresh(): Promise<LicenseView> {
  if (flag === "offline") {
    throw { code: "NETWORK_UNAVAILABLE", message: "Không kết nối được máy chủ. Kiểm tra mạng rồi thử lại." };
  }
  mockView = mockSession(null);
  return mockView;
}
