// Browser-preview stand-in for the workflow commands (WF-030, WF-031).
// Mirrors the built-in "Đối soát ngày từ dữ liệu đã nhập" template; the
// desktop app reads the real definition and run log from SQLite.

import type {
  AuditRun,
  NodeRunStatus,
  WorkflowDefinition,
  WorkflowGraph,
  WorkflowNodeRun,
  WorkflowRun,
  WorkflowStats,
  WorkflowRunDetail,
  WorkflowSummary,
  WorkflowVersion,
} from "./types";
import * as edit from "./mockWorkflowEdit";
import { SEEDED_RUN_ID, seededAuditRun } from "./mockRunResults";

const KEY = "daily-audit-ledger";
const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

const node = (
  id: string,
  kind: string,
  label: string,
  description: string,
  x: number,
  y: number,
  params: Record<string, unknown> = {},
) => ({ id, kind, label, description, isRule: kind.startsWith("rule."), params, x, y });

const edge = (fromNode: string, fromPort: string, toNode: string, toPort: string, dataLabel: string) => ({
  fromNode,
  fromPort,
  toNode,
  toPort,
  dataLabel,
});

const graph: WorkflowGraph = {
  key: KEY,
  name: "Đối soát ngày từ dữ liệu đã nhập",
  description:
    "Tab Đối soát: lấy báo cáo cuối ngày và chi tiết hóa đơn đã nhập của ngày bán rồi chạy bước 1, 2, 4.",
  version: {
    version: 1,
    status: "ACTIVE",
    origin: "BUILTIN",
    sha256: "0".repeat(64),
    note: "Mẫu có sẵn",
    createdAt: "2026-12-04T09:00:00.000+07:00",
  },
  nodes: [
    node("start", "trigger.manual", "Bắt đầu", "Người dùng bấm chạy.", 0, 200),
    node("daily", "source.ledger", "Dữ liệu đã nhập", "Lô đã nhập của ngày bán.", 220, 80, { file: "daily_report" }),
    node("invoices", "source.ledger", "Dữ liệu đã nhập", "Lô đã nhập của ngày bán.", 220, 320, { file: "invoice_detail" }),
    node("step1_sale", "rule.dg06_sale_line_discount", "Bước 1 · SALE không giảm giá", "Sản phẩm có từ khóa SALE thì không được giảm giá thêm trên dòng.", 480, 400),
    node("step1_stacked", "rule.dg01_stacked_discount", "Bước 1 · Không giảm hai lần", "Mỗi hóa đơn chỉ được giảm ở dòng sản phẩm hoặc ở tổng hóa đơn, không cả hai.", 480, 500),
    node("step2_reconcile", "rule.bc_reconcile", "Bước 2 · {HDCT} ↔ {BC}", "Ghép hóa đơn chi tiết ({HDCT}) với báo cáo cuối ngày ({BC}) theo mã hóa đơn, rồi so các khoản tiền theo cấu hình đối soát.", 480, 200),
    node("step4_returns", "rule.return_pairing", "Bước 4 · Ghép đơn trả với đơn bán", "Trong báo cáo cuối ngày ({BC}), ghép mỗi đơn trả với một đơn bán cùng khách, cùng nhân viên, tiền cộng lại bằng 0.", 480, 40),
    node("merge", "flow.merge_findings", "Gộp kết quả", "Gộp kết quả các bước.", 740, 260),
    node("save", "output.store_run", "Lưu lần đối soát", "Lưu kết quả để xác minh.", 960, 260),
  ],
  edges: [
    edge("start", "start", "daily", "start", "Tín hiệu"),
    edge("start", "start", "invoices", "start", "Tín hiệu"),
    edge("invoices", "data", "step1_sale", "invoices", "Chi tiết hóa đơn"),
    edge("invoices", "data", "step1_stacked", "invoices", "Chi tiết hóa đơn"),
    edge("daily", "data", "step2_reconcile", "daily", "Báo cáo cuối ngày"),
    edge("invoices", "data", "step2_reconcile", "invoices", "Chi tiết hóa đơn"),
    edge("daily", "data", "step4_returns", "daily", "Báo cáo cuối ngày"),
    edge("step1_sale", "findings", "merge", "findings", "Kết quả đối soát"),
    edge("step1_stacked", "findings", "merge", "findings", "Kết quả đối soát"),
    edge("step2_reconcile", "findings", "merge", "findings", "Kết quả đối soát"),
    edge("step4_returns", "findings", "merge", "findings", "Kết quả đối soát"),
    edge("merge", "findings", "save", "findings", "Kết quả đối soát"),
  ],
};

const ruleCodes: Record<string, string[]> = {
  step1_sale: ["DG06"],
  step1_stacked: ["DG01"],
  step2_reconcile: ["BC01", "BC02", "BC03", "BC04", "BC05"],
  step4_returns: ["RT01"],
};

let log: WorkflowRunDetail[] = [];

function steps(run: AuditRun): WorkflowNodeRun[] {
  const hasReport = run.findings.some((f) => f.ruleCode.startsWith("BC"));
  const count = (codes: string[]) => run.findings.filter((f) => codes.includes(f.ruleCode)).length;
  const order = ["start", "daily", "invoices", "step1_sale", "step1_stacked", "step2_reconcile", "step4_returns", "merge", "save"];
  return order.map((nodeId, seq) => {
    const kind = graph.nodes.find((item) => item.id === nodeId)?.kind ?? "";
    const needsReport = nodeId === "step2_reconcile" || nodeId === "step4_returns";
    let status: NodeRunStatus = "SUCCEEDED";
    if (nodeId === "daily" && !hasReport) {
      status = "INSUFFICIENT_DATA";
    } else if (needsReport && !hasReport) {
      status = "SKIPPED";
    }
    const codes = ruleCodes[nodeId] ?? [];
    return {
      seq,
      nodeId,
      nodeKind: kind,
      status,
      skipKind: status === "SKIPPED" ? "UPSTREAM_FAILED" : null,
      skipNode: status === "SKIPPED" ? "daily" : null,
      errorCode: status === "INSUFFICIENT_DATA" ? "LEDGER_DAY_NOT_IMPORTED" : null,
      recordsIn: status === "SUCCEEDED" ? (codes.length > 0 ? 6 : 1) : 0,
      recordsOut: status === "SUCCEEDED" ? (codes.length > 0 ? count(codes) : 1) : 0,
      durationMs: status === "SUCCEEDED" ? 3 + seq : 0,
      missingInputs: nodeId === "merge" && !hasReport ? ["step2_reconcile", "step4_returns"] : [],
      ruleCodes: codes,
    };
  });
}

/** Called by the mock audit when a run (or a re-run) is stored. */
export function recordWorkflowRun(run: AuditRun, rerunOf: string | null): void {
  if (!run.workflowRunId) {
    return;
  }
  const entry: WorkflowRunDetail = {
    run: {
      id: run.workflowRunId,
      key: KEY,
      version: 1,
      businessDate: run.businessDate,
      trigger: rerunOf ? "rerun" : "manual",
      status: run.workflowStatus ?? "COMPLETED",
      startedAt: run.startedAt,
      completedAt: run.startedAt,
      auditRunId: run.id,
      rerunOf,
      rerunnable: true,
    },
    inputs: {
      keywordVersion: null,
      reconcileProfileVersion: null,
      sources: [],
    },
    nodes: steps(run),
    graph,
    definitions: { schemas: [], sets: [], criteria: [], classifications: [] },
    snapshotExact: true,
  };
  log = [entry, ...log];
}

let given: Set<string> | undefined;

export async function listWorkflows(): Promise<WorkflowSummary[]> {
  await wait(40);
  edit.seed(graph);
  await edit.seedOrderWorkflow();
  seedOrderRun();
  // What came with the preview was made by someone else; what is added later is one's own.
  given ??= new Set(edit.createdWorkflows().map((w) => w.key));
  const active = edit.find(KEY, null);
  return [
    { key: KEY, name: active?.definition.name ?? graph.name, activeVersion: active?.info.version ?? null },
    ...edit.createdWorkflows(),
  ].map((w) => ({ ...w, name: renamed.get(w.key) ?? w.name, archived: archived.has(w.key), owned: w.key !== KEY && !given!.has(w.key) }));
}

// --- WF-086: rename, archive, restore, like the core ---------------------

const renamed = new Map<string, string>();
const archived = new Set<string>();

/** The trimmed name when it is 1–80 characters and no other live workflow has it. */
async function checkedName(name: string, exceptKey: string | null): Promise<string> {
  const trimmed = name.trim();
  if (!trimmed || trimmed.length > 80) {
    throw { code: "WORKFLOW_NAME_INVALID", message: "Tên quy trình cần 1–80 ký tự." };
  }
  const live = (await listWorkflows()).filter((w) => !w.archived && w.key !== exceptKey);
  if (live.some((w) => w.name.trim().toLowerCase() === trimmed.toLowerCase())) {
    throw { code: "WORKFLOW_NAME_TAKEN", message: "Đã có quy trình mang tên này; chọn tên khác." };
  }
  return trimmed;
}

export async function createWorkflow(name: string, definition: WorkflowDefinition): Promise<string> {
  return edit.createWorkflow(await checkedName(name, null), definition);
}

export async function renameWorkflow(key: string, name: string): Promise<void> {
  renamed.set(key, await checkedName(name, key));
}

export async function archiveWorkflow(key: string): Promise<void> {
  await wait(40);
  if (archived.has(key)) {
    throw { code: "WORKFLOW_ALREADY_ARCHIVED", message: "Quy trình này đã được lưu trữ." };
  }
  archived.add(key);
}

export async function restoreWorkflow(key: string): Promise<void> {
  if (!archived.has(key)) {
    throw { code: "WORKFLOW_NOT_ARCHIVED", message: "Quy trình này đang hiện, không cần hiện lại." };
  }
  const name = (await listWorkflows()).find((w) => w.key === key)?.name ?? "";
  await checkedName(name, key);
  archived.delete(key);
}

/** WF-093: the seeded run of the order-grain workflow, logged once. */
function seedOrderRun(): void {
  const order = edit.createdWorkflows().find((w) => w.name === "Đối soát theo đơn (HDCT ↔ BC)");
  const found = order && edit.find(order.key, 1);
  if (!order || !found || log.some((entry) => entry.run.auditRunId === SEEDED_RUN_ID)) {
    return;
  }
  const graph = edit.graphOf(order.key, found);
  log = [
    ...log,
    {
      run: {
        id: "mock-workflow-run-order-grain",
        key: order.key,
        version: 1,
        businessDate: seededAuditRun.businessDate,
        trigger: "manual",
        status: "COMPLETED",
        startedAt: seededAuditRun.startedAt,
        completedAt: seededAuditRun.startedAt,
        auditRunId: SEEDED_RUN_ID,
        rerunOf: null,
        rerunnable: false,
      },
      definitions: { schemas: [], sets: [], criteria: [], classifications: [] },
      snapshotExact: true,
      inputs: null,
      // Preview sample only: every step logged as done; counts are not made up, so 0.
      nodes: graph.nodes.map((node, seq) => ({
        seq,
        nodeId: node.id,
        nodeKind: node.kind,
        status: "SUCCEEDED",
        skipKind: null,
        skipNode: null,
        errorCode: null,
        recordsIn: 0,
        recordsOut: 0,
        durationMs: 0,
        missingInputs: [],
        ruleCodes: [node.params.criteria, node.params.set].filter((code): code is string => typeof code === "string"),
      })),
      graph,
    },
  ];
}

export async function listWorkflowVersions(key: string): Promise<WorkflowVersion[]> {
  await wait(40);
  edit.seed(graph);
  return edit.versions(key);
}

export async function getWorkflowGraph(key: string, version: number | null): Promise<WorkflowGraph> {
  await wait(60);
  if (key !== KEY && !edit.isCreated(key)) {
    throw { code: "WORKFLOW_NOT_FOUND", message: "Không tìm thấy workflow." };
  }
  edit.seed(graph);
  const found = edit.find(key, version);
  if (!found) {
    throw { code: "WORKFLOW_VERSION_NOT_FOUND", message: "Không tìm thấy phiên bản workflow này." };
  }
  return edit.graphOf(key, found);
}

export async function listWorkflowRuns(key: string): Promise<WorkflowRun[]> {
  await wait(60);
  return log.filter((entry) => entry.run.key === key).map((entry) => structuredClone(entry.run));
}

/** Preview stand-in for `get_workflow_stats`: same counts over the in-memory log. */
export async function getWorkflowStats(key: string): Promise<WorkflowStats> {
  await wait(40);
  const runs = log.filter((entry) => entry.run.key === key).map((entry) => entry.run);
  const count = (status: string) => runs.filter((run) => run.status === status).length;
  const durations = runs
    .map((run) => Date.parse(run.completedAt) - Date.parse(run.startedAt))
    .filter((ms) => Number.isFinite(ms));
  return {
    total: runs.length,
    completed: count("COMPLETED"),
    partial: count("PARTIAL"),
    failed: count("FAILED"),
    averageDurationMs:
      durations.length > 0 ? Math.round(durations.reduce((sum, ms) => sum + ms, 0) / durations.length) : null,
    lastRun: runs[0] ? structuredClone(runs[0]) : null,
    createdBy: "ketoan01",
  };
}

export async function getWorkflowRun(workflowRunId: string): Promise<WorkflowRunDetail> {
  await wait(80);
  const found = log.find((entry) => entry.run.id === workflowRunId);
  if (!found) {
    throw { code: "WORKFLOW_RUN_NOT_FOUND", message: "Không tìm thấy lần chạy này." };
  }
  return structuredClone(found);
}
