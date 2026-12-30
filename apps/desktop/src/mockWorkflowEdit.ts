// Browser-preview stand-in for workflow editing (WF-040, WF-041). The
// desktop app uses the Rust catalog and validator; the checks here are a
// small subset so the preview can be clicked through.

import { seededAuditRun, seededRecords, seededResults } from "./mockRunResults";
import { SEEDED_RUN_ID } from "./mockRunResults";
import type {
  SourceRows,
  CatalogNode,
  CatalogPort,
  DefinitionVersion,
  CombineChoice, RunDays,
  EditorRun,
  FileSummary,
  LeftOutFiles,
  ScannedFile,
  CheckInput,
  CheckPreview,
  ClassificationDefinition,
  ClassificationPreview,
  ConditionalRule,
  CriteriaRule,
  CriteriaSetDefinition,
  CriterionDefinition,
  CriterionUse,
  LibrarySave,
  PreviewSource,
  ReconcilePreview,
  ReconcilePreviewSide,
  ReconcileSetDefinition,
  ReportTableCatalog,
  ReportTableSpec,
  CardLines,
  LinkPreview,
  SourceRecord,
  SchemaColumn,
  SchemaTable,
  SourceSchemaDefinition,
  WorkflowCatalog,
  WorkflowDataType,
  WorkflowDefinition,
  WorkflowGraph,
  WorkflowProblem,
  WorkflowVersion,
  VersionDraft,
} from "./types";
import { outputsOf } from "./lib/workflowEditor";
import orderSeedJson from "./seeds/hdct-bc-theo-don.json";
import saleConditionalJson from "../../../crates/audit-core/tests/fixtures/sale_rules_conditional.json";

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

const fixed = (name: string, type: WorkflowDataType, required = true, many = false): CatalogPort => ({
  name,
  data: { kind: "fixed", type },
  required,
  many,
});
const version = (name: string, label: string) => ({ name, label, kind: { kind: "version" as const }, required: false });
const tableParam = (name: string, label: string) => ({ name, label, kind: { kind: "text" as const, max: 40 }, required: false });
const start = [fixed("start", "SIGNAL", false)];
const findingsOut = [fixed("findings", "FINDINGS", false)];

/** As `excel` in the Rust catalog. */
const EXCEL_WORDS: Record<string, string> = {
  "source.excel": "Get Data › From Workbook",
  "source.files": "Get Data › From Folder",
  "table.combine": "Combine Files",
  "source.folder": "Get Data › From Folder",
  "reconcile.tables": "so hai sheet theo mã",
  "check.criteria": "IF, tô màu có điều kiện",
  "table.filter": "Filter (Lọc), ẩn cột",
  "table.group": "Group By, PivotTable",
  "table.totals": "SUM",
  "table.link": "VLOOKUP, nhưng lấy mọi dòng khớp",
  "table.classify": "IF nhiều nhánh",
  "output.excel": "Save As",
};

const spec = (
  kind: string,
  label: string,
  description: string,
  inputs: CatalogPort[],
  outputs: CatalogPort[],
  params: CatalogNode["params"] = [],
  status: CatalogNode["status"] = "AVAILABLE",
): CatalogNode => ({ kind, label, description, excel: EXCEL_WORDS[kind] ?? null, guide: "", status, inputs, outputs, params });

export const catalog: WorkflowCatalog = {
  schemaVersion: 1,
  sourceCodes: { DAILY_SUMMARY: "BC", INVOICE_DETAIL: "HDCT", RETURN_DETAIL: "HDTH" },
  nodes: [
    spec("trigger.manual", "Bắt đầu", "Quy trình chạy từ đây khi bạn bấm Chạy.", [], start),
    spec("source.excel", "Lấy một tệp Excel", "Khi dữ liệu nằm trong một tệp. Bạn khai báo cột một lần, mỗi lần chạy chọn tệp.", [fixed("start", "SIGNAL")], [fixed("table", "SOURCE_TABLE", false)], [
      { name: "schema", label: "Khai báo cột", kind: { kind: "text", max: 64 }, required: true },
      version("schema_version", "Phiên bản khai báo cột"),
    ]),
    spec("source.files", "Lấy cả thư mục", "Khi dữ liệu nằm trong nhiều tệp cùng mẫu cột. Tên tệp đặt thế nào cũng được, ngày lấy từ dữ liệu.", [fixed("start", "SIGNAL")], [fixed("files", "SOURCE_FILES", false)], [
      { name: "schema", label: "Khai báo cột", kind: { kind: "text", max: 64 }, required: true },
      version("schema_version", "Phiên bản khai báo cột"),
    ]),
    spec("table.combine", "Gộp các tệp", "Nối các tệp của Lấy cả thư mục thành một bảng. Đơn có ở nhiều tệp chỉ giữ một.", [fixed("files", "SOURCE_FILES")], [{ ...fixed("table", "SOURCE_TABLE", false), label: "Bảng đã gộp" }, { ...fixed("duplicates", "SOURCE_TABLE", false), label: "Đơn trùng" }], [
      { name: "date_column", label: "Cột ngày", kind: { kind: "text", max: 64 }, required: false },
      { name: "duplicate_key", label: "Nhận ra đơn trùng theo", kind: { kind: "list", max_items: 3, max_chars: 64 }, required: false },
    ]),
    spec("source.folder", "Thư mục Excel", "Khi có nhiều tệp cùng mẫu cột và tên tệp có ngày. Chạy riêng từng ngày hoặc gộp thành một bảng.", [fixed("start", "SIGNAL")], [fixed("table", "SOURCE_TABLE", false), fixed("findings", "FINDINGS", false)], [
      { name: "schema", label: "Khai báo cột", kind: { kind: "text", max: 64 }, required: true },
      version("schema_version", "Phiên bản khai báo cột"),
      { name: "mode", label: "Cách chạy", kind: { kind: "choice", options: ["each_day", "merged"] }, required: false },
      { name: "code_column", label: "Cột mã đơn", kind: { kind: "text", max: 64 }, required: false },
    ]),
    spec("reconcile.tables", "Đối soát hai bảng", "Khi cần so hai bảng theo mã, ví dụ hóa đơn với báo cáo. Ra mỗi mã một dòng, kèm chênh lệch.", [fixed("left", "SOURCE_TABLE"), fixed("right", "SOURCE_TABLE")], [fixed("table", "RECONCILE_TABLE", false), fixed("findings", "FINDINGS", false)], [
      { name: "set", label: "Cấu hình đối soát", kind: { kind: "text", max: 64 }, required: true },
      version("set_version", "Phiên bản cấu hình đối soát"),
      tableParam("left_table", "Bảng trái"),
      tableParam("right_table", "Bảng phải"),
    ]),
    spec("check.criteria", "Kiểm tra điều kiện", "Khi cần tìm dòng không đúng quy tắc bạn đặt. Đọc một bảng hoặc một bảng đối soát.", [fixed("table", "SOURCE_TABLE", false), fixed("reconcile", "RECONCILE_TABLE", false)], findingsOut, [
      { name: "criteria", label: "Bộ tiêu chí", kind: { kind: "text", max: 64 }, required: true },
      version("criteria_version", "Phiên bản bộ tiêu chí"),
      { name: "group_column", label: "Cột nhóm", kind: { kind: "text", max: 64 }, required: false },
      { name: "group_pass", label: "Nhóm đạt khi", kind: { kind: "choice", options: ["all", "any"] }, required: false },
      tableParam("table", "Bảng"),
    ]),
    spec("table.filter", "Lọc dòng, chọn cột", "Khi chỉ cần một số dòng hoặc một số cột. Không đổi giá trị.", [fixed("table", "SOURCE_TABLE")], [fixed("table", "SOURCE_TABLE", false)], [
      { name: "columns", label: "Cột giữ lại", kind: { kind: "list", max_items: 200, max_chars: 64 }, required: true },
      { name: "row_column", label: "Lọc dòng theo cột", kind: { kind: "text", max: 64 }, required: false },
      { name: "row_values", label: "Giữ dòng có giá trị", kind: { kind: "list", max_items: 50, max_chars: 200 }, required: false },
      { name: "range_column", label: "Lọc theo khoảng ngày", kind: { kind: "text", max: 64 }, required: false },
      tableParam("table", "Bảng"),
    ]),
    spec("table.group", "Gom dòng", "Khi muốn nhiều dòng thành một, ví dụ các dòng hàng thành một dòng mỗi đơn.", [fixed("table", "SOURCE_TABLE")], [fixed("table", "SOURCE_TABLE", false)], [
      { name: "group_by", label: "Nhóm theo", kind: { kind: "list", max_items: 5, max_chars: 64 }, required: true },
      { name: "once", label: "Lấy 1 lần", kind: { kind: "list", max_items: 200, max_chars: 64 }, required: false },
      { name: "sum", label: "Cộng dồn", kind: { kind: "list", max_items: 200, max_chars: 64 }, required: false },
      { name: "join", label: "Gộp chữ", kind: { kind: "list", max_items: 200, max_chars: 64 }, required: false },
      { name: "min", label: "Nhỏ nhất", kind: { kind: "list", max_items: 200, max_chars: 64 }, required: false },
      { name: "max", label: "Lớn nhất", kind: { kind: "list", max_items: 200, max_chars: 64 }, required: false },
      { name: "by_day", label: "Gom theo ngày", kind: { kind: "list", max_items: 5, max_chars: 64 }, required: false },
      { name: "by_month", label: "Gom theo tháng", kind: { kind: "list", max_items: 5, max_chars: 64 }, required: false },
      { name: "count", label: "Đếm số dòng", kind: { kind: "choice", options: ["lines"] }, required: false },
      { name: "split", label: "Tách thành cột", kind: { kind: "split", max_items: 12, max_chars: 80 }, required: false },
      tableParam("table", "Bảng"),
    ]),
    spec("table.totals", "Tính tổng", "Khi cần tổng của cả bảng để so sánh. Ra một dòng; có ô trống thì tổng đó chưa có giá trị.", [fixed("left", "SOURCE_TABLE"), fixed("right", "SOURCE_TABLE", false)], [fixed("table", "SOURCE_TABLE", false)], [
      { name: "totals", label: "Các tổng", kind: { kind: "totals", max_items: 50, max_columns: 20, max_chars: 80 }, required: true },
      tableParam("left_table", "Bảng trái"),
      tableParam("right_table", "Bảng phải"),
    ]),
    spec("table.link", "Dò và ghép bảng", "Khi cần tìm dòng tương ứng ở bảng khác. Lấy mọi dòng khớp; dòng không khớp vẫn giữ.", [fixed("left", "SOURCE_TABLE"), fixed("right", "SOURCE_TABLE")], [fixed("table", "SOURCE_TABLE", false)], [
      { name: "link", label: "Cách ghép", kind: { kind: "link", max_keys: 5, max_conditions: 5, max_columns: 100, max_minutes: 527040, max_chars: 80 }, required: true },
      tableParam("left_table", "Bảng trái"),
      tableParam("right_table", "Bảng phải"),
    ]),
    spec("table.classify", "Phân loại", "Khi cần chia dòng thành từng loại bạn đặt. Mỗi loại một nhánh ra.", [fixed("table", "SOURCE_TABLE")], [
      { ...fixed("unclassified", "SOURCE_TABLE", false), label: "Chưa phân loại" },
      { ...fixed("insufficient", "SOURCE_TABLE", false), label: "Chưa đủ dữ liệu" },
      { ...fixed("all", "SOURCE_TABLE", false), label: "Tất cả" },
    ], [
      { name: "classification", label: "Điều kiện phân loại", kind: { kind: "text", max: 64 }, required: true },
      version("classification_version", "Phiên bản điều kiện phân loại"),
      { name: "classes", label: "Các loại", kind: { kind: "classes", max_items: 12, max_chars: 80 }, required: true },
      { name: "column", label: "Mã cột kết quả", kind: { kind: "text", max: 40 }, required: true },
      { name: "column_name", label: "Tên cột kết quả", kind: { kind: "text", max: 80 }, required: true },
      tableParam("table", "Bảng"),
    ]),
    spec("output.excel", "Xuất Excel", "Khi cần gửi hoặc lưu kết quả. Ghi tệp mới, tô màu dòng; không sửa tệp đã nạp.", [fixed("findings", "FINDINGS", true, true)], [], [
      { name: "mode", label: "Kiểu tệp", kind: { kind: "choice", options: ["report", "copy"] }, required: false },
      { name: "name", label: "Tên tệp", kind: { kind: "text", max: 80 }, required: false },
      { name: "error_color", label: "Màu dòng Lỗi", kind: { kind: "color", default: "#FFC7CE" }, required: false },
      { name: "warning_color", label: "Màu dòng Cảnh báo", kind: { kind: "color", default: "#FFEB9C" }, required: false },
      { name: "info_color", label: "Màu dòng Thông tin", kind: { kind: "color", default: "#BDD7EE" }, required: false },
    ]),
    spec("flow.merge_findings", "Gộp kết quả", "Gộp kết quả của nhiều bước.", [fixed("findings", "FINDINGS", true, true)], findingsOut, [], "LEGACY"),
    spec("output.store_run", "Lưu lần đối soát", "Bản cũ: kết quả giờ được gom tự động và lưu bằng nút “Lưu lần đối soát”.", [fixed("findings", "FINDINGS")], findingsOut, [], "LEGACY"),
  ],
  dataTypes: [
    { type: "SOURCE_FILE", label: "Tệp nguồn" },
    { type: "VALIDATION_REPORT", label: "Kết quả kiểm tra tệp" },
    { type: "DAILY_REPORT", label: "Báo cáo cuối ngày" },
    { type: "INVOICE_DETAIL", label: "Chi tiết hóa đơn" },
    { type: "RETURN_DETAIL", label: "Trả hàng" },
    { type: "SOURCE_TABLE", label: "Bảng từ tệp Excel" },
    { type: "SOURCE_FILES", label: "Danh sách tệp" },
    { type: "RECONCILE_TABLE", label: "Bảng đối soát" },
    { type: "FINDINGS", label: "Kết quả đối soát" },
    { type: "SIGNAL", label: "Tín hiệu" },
  ],
};

interface Stored {
  info: WorkflowVersion;
  definition: WorkflowDefinition;
}

let stored: Stored[] = [];
/** Workflows the user created in the preview (WF-086), by key. */
const created = new Map<string, { name: string; stored: Stored[] }>();
const entriesOf = (key: string): Stored[] => created.get(key)?.stored ?? stored;

/** The user's workflows, oldest first. */
export const createdWorkflows = () =>
  [...created].map(([key, w]) => ({
    key,
    name: w.name,
    activeVersion: w.stored.find((entry) => entry.info.status === "ACTIVE")?.info.version ?? null,
  }));

export const isCreated = (key: string) => created.has(key);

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
      const port = from && outputsOf(catalog, from).find((p) => p.name === e.from.port);
      const file = typeof from?.params.file === "string" ? from.params.file : "";
      const type: WorkflowDataType | null =
        port?.data.kind === "fixed"
          ? port.data.type
          : ({ daily_report: "DAILY_REPORT", invoice_detail: "INVOICE_DETAIL", return_detail: "RETURN_DETAIL" } as Record<string, WorkflowDataType>)[file] ?? null;
      return { fromNode: e.from.node, fromPort: e.from.port, toNode: e.to.node, toPort: e.to.port, dataLabel: label(type), branch: port?.label ?? null };
    }),
  };
}

export function versions(key: string): WorkflowVersion[] {
  return entriesOf(key).map((entry) => structuredClone(entry.info)).sort((a, b) => b.version - a.version);
}

export function find(key: string, version: number | null): Stored | undefined {
  const all = entriesOf(key);
  return version === null ? all.find((entry) => entry.info.status === "ACTIVE") : all.find((entry) => entry.info.version === version);
}

export async function getWorkflowCatalog(): Promise<WorkflowCatalog> {
  await wait(30);
  return structuredClone(catalog);
}

export async function checkWorkflow(definition: WorkflowDefinition): Promise<WorkflowProblem[]> {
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
    const inputs = s?.inputs ?? [];
    if (inputs.length > 1 && inputs.every((input) => !input.required)) {
      const count = inputs.filter((input) => definition.edges.some((e) => e.to.node === node.id && e.to.port === input.name)).length;
      if (count !== 1) {
        problems.push({ code: count === 0 ? "WORKFLOW_INPUT_UNCONNECTED" : "WORKFLOW_INPUT_CHOICE_AMBIGUOUS", message: `Bước “${node.id}” cần nối đúng một cổng vào.`, node: node.id, edge: null });
      }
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

/** Drafts of the preview by `key@version` (CR-007), like the core's workflow_draft. */
const drafts = new Map<string, VersionDraft>();

export async function getVersionDraft(key: string, version: number): Promise<VersionDraft | null> {
  await wait(40);
  const draft = drafts.get(`${key}@${version}`);
  return draft ? structuredClone(draft) : null;
}

export async function saveVersionDraft(key: string, version: number, definition: WorkflowDefinition): Promise<void> {
  await wait(60);
  drafts.set(`${key}@${version}`, { baseVersion: version, definition: structuredClone(definition), updatedAt: new Date().toISOString() });
}

export async function discardVersionDraft(key: string, version: number): Promise<void> {
  await wait(40);
  drafts.delete(`${key}@${version}`);
}

/** Creates a workflow whose v1 draft is `definition` (WF-086), like the core. */
export async function createWorkflow(name: string, definition: WorkflowDefinition): Promise<string> {
  await wait(80);
  const trimmed = name.trim();
  if (!trimmed || trimmed.length > 80) {
    throw { code: "WORKFLOW_NAME_INVALID", message: "Tên quy trình cần 1–80 ký tự." };
  }
  // Name clashes are checked by mockWorkflow.createWorkflow, which sees renames and archives.
  const key = `user-${created.size + 1}`;
  created.set(key, {
    name: trimmed,
    stored: [
      {
        info: { version: 1, status: "DRAFT", origin: "USER", sha256: "1".padStart(64, "0"), note: null, createdAt: new Date().toISOString() },
        definition: { ...structuredClone(definition), name: trimmed },
      },
    ],
  });
  return key;
}

// --- Excel file schemas (WF-073) --------------------------------------------

const schemas = new Map<string, DefinitionVersion<SourceSchemaDefinition>[]>();

/** The newest version of every Excel file schema in the preview. */
export async function listSourceSchemas(): Promise<DefinitionVersion<SourceSchemaDefinition>[]> {
  await wait(80);
  return [...schemas.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([, versions]) => withColumns(versions[versions.length - 1]));
}

/** Saves a schema as a new draft; the preview checks only the short code and columns. */
export async function saveSourceSchema(
  key: string,
  definition: SourceSchemaDefinition,
  reason: string | null,
): Promise<DefinitionVersion<SourceSchemaDefinition>> {
  await wait(120);
  const problems: string[] = [];
  if (!/^[A-Z0-9]{1,10}$/.test(definition.code)) {
    problems.push(`Mã “${definition.code}” chỉ gồm chữ in hoa A–Z và số, tối đa 10 ký tự.`);
  }
  if (definition.layout.kind !== "KIOTVIET_DAILY_REPORT" && definition.columns.length === 0) {
    problems.push("Chưa khai báo cột nào.");
  }
  if (problems.length > 0) {
    throw { code: "DEFINITION_INVALID", message: problems.join("\n") };
  }
  const versions = schemas.get(key) ?? [];
  const newest = versions[versions.length - 1];
  if (newest && JSON.stringify(newest.definition) === JSON.stringify(definition)) {
    return withColumns(newest);
  }
  const saved: DefinitionVersion<SourceSchemaDefinition> = {
    key,
    // CR-023 §3.5: "Lưu" rewrites the newest version.
    version: newest?.version ?? 1,
    status: "DRAFT",
    definition,
    sha256: "preview",
    changeReason: reason,
    createdAt: new Date().toISOString(),
  };
  schemas.set(key, [...versions.slice(0, newest ? -1 : versions.length), saved]);
  return withColumns(saved);
}

// shortcut: a few of the 20 preset columns, enough to click through the preview;
// the desktop app gets the full list from Rust.
const PRESET_COLUMNS: SchemaColumn[] = [
  { key: "document_code", label: "Mã chứng từ", type: "CODE", required: false },
  { key: "payment_method", label: "Phương thức thanh toán", type: "CODE", required: false },
  { key: "gross_amount", label: "Tổng tiền hàng", type: "MONEY", required: false },
  { key: "discount_amount", label: "Giảm giá", type: "MONEY", required: false },
  { key: "paid_amount", label: "Thực thu", type: "MONEY", required: false },
  { key: "debt_amount", label: "Ghi nợ", type: "MONEY", required: false },
  { key: "staff_name", label: "Nhân viên", type: "TEXT", required: false },
  { key: "payment_group", label: "Nhóm thanh toán", type: "TEXT", required: false },
  { key: "payment_group_row", label: "Dòng nhóm thanh toán (Excel)", type: "CODE", required: false },
  { key: "sale_date", label: "Ngày bán", type: "DATE_TIME", required: false },
];

// shortcut: the total tables' columns as Rust gives them (CR-038), kept by hand.
const TOTAL_COLUMNS: SchemaColumn[] = [
  { key: "record_type", label: "Loại dòng", type: "CODE", required: false },
  { key: "section", label: "Phần", type: "TEXT", required: false },
  { key: "payment_method", label: "Phương thức thanh toán", type: "CODE", required: false },
  { key: "label", label: "Nhãn", type: "TEXT", required: false },
  { key: "document_count", label: "Số chứng từ", type: "QUANTITY", required: false },
  { key: "quantity", label: "Số lượng", type: "QUANTITY", required: false },
  { key: "gross_amount", label: "Tổng tiền hàng", type: "MONEY", required: false },
  { key: "net_revenue_amount", label: "Doanh thu", type: "MONEY", required: false },
  { key: "paid_amount", label: "Thực thu", type: "MONEY", required: false },
];

const DEFAULT_TABLES: ReportTableSpec[] = [
  { key: "documents", name: "Chứng từ", enabled: true },
  { key: "section_totals", name: "Tổng toàn bộ", enabled: true, rows: [{ kind: "SECTION_TOTAL", section: "INVOICE" }] },
  {
    key: "payment_totals",
    name: "Tổng theo phương thức · Hóa đơn",
    enabled: true,
    rows: [
      { kind: "PAYMENT_METHOD", section: "INVOICE" },
      { kind: "PAYMENT_ACCOUNT", section: "INVOICE" },
    ],
  },
  {
    key: "return_payment_totals",
    name: "Tổng theo phương thức · Trả hàng",
    enabled: true,
    rows: [
      { kind: "SECTION_TOTAL", section: "RETURN" },
      { kind: "PAYMENT_METHOD", section: "RETURN" },
      { kind: "PAYMENT_ACCOUNT", section: "RETURN" },
    ],
  },
];

export async function reportTableCatalog(): Promise<ReportTableCatalog> {
  await wait(40);
  return {
    documents: PRESET_COLUMNS,
    totals: TOTAL_COLUMNS,
    defaults: DEFAULT_TABLES,
    payment_methods: ["TM", "CK", "Ví", "Thẻ", "Khác"],
  };
}

function withColumns(
  version: DefinitionVersion<SourceSchemaDefinition>,
): DefinitionVersion<SourceSchemaDefinition> {
  const definition = version.definition;
  if (definition.layout.kind !== "KIOTVIET_DAILY_REPORT") {
    const tables: SchemaTable[] = [{ key: "main", name: "Bảng chính", columns: definition.columns }];
    return { ...version, columns: definition.columns, tables };
  }
  const tables: SchemaTable[] = (definition.tables ?? DEFAULT_TABLES)
    .filter((t) => t.enabled)
    .map((t) => ({
      key: t.key,
      name: t.name,
      columns: (t.key === "documents" ? PRESET_COLUMNS : TOTAL_COLUMNS).filter((c) => !(t.off ?? []).includes(c.key)),
    }));
  return { ...version, columns: tables[0]?.columns ?? [], tables };
}

// --- Reconcile sets (WF-077) ------------------------------------------------

const reconcileSets = new Map<string, DefinitionVersion<ReconcileSetDefinition>[]>();

export async function listReconcileSets(): Promise<DefinitionVersion<ReconcileSetDefinition>[]> {
  await wait(80);
  return [...reconcileSets.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([, versions]) => versions[versions.length - 1]);
}

export async function saveReconcileSet(
  key: string,
  definition: ReconcileSetDefinition,
  reason: string | null,
): Promise<DefinitionVersion<ReconcileSetDefinition>> {
  await wait(120);
  if (definition.keys.length === 0) {
    throw { code: "DEFINITION_INVALID", message: "Cần 1–5 cặp cột khóa." };
  }
  const versions = reconcileSets.get(key) ?? [];
  const newest = versions[versions.length - 1];
  if (newest && JSON.stringify(newest.definition) === JSON.stringify(definition)) {
    return newest;
  }
  const saved: DefinitionVersion<ReconcileSetDefinition> = {
    key,
    // CR-023 §3.5: "Lưu" rewrites the newest version.
    version: newest?.version ?? 1,
    status: "DRAFT",
    definition,
    sha256: "preview",
    changeReason: reason,
    createdAt: new Date().toISOString(),
  };
  reconcileSets.set(key, [...versions.slice(0, newest ? -1 : versions.length), saved]);
  return saved;
}

/** Browser preview of one chosen file (WF-087): sample counts; the end-of-day preset lists left-out rows like Rust. */
/** The browser cannot read Excel files, so it shows no invented rows (WF-097). */
export async function readSourceRows(
  _path: string,
  _schema: string,
  _schemaVersion: number | null,
  _offset: number,
  _limit: number,
  _table: string | null = null,
): Promise<SourceRows> {
  await wait(80);
  throw {
    code: "PREVIEW_NO_FILES",
    message: "Trình duyệt không đọc được tệp Excel. Mở app desktop để xem chi tiết tệp.",
  };
}

export async function readCardLines(): Promise<CardLines> {
  await wait(80);
  throw {
    code: "PREVIEW_NO_FILES",
    message: "Trình duyệt không đọc được tệp Excel. Mở app desktop để xem thẻ đơn.",
  };
}

/** Made-up lines: the browser reads no Excel file. */
export async function previewLink(): Promise<LinkPreview> {
  await wait(120);
  const record = (row: number, code: string): SourceRecord => ({
    row,
    cells: { code: { raw: code, value: { kind: "TEXT", value: code }, column: "A" } },
  });
  const column: SchemaColumn = { key: "code", label: "Mã", type: "CODE", required: false };
  return {
    left_columns: [column],
    right_columns: [column],
    total: 2,
    lines: [
      {
        record: record(2, "MAU01"),
        result: "Có khớp",
        matches: 1,
        candidate_total: 2,
        candidates: [
          { record: record(5, "MAU11"), matched: true, reasons: [] },
          { record: record(8, "MAU12"), matched: false, reasons: ["Lệch giờ: sau 12 phút 30 giây"] },
        ],
      },
      { record: record(3, "MAU02"), result: "Không tìm thấy", matches: 0, candidate_total: 0, candidates: [] },
    ],
  };
}

export async function previewSourceTable(source: {
  path: string;
  schema: SourceSchemaDefinition;
  table?: string;
}): Promise<ReconcilePreviewSide> {
  await wait(120);
  const fileName = source.path.split(/[\\/]/).pop() ?? source.path;
  // WF-088: sample positions of rows the filter leaves out, listed like Rust does.
  const filter = source.schema.row_filter;
  const filtered = filter
    ? [
        {
          code: "ROW_FILTERED",
          blocking: false,
          column: filter.column,
          rows: [6, 9],
          message: "2 dòng không thỏa điều kiện “Chỉ giữ dòng” nên không đưa vào đối soát.",
        },
      ]
    : [];
  if (source.schema.layout.kind !== "KIOTVIET_DAILY_REPORT") {
    return { fileName, sheet: "Sheet1", records: 4, issues: filtered, tables: [{ key: "main", name: "Bảng chính", records: 4 }] };
  }
  const note = (code: string, rows: number[], message: string) => ({ code, blocking: false, column: null, rows, message });
  // CR-038: the counts of the 3.12.26 sample, per default table.
  const counts: Record<string, number> = { documents: 311, section_totals: 1, payment_totals: 6, return_payment_totals: 5 };
  const tables = (source.schema.tables ?? DEFAULT_TABLES)
    .filter((t) => t.enabled)
    .map((t) => ({ key: t.key, name: t.name, records: counts[t.key] ?? 0 }));
  const picked = tables.find((t) => t.key === (source.table || tables[0]?.key));
  return {
    fileName,
    sheet: "EndOfDayDocumentLC",
    records: picked?.records ?? 0,
    tables,
    issues: [
      note("PRESET_LAYOUT", [], "Mẫu báo cáo: Báo cáo cuối ngày KiotViet — cột “Mã chứng từ”."),
      note(
        "ROW_EXCLUDED_PAYMENT_GROUP",
        [15, 327],
        "2 dòng tiêu đề / tổng nhóm thanh toán không thuộc bảng nào đang dùng; chứng từ bên dưới nhận cột “Nhóm thanh toán”.",
      ),
      ...filtered,
    ],
  };
}

/** The preview's stand-in: the CR-002 §4.1 example, whatever the files. */
export async function previewReconcile(
  left: { path: string },
  right: { path: string },
  definition: ReconcileSetDefinition,
): Promise<ReconcilePreview> {
  await wait(150);
  const money = (value: number) => ({ kind: "MONEY" as const, value });
  const missing = { kind: "MISSING" as const };
  const sample: [string, "BOTH" | "LEFT_ONLY" | "RIGHT_ONLY", number | null, number | null][] = [
    ["HD1", "BOTH", 500_000, 500_000],
    ["HD2", "BOTH", 300_000, 280_000],
    ["HD3", "LEFT_ONLY", 150_000, null],
    ["CHHD9", "RIGHT_ONLY", null, 100_000],
    // WF-093: on both files, blank on the right and repeated there; always "?" so the other counts stay.
    ["HD4", "BOTH", 200_000, null],
  ];
  // WF-092: a text comparison's stand-in values, per sample row.
  const labels: [string | null, string | null][] = [
    ["TM", "tm "],
    ["CK", "TM"],
    ["TM", null],
    [null, "Ví"],
    ["TM", null],
  ];
  const side = (path: string) => ({
    fileName: path.split(/[\\/]/).pop() ?? path,
    sheet: "Sheet1",
    records: 4,
    issues: [],
  });
  return {
    left: side(left.path),
    right: side(right.path),
    table: {
      rows: sample.map(([key, presence, l, r], index) => {
        const comparisons = definition.comparisons.map((c) => {
          if (c.text) {
            const options = c.text;
            const norm = (v: string) => {
              const t = options.trim ? v.trim() : v;
              return options.ignore_case ? t.toUpperCase() : t;
            };
            const [a, b] = labels[index];
            const cell = (v: string | null) => (v === null ? missing : { kind: "TEXT" as const, value: v });
            return {
              id: c.id,
              left: cell(a),
              right: cell(b),
              difference: null,
              truth: (a === null || b === null ? "UNKNOWN" : norm(a) === norm(b) ? "TRUE" : "FALSE") as
                | "TRUE"
                | "FALSE"
                | "UNKNOWN",
            };
          }
          return {
            id: c.id,
            left: l === null ? missing : money(l),
            right: r === null ? missing : money(r),
            difference: l !== null && r !== null ? money(l - r) : null,
            truth: (l === null || r === null ? "UNKNOWN" : l === r ? "TRUE" : "FALSE") as "TRUE" | "FALSE" | "UNKNOWN",
          };
        });
        const classify = (truths: string[]) =>
          truths.includes("UNKNOWN") || truths.length === 0
            ? ("INSUFFICIENT_DATA" as const)
            : truths.every((t) => t === "TRUE")
              ? ("FULL_MATCH" as const)
              : truths.every((t) => t === "FALSE")
                ? ("NO_MATCH" as const)
                : ("PARTIAL_MATCH" as const);
        const outcome = classify(comparisons.map((c) => c.truth));
        // CR-029: each group judged on its own comparisons, as Rust.
        const groups = (definition.groups ?? []).map((g) => ({
          id: g.id,
          outcome:
            presence === "BOTH"
              ? classify(comparisons.filter((c) => g.comparisons.includes(c.id)).map((c) => c.truth))
              : ("INSUFFICIENT_DATA" as const),
        }));
        return {
          key: [key],
          presence,
          left_rows: l === null ? [] : [index + 2],
          // HD4 repeats on the right: never collapsed into a match (as Rust).
          right_rows: key === "HD4" ? [index + 3, index + 4] : r === null ? [] : [index + 3],
          left_duplicate: false,
          right_duplicate: key === "HD4" && definition.right_aggregation === "NONE",
          comparisons,
          outcome,
          ...(groups.length ? { groups } : {}),
        };
      }),
      keyless_left: [],
      keyless_right: [],
      ...(definition.groups?.length ? { groups: definition.groups } : {}),
      labels: Object.fromEntries(definition.comparisons.filter((c) => c.label).map((c) => [c.id, c.label!])),
    },
  };
}

// --- Criteria sets (WF-075) -------------------------------------------------

/**
 * WF-111: one WF-105 prefix table saved before CR-010, so the preview can
 * show it opening as a decision table (CR-010 §7).
 */
const legacyPrefixSet: DefinitionVersion<CriteriaSetDefinition> = {
  key: "loai_don_ma_nv_wf105",
  version: 1,
  status: "DRAFT",
  definition: {
    name: "Loại đơn theo mã nhân viên",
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
    message: "Dữ liệu chưa đủ để kết luận — cần xác minh với chứng từ nguồn",
  },
  sha256: "preview",
  changeReason: "Bộ đã lưu theo cách cũ",
  createdAt: "2026-12-05T08:00:00.000Z",
};

// WF-125: CR-014 §3.5 written as "Nếu – thì" rules (the WF-124 fixture), to open in the preview.
const saleConditionalSet: DefinitionVersion<CriteriaSetDefinition> = {
  key: "sale_va_giam_gia",
  version: 1,
  status: "DRAFT",
  definition: saleConditionalJson.criteria_set as unknown as CriteriaSetDefinition,
  sha256: "preview",
  changeReason: "Luật SALE R1–R3",
  createdAt: "2026-12-08T08:00:00.000Z",
};

const criteriaSets = new Map<string, DefinitionVersion<CriteriaSetDefinition>[]>([
  [legacyPrefixSet.key, [legacyPrefixSet]],
  [saleConditionalSet.key, [saleConditionalSet]],
]);

export async function listCriteriaSets(): Promise<DefinitionVersion<CriteriaSetDefinition>[]> {
  await wait(80);
  return [...criteriaSets.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([, versions]) => versions[versions.length - 1]);
}

export async function saveCriteriaSet(
  key: string,
  definition: CriteriaSetDefinition,
  reason: string | null,
): Promise<DefinitionVersion<CriteriaSetDefinition>> {
  await wait(120);
  if (definition.combination.kind === "PREFIX_TABLE") {
    if (definition.combination.rows.length === 0) {
      throw { code: "DEFINITION_INVALID", message: "Cần 1–50 dòng mẫu." };
    }
  } else if (definition.combination.kind === "DECISION_TABLE") {
    const priorities = definition.combination.rows.map((r) => r.priority);
    if (priorities.length === 0) {
      throw { code: "DEFINITION_INVALID", message: "Bảng: cần 1–50 dòng." };
    }
    const twice = priorities.find((p, i) => priorities.indexOf(p) !== i);
    if (twice !== undefined) {
      throw { code: "DEFINITION_INVALID", message: `Bảng: ưu tiên ${twice} bị trùng; mỗi dòng một số khác nhau.` };
    }
  } else if (definition.criteria.length === 0) {
    throw { code: "DEFINITION_INVALID", message: "Cần 1–50 tiêu chí." };
  }
  if (definition.combination.kind === "CONDITIONAL" && definition.combination.rules.length === 0) {
    throw { code: "DEFINITION_INVALID", message: "Cần 1–20 quy tắc." };
  }
  if (definition.combination.kind === "RULES" && definition.combination.rules.length === 0) {
    throw { code: "DEFINITION_INVALID", message: "Cần 1–20 luật." };
  }
  const versions = criteriaSets.get(key) ?? [];
  const newest = versions[versions.length - 1];
  if (newest && JSON.stringify(newest.definition) === JSON.stringify(definition)) {
    return newest;
  }
  const saved: DefinitionVersion<CriteriaSetDefinition> = {
    key,
    // CR-023 §3.5: "Lưu" rewrites the newest version.
    version: newest?.version ?? 1,
    status: "DRAFT",
    definition,
    sha256: "preview",
    changeReason: reason,
    createdAt: new Date().toISOString(),
  };
  criteriaSets.set(key, [...versions.slice(0, newest ? -1 : versions.length), saved]);
  return saved;
}

// CR-033: the shared library, seeded from the SALE set's criteria.
const library = new Map<string, DefinitionVersion<CriterionDefinition>>(
  saleConditionalSet.definition.criteria.map((c) => [
    c.id,
    { ...saleConditionalSet, key: c.id, definition: { ...c }, changeReason: null },
  ]),
);

export async function listCriteriaLibrary(): Promise<DefinitionVersion<CriterionDefinition>[]> {
  await wait(60);
  return [...library.values()].sort((a, b) => a.key.localeCompare(b.key));
}

/** Mirrors `definition_store::save_library_criterion`: copies in sets follow. */
export async function saveLibraryCriterion(key: string, definition: CriterionDefinition): Promise<LibrarySave> {
  await wait(100);
  if (!definition.label?.trim() || definition.lib) {
    throw { code: "DEFINITION_INVALID", message: "Tiêu chí cần tên." };
  }
  // As the core does: a preview that accepts more hides a save that always fails.
  if (!/^[a-z][a-z0-9_]{0,19}$/.test(definition.id)) {
    throw { code: "DEFINITION_INVALID", message: `Mã tiêu chí “${definition.id}” chỉ gồm a–z, 0–9 và _, bắt đầu bằng chữ, tối đa 20 ký tự.` };
  }
  const saved = { ...(library.get(key) ?? saleConditionalSet), key, version: 1, status: "DRAFT", definition } as DefinitionVersion<CriterionDefinition>;
  library.set(key, saved);
  const updated: string[] = [];
  for (const [setKey, versions] of criteriaSets) {
    const newest = versions[versions.length - 1];
    if (!newest.definition.criteria.some((c) => c.lib === key)) continue;
    const criteria = newest.definition.criteria.map((c) => (c.lib === key ? { ...definition, id: c.id, lib: key } : c));
    versions[versions.length - 1] = { ...newest, definition: { ...newest.definition, criteria } };
    updated.push(setKey);
  }
  for (const [itemKey, item] of classifications) {
    if (!item.definition.criteria.some((c) => c.lib === key)) continue;
    const criteria = item.definition.criteria.map((c) => (c.lib === key ? { ...definition, id: c.id, lib: key } : c));
    classifications.set(itemKey, { ...item, definition: { ...item.definition, criteria } });
    updated.push(itemKey);
  }
  return { saved, updated, refused: [] };
}

/** CR-033: "Xóa" leaves the library; sets keep their copy. */
export async function archiveLibraryCriterion(key: string): Promise<void> {
  await wait(60);
  library.delete(key);
}

/** The newest version of each criteria set and classification that copies library criterion `key`. */
export async function definitionsCopying(key: string): Promise<{ kind: CriterionUse["kind"]; key: string; name: string }[]> {
  const copying = (kind: CriterionUse["kind"], all: DefinitionVersion<{ name: string; criteria: CriterionDefinition[] }>[]) =>
    all
      .filter((s) => s.definition.criteria.some((c) => c.lib === key))
      .map((s) => ({ kind, key: s.key, name: s.definition.name }));
  return [...copying("CRITERIA_SET", await listCriteriaSets()), ...copying("CLASSIFICATION", [...classifications.values()])];
}

const classifications = new Map<string, DefinitionVersion<ClassificationDefinition>>();

export async function listClassifications(): Promise<DefinitionVersion<ClassificationDefinition>[]> {
  await wait(60);
  return [...classifications.values()];
}

/** Mirrors `definition_store::save_classification`: a change makes a new key. */
export async function saveClassification(
  basedOn: string | null,
  definition: ClassificationDefinition,
): Promise<DefinitionVersion<ClassificationDefinition>> {
  await wait(100);
  if (definition.classes.length === 0 || definition.classes.some((c) => c.when.length === 0)) {
    throw { code: "DEFINITION_INVALID", message: "Mỗi loại cần ít nhất một điều kiện." };
  }
  const based = basedOn === null ? undefined : classifications.get(basedOn);
  if (based && JSON.stringify(based.definition) === JSON.stringify(definition)) {
    return based;
  }
  const saved: DefinitionVersion<ClassificationDefinition> = {
    ...saleConditionalSet,
    key: `phan-loai-${classifications.size + 1}`,
    definition,
    changeReason: null,
  };
  classifications.set(saved.key, saved);
  return saved;
}

/** The browser reads no file: four sample rows, two of the first class, one undecided, one of no class. */
export async function previewClassification(
  source: PreviewSource,
  definition: ClassificationDefinition,
): Promise<ClassificationPreview> {
  await wait(120);
  return {
    side: { fileName: source.path.split(/[\\/]/).pop() ?? source.path, sheet: "Sheet1", records: 4, issues: [] },
    counts: { classes: definition.classes.map((_, i) => (i === 0 ? 2 : 0)), unclassified: 1, insufficient: 1 },
  };
}

// shortcut: mirrors ReconcileSet::table_columns for the preview only (money columns);
// the desktop app asks Rust.
export async function reconcileTableColumns(
  definition: ReconcileSetDefinition,
): Promise<SchemaColumn[]> {
  const col = (key: string, label: string, type: SchemaColumn["type"]): SchemaColumn => ({
    key,
    label,
    type,
    required: false,
  });
  return [
    ...definition.keys.map((pair, i) =>
      definition.keys.length === 1 ? col("key", "Mã", "CODE") : col(`key_${i + 1}`, `Mã (${pair.left})`, "CODE"),
    ),
    col("presence", "Có ở", "CODE"),
    col("outcome", "Kết quả", "CODE"),
    ...(definition.groups ?? []).map((g) => col(`${g.id}_outcome`, `Kết quả · ${g.name}`, "CODE")),
    ...definition.comparisons.flatMap((c) =>
      c.text
        ? [
            col(`${c.id}_left`, `${c.label || c.id} · trái`, "TEXT"),
            col(`${c.id}_right`, `${c.label || c.id} · phải`, "TEXT"),
            col(`${c.id}_result`, `${c.label || c.id} · kết quả`, "CODE"),
          ]
        : [
            col(`${c.id}_left`, `${c.label || c.id} · trái`, "MONEY"),
            col(`${c.id}_right`, `${c.label || c.id} · phải`, "MONEY"),
            col(`${c.id}_diff`, `${c.label || c.id} · chênh lệch`, "MONEY"),
            col(`${c.id}_result`, `${c.label || c.id} · kết quả`, "CODE"),
          ],
    ),
  ];
}

/** The preview's stand-in: four records with a fixed pattern of results. */
export async function previewCriteria(input: CheckInput, definition: CriteriaSetDefinition): Promise<CheckPreview> {
  await wait(150);
  const files = input.kind === "FILE" ? [input.source.path] : [input.left.path, input.right.path];
  const fileOf = (path: string) => path.split(/[\\/]/).pop() ?? path;
  const labels = input.kind === "FILE" ? ["Dòng 2", "Dòng 3", "Dòng 4", "Dòng 5"] : ["HD1", "HD2", "HD3", "CHHD9"];
  const patterns: ("TRUE" | "FALSE" | "UNKNOWN")[] = ["TRUE", "FALSE", "UNKNOWN", "FALSE"];
  if (definition.combination.kind === "PREFIX_TABLE") {
    return prefixPreview(files, labels, definition, definition.combination);
  }
  if (definition.combination.kind === "DECISION_TABLE") {
    return tablePreview(files, labels, definition, definition.combination);
  }
  if (definition.combination.kind === "CONDITIONAL") {
    return conditionalPreview(files, labels, definition, definition.combination.rules);
  }
  return {
    sides: files.map((path) => ({ fileName: path.split(/[\\/]/).pop() ?? path, sheet: "Sheet1", records: 4, issues: [] })),
    results: labels.map((label, index) => {
      const truth = patterns[index];
      const outcome =
        truth === "UNKNOWN" ? "INSUFFICIENT_DATA" : truth === "TRUE" ? "FULL_MATCH" : "NO_MATCH";
      // WF-091: every rule takes the pattern's truth; a failing record takes the most severe rule.
      const rules = definition.combination.kind === "RULES" ? definition.combination.rules : [];
      const ranked = (["ERROR", "WARNING", "INFO"] as const).find((s) => rules.some((r) => r.severity === s));
      const severity = rules.length > 0 && outcome === "FULL_MATCH" ? (ranked ?? null) : (definition.severity[outcome] ?? null);
      return {
        label,
        rows: [index + 2],
        group: null,
        criteria: definition.criteria.map((c) => [c.id, truth] as [string, typeof truth]),
        ...(rules.length > 0 ? { rules: rules.map((r) => [r.id, truth] as [string, typeof truth]) } : {}),
        outcome,
        severity,
        // WF-093: the record's source rows on each file (stand-in numbers).
        sources: files.map((path, side) => ({ fileName: fileOf(path), sheet: "Sheet1", rows: [index + 2 + side] })),
      };
    }),
  };
}

// shortcut: mirrors CriteriaSet::compiled (rule ids, names, messages) for the browser preview only;
// the desktop app gets them from Rust.
function prefixPreview(
  files: string[],
  labels: string[],
  definition: CriteriaSetDefinition,
  table: Extract<CriteriaSetDefinition["combination"], { kind: "PREFIX_TABLE" }>,
): CheckPreview {
  const rules = [
    ...table.rows.map((row, i) => ({
      id: `m${i + 1}`,
      name: `Mẫu ${row.prefix}`,
      expr: { op: "CRITERION" as const, id: `m${i + 1}` },
      message: `Nhân viên mã ${row.prefix}: ${row.non_zero} cần khác 0 và ${row.zero} cần bằng 0 — cần kiểm tra`,
      severity: row.severity,
    })),
    ...(table.unmatched.report
      ? [
          {
            id: "chua_xac_dinh",
            name: "Chưa xác định loại",
            expr: { op: "CRITERION" as const, id: "chua_xac_dinh" },
            message: "Chưa xác định loại: Nhân viên không khớp mẫu mã nào — cần kiểm tra",
            severity: table.unmatched.severity,
          },
        ]
      : []),
  ];
  return rulesPreview(files, labels, definition, rules);
}

// shortcut: mirrors CriteriaSet::compile_table (rule ids, names, messages) for the
// browser preview only; the desktop app gets them from Rust.
function tablePreview(
  files: string[],
  labels: string[],
  definition: CriteriaSetDefinition,
  table: Extract<CriteriaSetDefinition["combination"], { kind: "DECISION_TABLE" }>,
): CheckPreview {
  const rules: CriteriaRule[] = [...table.rows]
    .sort((a, b) => a.priority - b.priority)
    // A row without cells only classifies: no rule.
    .filter((row) => Object.keys(row.cells).length > 0)
    .map((row) => ({
      id: row.id,
      name: row.name,
      expr: { op: "CRITERION" as const, id: row.id },
      message: row.message,
      severity: row.severity,
    }));
  if (table.unmatched.report) {
    rules.push({
      id: "chua_xac_dinh",
      name: "Chưa xác định loại",
      expr: { op: "CRITERION", id: "chua_xac_dinh" },
      message: "Chưa xác định loại: không khớp dòng nào của bảng — cần kiểm tra",
      severity: table.unmatched.severity,
    });
  }
  return rulesPreview(files, labels, definition, rules);
}

// shortcut: mirrors criteria/conditional.rs rule ids and messages for the browser
// preview only; CR-014 §3.7 stops instead of reporting undetermined records.
function conditionalPreview(
  files: string[],
  labels: string[],
  definition: CriteriaSetDefinition,
  conditional: ConditionalRule[],
): CheckPreview {
  const rules: CriteriaRule[] = conditional.flatMap((rule) =>
    rule.then
      .filter((t) => t.action !== "OPTIONAL")
      .flatMap((t) => [
        { id: `${rule.id}.${t.criterion}`, name: rule.name, expr: { op: "CRITERION" as const, id: t.criterion }, message: t.message ?? "", severity: rule.severity },
        ...(rule.otherwise
          ? [{ id: `${rule.id}.${t.criterion}.nguoc_lai`, name: rule.name, expr: { op: "CRITERION" as const, id: t.criterion }, message: t.otherwise_message ?? "", severity: rule.severity }]
          : []),
      ]),
  );
  return rulesPreview(files, labels, definition, rules, false);
}

function rulesPreview(
  files: string[],
  labels: string[],
  definition: CriteriaSetDefinition,
  rules: CriteriaRule[],
  lastUnknown = true,
): CheckPreview {
  const fileOf = (path: string) => path.split(/[\\/]/).pop() ?? path;
  // Record n fails rule n (if any); the last record lacks data.
  return {
    sides: files.map((path) => ({ fileName: fileOf(path), sheet: "Sheet1", records: labels.length, issues: [] })),
    rules,
    results: labels.map((label, index) => {
      const unknown = lastUnknown && index === labels.length - 1;
      const failing = unknown ? undefined : rules[index];
      return {
        label,
        rows: [index + 2],
        group: null,
        criteria: [],
        rules: rules.map((r) => [r.id, unknown ? "UNKNOWN" : r === failing ? "TRUE" : "FALSE"] as [string, "TRUE" | "FALSE" | "UNKNOWN"]),
        outcome: unknown ? "INSUFFICIENT_DATA" : failing ? "FULL_MATCH" : "NO_MATCH",
        severity: unknown ? (definition.severity.INSUFFICIENT_DATA ?? null) : (failing?.severity ?? null),
        sources: files.map((path) => ({ fileName: fileOf(path), sheet: "Sheet1", rows: [index + 2] })),
      };
    }),
  };
}

/**
 * Browser preview of a run from the editor (WF-078): always a trial with one
 * sample finding per file. The real run (and what it stores) is Rust's.
 */
/**
 * The order-grain workflow (CR-004) the desktop app was given, loaded into the
 * preview once so it can be clicked through: same definitions, same diagram.
 */
let orderSeed: Promise<void> | null = null;
export function seedOrderWorkflow(): Promise<void> {
  orderSeed ??= (async () => {
    const seed = orderSeedJson as unknown as {
      source_schemas: Record<string, SourceSchemaDefinition>;
      reconcile_sets: Record<string, ReconcileSetDefinition>;
      criteria_sets: Record<string, CriteriaSetDefinition>;
      workflow: { name: string; definition: WorkflowDefinition };
    };
    const reason = "Quy trình theo đơn";
    for (const [key, definition] of Object.entries(seed.source_schemas)) {
      await saveSourceSchema(key, definition, reason);
    }
    for (const [key, definition] of Object.entries(seed.reconcile_sets)) {
      await saveReconcileSet(key, definition, reason);
    }
    for (const [key, definition] of Object.entries(seed.criteria_sets)) {
      await saveCriteriaSet(key, definition, reason);
    }
    await createWorkflow(seed.workflow.name, seed.workflow.definition);
  })();
  return orderSeed;
}

/** Every step without data: the canvas shows the steps, never invented counts. */
function stepsWithoutData(definition: WorkflowDefinition | undefined): EditorRun["nodes"] {
  return (definition?.nodes ?? []).map((node) => ({
    nodeId: node.id,
    nodeKind: node.type,
    status: "INSUFFICIENT_DATA" as const,
    errorCode: null,
    recordsIn: 0,
    recordsOut: 0,
    ruleCodes: [],
  }));
}

/** CR-019: the editor's unsaved definition; the browser reads no file either. */
export async function runWorkflowDraft(
  definition: WorkflowDefinition,
  date: string,
  files: Record<string, string[]>,
  leftOut: Record<string, LeftOutFiles> = {},
  choices: Record<string, CombineChoice[]> = {},
  ranges: Record<string, RunDays> = {},
): Promise<EditorRun> {
  const run = await runWorkflowFromEditor("", 0, date, files, leftOut, false, choices, ranges);
  return { ...run, nodes: stepsWithoutData(definition) };
}

/** CR-042 §4: the browser reads no folder; three sample days, one with two files. */
export async function scanRunFolder(folder: string): Promise<ScannedFile[]> {
  await wait(80);
  const file = (name: string, date: string | null): ScannedFile => ({
    path: `${folder}/${name}`,
    name,
    date,
    days: date ? [date, date] : null,
  });
  return [
    file("EndOfDayDocument.xlsx", null),
    file("mau 1.12.2026.xlsx", "2026-12-01"),
    file("mau 2.12.2026.xlsx", "2026-12-02"),
    file("mau 3.12.2026 (1).xlsx", "2026-12-03"),
    file("mau 3.12.2026.xlsx", "2026-12-03"),
  ];
}

/** CMB-002: the browser opens no file; the day in the sample's name stands for its lines. */
export async function readRunFiles(paths: string[]): Promise<FileSummary[]> {
  await wait(80);
  return paths.map((path) => {
    const fileName = path.split("/").pop()!;
    const day = /(\d+)\.(\d+)\.(\d{4})/.exec(fileName);
    const date = day && `${day[3]}-${day[2]!.padStart(2, "0")}-${day[1]!.padStart(2, "0")}`;
    return { fileName, firstDay: date, lastDay: date, rows: date ? 40 : 0, undated: 0, errorCode: date ? null : "HEADER_NOT_FOUND" };
  });
}

export async function runWorkflowFromEditor(
  key: string,
  version: number,
  _date: string,
  _files: Record<string, string[]>,
  leftOut: Record<string, LeftOutFiles> = {},
  store = false,
  choices: Record<string, CombineChoice[]> = {},
  ranges: Record<string, RunDays> = {},
): Promise<EditorRun> {
  // For the UI tests only: how long a run takes, and a stored run (the sample one) to open.
  const testMs = Number(localStorage.getItem("acc-soft.mock.run-ms"));
  await wait(testMs || 200);
  const stored = store && testMs > 0;
  // For the UI tests only: two orders that differ between two files, until a file is picked for each.
  if (localStorage.getItem("acc-soft.mock.conflicts")) {
    const step = find(key, version)?.definition.nodes.find((node) => node.type === "table.combine")?.id ?? "gop";
    const row = (at: number, amount: string) => ({ row: at, same: false, cells: ["01/12/2026 08:00:00", amount] });
    const conflicts = ["HD900012", "HD900013"].map((code) => ({
      subject: "ORDER" as const,
      key: [code],
      day: "2026-12-01",
      columns: [{ label: "Thời gian", differs: false }, { label: "Thành tiền", differs: true }],
      files: [
        { fileName: "HD-A.xlsx", sha256: "a", total: 1, rows: [row(2, "100000")] },
        { fileName: "HD-C.xlsx", sha256: "c", total: 1, rows: [row(5, "120000")] },
      ],
    }));
    const base = { trial: false, trialReasons: [], nodes: [], workflowRunId: null, auditRunId: null, findings: [], reconciles: [], checks: [] };
    const picked = choices[step] ?? [];
    if (picked.length < conflicts.length) {
      return { ...base, status: "FAILED", conflicts: { [step]: conflicts } };
    }
    const chosen = picked.map(({ subject, key: code, sha256 }) => ({ subject, key: code, file_name: sha256 === "a" ? "HD-A.xlsx" : "HD-C.xlsx" }));
    return { ...base, status: "COMPLETED", combined: { [step]: { files: 2, left_out: 0, identical: 17, chosen, keyless: 0, undated: 0, extra: [] } } };
  }
  // For the UI tests only: a finished run without findings, with this many keys it could not compare.
  const undecided = localStorage.getItem("acc-soft.mock.undecided-keys");
  if (undecided !== null) {
    return {
      trial: false,
      trialReasons: [],
      status: "COMPLETED",
      nodes: stepsWithoutData(find(key, version)?.definition).map((node) => ({
        ...node,
        status: "SUCCEEDED" as const,
        branches:
          node.nodeKind === "reconcile.tables" && Number(undecided) > 0
            ? [{ port: "undecided_keys", label: "Mã chưa đủ dữ liệu", records: Number(undecided) }]
            : [],
      })),
      workflowRunId: null,
      auditRunId: null,
      findings: [],
      reconciles: [],
      checks: [],
    };
  }
  // For the UI tests only: a finished run with the sample's findings and tables.
  if (localStorage.getItem("acc-soft.mock.results")) {
    return {
      trial: false,
      trialReasons: [],
      status: "COMPLETED",
      nodes: stepsWithoutData(find(key, version)?.definition).map((node) => ({ ...node, status: "SUCCEEDED" as const })),
      workflowRunId: null,
      auditRunId: null,
      findings: seededAuditRun.findings.map((finding, index) => ({
        ruleCode: finding.ruleCode,
        severity: finding.severity,
        title: finding.title,
        message: finding.message,
        origin: finding.origin ?? null,
        record: finding.record ?? null,
        rowsText: finding.rowsText,
        nodeId: finding.nodeId,
        sources: seededResults.checks[index]!.sources,
      })),
      records: seededRecords,
      reconciles: seededResults.reconciles,
      checks: seededResults.checks,
    };
  }
  // For the UI tests only: every range left out 3 lines, and its data ends on 30/12.
  const ranged = Object.fromEntries(
    Object.entries(ranges).map(([step, days]) => [step, { ...days, kept: 9, outside: 3, undated: 0, first: days.from, last: "2026-12-30" }]),
  );
  // The browser cannot read Excel files, so it invents no findings.
  return {
    ranged,
    trial: true,
    trialReasons: [
      "Trình duyệt không đọc được tệp Excel nên không có kết quả. Mở app desktop để chạy trên tệp thật.",
    ],
    status: "FAILED",
    nodes: stepsWithoutData(find(key, version)?.definition),
    workflowRunId: stored ? "mock-workflow-run-order-grain" : null,
    auditRunId: stored ? SEEDED_RUN_ID : null,
    findings: [],
    reconciles: [],
    checks: [],
    // No file is opened here: as if each held the days asked for, one without a day in its name being of another kind.
    skipped: Object.values(leftOut).flatMap(({ from, files }) =>
      files.filter(({ reason }) => reason !== "OTHER_DAY").map(({ path, reason }) => ({
        fileName: path.split("/").pop()!,
        reason,
        days: reason === "NO_DAY_IN_NAME" ? null : [from],
        affects: reason !== "NO_DAY_IN_NAME",
      })),
    ),
  };
}

/** CR-023 §3.5 "Lưu": rewrites `version` in place, like the core. */
export async function overwriteWorkflowVersion(key: string, version: number, definition: WorkflowDefinition): Promise<void> {
  await wait(100);
  const problems = await checkWorkflow(definition);
  if (problems.length > 0) {
    throw { code: "WORKFLOW_INVALID", message: problems.map((p) => p.message).join(" ") };
  }
  const entry = entriesOf(key).find((e) => e.info.version === version);
  if (!entry) {
    throw { code: "WORKFLOW_VERSION_NOT_FOUND", message: "Không tìm thấy phiên bản workflow này." };
  }
  entry.definition = structuredClone(definition);
  drafts.delete(`${key}@${version}`);
}
