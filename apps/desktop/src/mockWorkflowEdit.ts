// Browser-preview stand-in for workflow editing (WF-040, WF-041). The
// desktop app uses the Rust catalog and validator; the checks here are a
// small subset so the preview can be clicked through.

import type {
  CatalogNode,
  CatalogPort,
  WorkflowCatalog,
  WorkflowDataType,
  WorkflowDefinition,
  WorkflowGraph,
  WorkflowProblem,
  WorkflowVersion,
} from "./types";

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

const fixed = (name: string, type: WorkflowDataType, required = true, many = false): CatalogPort => ({
  name,
  data: { kind: "fixed", type },
  required,
  many,
});
const byFile = (name: string, required: boolean): CatalogPort => ({ name, data: { kind: "by_file" }, required, many: false });
const fileParam = {
  name: "file",
  label: "Loại tệp",
  kind: { kind: "choice" as const, options: ["daily_report", "invoice_detail", "return_detail"] },
  required: true,
};
const version = (name: string, label: string) => ({ name, label, kind: { kind: "version" as const }, required: false });
const start = [fixed("start", "SIGNAL", false)];
const findingsOut = [fixed("findings", "FINDINGS", false)];

const spec = (
  kind: string,
  label: string,
  description: string,
  inputs: CatalogPort[],
  outputs: CatalogPort[],
  params: CatalogNode["params"] = [],
  status: CatalogNode["status"] = "AVAILABLE",
): CatalogNode => ({ kind, label, description, status, inputs, outputs, params });

export const catalog: WorkflowCatalog = {
  schemaVersion: 1,
  nodes: [
    spec("trigger.manual", "Bấm chạy", "Người dùng bấm “Chạy đối soát”.", [], start),
    spec("trigger.folder", "Theo thư mục", "Chạy khi thư mục có đủ tệp cùng ngày.", [], start, [
      { name: "folder", label: "Thư mục", kind: { kind: "text", max: 260 }, required: true },
    ]),
    spec("source.daily_report", "Tệp báo cáo cuối ngày", "Tệp BAO CAO CUOI NGAY.", [fixed("start", "SIGNAL")], [fixed("file", "SOURCE_FILE", false)]),
    spec("source.invoice_detail", "Tệp chi tiết hóa đơn", "Tệp HOA DON NGAY.", [fixed("start", "SIGNAL")], [fixed("file", "SOURCE_FILE", false)]),
    spec("source.return_detail", "Tệp trả hàng", "Chờ tệp mẫu.", [fixed("start", "SIGNAL")], [fixed("file", "SOURCE_FILE", false)], [], "RESERVED"),
    spec("source.ledger", "Dữ liệu đã nhập", "Dữ liệu đã có trong sổ cho ngày bán.", [fixed("start", "SIGNAL")], [byFile("data", false)], [fileParam]),
    spec("import.validate", "Kiểm tra tệp", "Kiểm tra tiêu đề, kiểu dữ liệu, ngày.", [fixed("file", "SOURCE_FILE")], [fixed("file", "SOURCE_FILE", false), fixed("report", "VALIDATION_REPORT", false)], [fileParam]),
    spec("import.map_columns", "Đọc cột theo cấu hình", "Đọc tệp theo cấu hình cột.", [fixed("file", "SOURCE_FILE")], [byFile("data", false)], [fileParam, version("profile_version", "Phiên bản cấu hình cột")]),
    spec("import.persist", "Ghi vào sổ", "Ghi dữ liệu đã đọc vào sổ.", [byFile("data", true)], [byFile("data", false)], [fileParam]),
    spec("rule.dg06_sale_line_discount", "Bước 1 · SALE không giảm giá", "DG06.", [fixed("invoices", "INVOICE_DETAIL")], findingsOut, [version("keyword_version", "Phiên bản từ khóa SALE")]),
    spec("rule.dg01_stacked_discount", "Bước 1 · Không giảm hai lần", "DG01.", [fixed("invoices", "INVOICE_DETAIL")], findingsOut),
    spec("rule.bc_reconcile", "Bước 2 · Hóa đơn ↔ báo cáo", "BC01 và các phép so.", [fixed("daily", "DAILY_REPORT"), fixed("invoices", "INVOICE_DETAIL")], findingsOut, [version("profile_version", "Phiên bản quy tắc so sánh")]),
    spec("rule.return_pairing", "Bước 4 · Ghép đơn trả với đơn bán", "RT01.", [fixed("daily", "DAILY_REPORT")], findingsOut, [version("profile_version", "Phiên bản quy tắc so sánh")]),
    spec("flow.merge_findings", "Gộp kết quả", "Gộp kết quả của nhiều bước.", [fixed("findings", "FINDINGS", true, true)], findingsOut),
    spec("flow.if_findings", "Rẽ nhánh theo kết quả", "Có kết quả thì đi nhánh “có”.", [fixed("findings", "FINDINGS")], [...findingsOut, fixed("yes", "SIGNAL", false), fixed("no", "SIGNAL", false)], [
      { name: "min_severity", label: "Từ mức", kind: { kind: "choice", options: ["ERROR", "WARNING", "INFO"] }, required: false },
    ]),
    spec("output.store_run", "Lưu lần đối soát", "Lưu kết quả để xác minh.", [fixed("findings", "FINDINGS")], findingsOut),
    spec("output.export_excel", "Xuất Excel", "Chờ APP-013.", [fixed("findings", "FINDINGS")], [], [], "RESERVED"),
  ],
  dataTypes: [
    { type: "SOURCE_FILE", label: "Tệp nguồn" },
    { type: "VALIDATION_REPORT", label: "Kết quả kiểm tra tệp" },
    { type: "DAILY_REPORT", label: "Báo cáo cuối ngày" },
    { type: "INVOICE_DETAIL", label: "Chi tiết hóa đơn" },
    { type: "RETURN_DETAIL", label: "Trả hàng" },
    { type: "FINDINGS", label: "Kết quả đối soát" },
    { type: "SIGNAL", label: "Tín hiệu" },
  ],
};

interface Stored {
  info: WorkflowVersion;
  definition: WorkflowDefinition;
}

let stored: Stored[] = [];

/** Seeds version 1 from the built-in graph the first time. */
export function seed(graph: WorkflowGraph): void {
  if (stored.length > 0) {
    return;
  }
  stored = [
    {
      info: graph.version,
      definition: {
        schema_version: 1,
        name: graph.name,
        ...(graph.description ? { description: graph.description } : {}),
        nodes: graph.nodes.map((n) => ({
          id: n.id,
          type: n.kind,
          params: n.params,
          ...(n.x !== null && n.y !== null ? { position: { x: n.x, y: n.y } } : {}),
        })),
        edges: graph.edges.map((e) => ({ from: { node: e.fromNode, port: e.fromPort }, to: { node: e.toNode, port: e.toPort } })),
      },
    },
  ];
}

const label = (type: WorkflowDataType | null) => catalog.dataTypes.find((d) => d.type === type)?.label ?? "";

export function graphOf(key: string, entry: Stored): WorkflowGraph {
  const { definition } = entry;
  return {
    key,
    name: definition.name,
    description: definition.description ?? null,
    version: structuredClone(entry.info),
    nodes: definition.nodes.map((n) => {
      const s = catalog.nodes.find((c) => c.kind === n.type);
      return {
        id: n.id,
        kind: n.type,
        label: s?.label ?? n.type,
        description: s?.description ?? "",
        isRule: n.type.startsWith("rule."),
        params: { ...n.params },
        x: n.position?.x ?? null,
        y: n.position?.y ?? null,
      };
    }),
    edges: definition.edges.map((e) => {
      const from = definition.nodes.find((n) => n.id === e.from.node);
      const port = catalog.nodes.find((c) => c.kind === from?.type)?.outputs.find((p) => p.name === e.from.port);
      const file = typeof from?.params.file === "string" ? from.params.file : "";
      const type: WorkflowDataType | null =
        port?.data.kind === "fixed"
          ? port.data.type
          : ({ daily_report: "DAILY_REPORT", invoice_detail: "INVOICE_DETAIL", return_detail: "RETURN_DETAIL" } as Record<string, WorkflowDataType>)[file] ?? null;
      return { fromNode: e.from.node, fromPort: e.from.port, toNode: e.to.node, toPort: e.to.port, dataLabel: label(type) };
    }),
  };
}

export function versions(): WorkflowVersion[] {
  return stored.map((entry) => structuredClone(entry.info)).sort((a, b) => b.version - a.version);
}

export function find(version: number | null): Stored | undefined {
  return version === null ? stored.find((entry) => entry.info.status === "ACTIVE") : stored.find((entry) => entry.info.version === version);
}

export async function getWorkflowCatalog(): Promise<WorkflowCatalog> {
  await wait(30);
  return structuredClone(catalog);
}

export async function checkWorkflow(key: string, definition: WorkflowDefinition): Promise<WorkflowProblem[]> {
  await wait(60);
  const problems: WorkflowProblem[] = [];
  const ids = new Set<string>();
  for (const node of definition.nodes) {
    if (ids.has(node.id)) {
      problems.push({ code: "WORKFLOW_DUPLICATE_ID", message: `Mã bước “${node.id}” bị trùng.`, node: node.id, edge: null });
    }
    ids.add(node.id);
    const s = catalog.nodes.find((c) => c.kind === node.type);
    for (const input of s?.inputs ?? []) {
      if (input.required && !definition.edges.some((e) => e.to.node === node.id && e.to.port === input.name)) {
        problems.push({ code: "WORKFLOW_INPUT_UNCONNECTED", message: `Cổng “${input.name}” của bước “${node.id}” chưa nối.`, node: node.id, edge: null });
      }
    }
    if (key === "daily-audit-ledger" && (node.type.startsWith("import.") || (node.type.startsWith("source.") && node.type !== "source.ledger"))) {
      problems.push({ code: "WORKFLOW_LEDGER_FILES", message: "Quy trình của tab Đối soát đọc dữ liệu đã nhập.", node: node.id, edge: null });
    }
  }
  definition.edges.forEach((edge, index) => {
    if (!ids.has(edge.from.node) || !ids.has(edge.to.node)) {
      problems.push({ code: "WORKFLOW_EDGE_UNKNOWN_NODE", message: "Đường nối tới bước không có.", node: null, edge: index });
    }
  });
  if (!definition.name.trim()) {
    problems.push({ code: "WORKFLOW_NAME_EMPTY", message: "Workflow cần có tên.", node: null, edge: null });
  }
  return problems;
}

export async function saveWorkflowDraft(key: string, definition: WorkflowDefinition, note: string | null): Promise<number> {
  await wait(120);
  const problems = await checkWorkflow(key, definition);
  if (problems.length > 0) {
    throw { code: "WORKFLOW_INVALID", message: problems.map((p) => p.message).join(" ") };
  }
  const next = Math.max(0, ...stored.map((entry) => entry.info.version)) + 1;
  stored.push({
    info: { version: next, status: "DRAFT", origin: "USER", sha256: next.toString(16).padStart(64, "0"), note, createdAt: new Date().toISOString() },
    definition: structuredClone(definition),
  });
  return next;
}

export async function activateWorkflowVersion(_key: string, version: number, note: string | null): Promise<void> {
  await wait(80);
  const target = stored.find((entry) => entry.info.version === version);
  if (!target) {
    throw { code: "WORKFLOW_VERSION_NOT_FOUND", message: "Không tìm thấy phiên bản workflow này." };
  }
  if (target.info.status === "ACTIVE") {
    throw { code: "WORKFLOW_ALREADY_ACTIVE", message: "Phiên bản này đang được dùng." };
  }
  for (const entry of stored) {
    if (entry.info.status === "ACTIVE") {
      entry.info.status = "RETIRED";
    }
  }
  target.info.status = "ACTIVE";
  if (note) {
    target.info.note = note;
  }
}
