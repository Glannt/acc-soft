// Browser-preview stand-in for workflow editing (WF-040, WF-041). The
// desktop app uses the Rust catalog and validator; the checks here are a
// small subset so the preview can be clicked through.

import type {
  CatalogNode,
  CatalogPort,
  DefinitionKind,
  DefinitionStatus,
  DefinitionVersion,
  Lifecycle,
  StatusEvent,
  EditorRun,
  CheckInput,
  CheckPreview,
  CriteriaSetDefinition,
  ReconcilePreview,
  ReconcilePreviewSide,
  ReconcileSetDefinition,
  SchemaColumn,
  SourceSchemaDefinition,
  WorkflowCatalog,
  WorkflowDataType,
  WorkflowDefinition,
  WorkflowGraph,
  WorkflowProblem,
  WorkflowVersion,
} from "./types";
import orderSeedJson from "./seeds/hdct-bc-theo-don.json";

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
  sourceCodes: { DAILY_SUMMARY: "BC", INVOICE_DETAIL: "HDCT", RETURN_DETAIL: "HDTH" },
  nodes: [
    spec("trigger.manual", "Bấm chạy", "Người dùng bấm “Chạy đối soát”.", [], start),
    spec("trigger.folder", "Theo thư mục", "Chạy khi thư mục có đủ tệp cùng ngày.", [], start, [
      { name: "folder", label: "Thư mục", kind: { kind: "text", max: 260 }, required: true },
    ]),
    spec("source.daily_report", "Tệp báo cáo cuối ngày ({BC})", "Tệp báo cáo cuối ngày ({BC}) được chọn hoặc tìm thấy trong thư mục.", [fixed("start", "SIGNAL")], [fixed("file", "SOURCE_FILE", false)]),
    spec("source.invoice_detail", "Tệp hóa đơn chi tiết ({HDCT})", "Tệp hóa đơn chi tiết ({HDCT}) được chọn hoặc tìm thấy trong thư mục.", [fixed("start", "SIGNAL")], [fixed("file", "SOURCE_FILE", false)]),
    spec("source.return_detail", "Tệp hóa đơn trả hàng ({HDTH})", "Danh sách chi tiết trả hàng ({HDTH}) xuất từ KiotViet, mỗi dòng một sản phẩm trả.", [fixed("start", "SIGNAL")], [fixed("file", "SOURCE_FILE", false)], [], "RESERVED"),
    spec("source.excel", "Tệp Excel", "Tệp Excel bạn tự khai báo cột (CR-002). Đọc theo khai báo đã lưu; nối vào bước Đối soát.", [fixed("start", "SIGNAL")], [fixed("table", "SOURCE_TABLE", false)], [
      { name: "schema", label: "Khai báo cột", kind: { kind: "text", max: 64 }, required: true },
      version("schema_version", "Phiên bản khai báo cột"),
    ]),
    spec("source.ledger", "Dữ liệu đã nhập", "Dữ liệu đã có trong sổ cho ngày bán.", [fixed("start", "SIGNAL")], [byFile("data", false)], [fileParam]),
    spec("import.validate", "Kiểm tra tệp", "Kiểm tra tiêu đề, kiểu dữ liệu, ngày.", [fixed("file", "SOURCE_FILE")], [fixed("file", "SOURCE_FILE", false), fixed("report", "VALIDATION_REPORT", false)], [fileParam]),
    spec("import.map_columns", "Đọc cột theo cấu hình", "Đọc tệp theo cấu hình cột.", [fixed("file", "SOURCE_FILE")], [byFile("data", false)], [fileParam, version("profile_version", "Phiên bản cấu hình cột")]),
    spec("import.persist", "Ghi vào sổ", "Ghi dữ liệu đã đọc vào sổ.", [byFile("data", true)], [byFile("data", false)], [fileParam]),
    spec("reconcile.tables", "Đối soát", "Ghép hai Tệp Excel theo cột khóa, so các cột tiền theo cấu hình bạn tạo; ra bảng đối soát mỗi mã một dòng.", [fixed("left", "SOURCE_TABLE"), fixed("right", "SOURCE_TABLE")], [fixed("table", "RECONCILE_TABLE", false)], [
      { name: "set", label: "Cấu hình đối soát", kind: { kind: "text", max: 64 }, required: true },
      version("set_version", "Phiên bản cấu hình đối soát"),
    ]),
    spec("check.criteria", "Kiểm tra", "Kiểm tra từng dòng hoặc từng nhóm của một Tệp Excel, hoặc đọc bảng đối soát (chỉ đọc), theo tiêu chí bạn tạo. Nối đúng một cổng vào.", [fixed("table", "SOURCE_TABLE", false), fixed("reconcile", "RECONCILE_TABLE", false)], findingsOut, [
      { name: "criteria", label: "Bộ tiêu chí", kind: { kind: "text", max: 64 }, required: true },
      version("criteria_version", "Phiên bản bộ tiêu chí"),
    ]),
    spec("rule.dg06_sale_line_discount", "Bước 1 · SALE không giảm giá", "Sản phẩm có từ khóa SALE thì không được giảm giá thêm trên dòng.", [fixed("invoices", "INVOICE_DETAIL")], findingsOut, [version("keyword_version", "Phiên bản từ khóa SALE")]),
    spec("rule.dg01_stacked_discount", "Bước 1 · Không giảm hai lần", "Mỗi hóa đơn chỉ được giảm ở dòng sản phẩm hoặc ở tổng hóa đơn, không cả hai.", [fixed("invoices", "INVOICE_DETAIL")], findingsOut),
    spec("rule.bc_reconcile", "Bước 2 · {HDCT} ↔ {BC}", "Ghép hóa đơn chi tiết ({HDCT}) với báo cáo cuối ngày ({BC}) theo mã hóa đơn, rồi so các khoản tiền theo cấu hình đối soát.", [fixed("daily", "DAILY_REPORT"), fixed("invoices", "INVOICE_DETAIL")], findingsOut, [version("profile_version", "Phiên bản quy tắc so sánh")]),
    spec("rule.return_reconcile", "Bước 3 · {HDTH} ↔ {BC}", "So hóa đơn trả hàng ({HDTH}) với báo cáo cuối ngày ({BC}): mã phiếu trả, khách hàng, tiền hàng trả, tiền trả khách.", [fixed("daily", "DAILY_REPORT"), fixed("returns", "RETURN_DETAIL")], findingsOut, [version("profile_version", "Phiên bản quy tắc so sánh")], "RESERVED"),
    spec("rule.return_pairing", "Bước 4 · Ghép đơn trả với đơn bán", "Trong báo cáo cuối ngày ({BC}), ghép mỗi đơn trả với một đơn bán cùng khách, cùng nhân viên, tiền cộng lại bằng 0.", [fixed("daily", "DAILY_REPORT")], findingsOut, [version("profile_version", "Phiên bản quy tắc so sánh")]),
    spec("flow.merge_findings", "Gộp kết quả", "Gộp kết quả của nhiều bước.", [fixed("findings", "FINDINGS", true, true)], findingsOut),
    spec("flow.if_findings", "Rẽ nhánh theo kết quả", "Có kết quả thì đi nhánh “có”.", [fixed("findings", "FINDINGS")], [...findingsOut, fixed("yes", "SIGNAL", false), fixed("no", "SIGNAL", false)], [
      { name: "min_severity", label: "Từ mức", kind: { kind: "choice", options: ["ERROR", "WARNING", "INFO"] }, required: false },
    ]),
    spec("output.store_run", "Lưu lần đối soát", "Lưu kết quả để xác minh.", [fixed("findings", "FINDINGS")], findingsOut),
    spec("output.export_excel", "Xuất Excel", "Xuất kết quả ra tệp Excel vào thư mục kết quả đã chọn. Chức năng này chưa có trong bản hiện tại.", [fixed("findings", "FINDINGS")], [], [], "RESERVED"),
  ],
  dataTypes: [
    { type: "SOURCE_FILE", label: "Tệp nguồn" },
    { type: "VALIDATION_REPORT", label: "Kết quả kiểm tra tệp" },
    { type: "DAILY_REPORT", label: "Báo cáo cuối ngày" },
    { type: "INVOICE_DETAIL", label: "Chi tiết hóa đơn" },
    { type: "RETURN_DETAIL", label: "Trả hàng" },
    { type: "SOURCE_TABLE", label: "Bảng từ tệp Excel" },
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
    const inputs = s?.inputs ?? [];
    if (inputs.length > 1 && inputs.every((input) => !input.required)) {
      const count = inputs.filter((input) => definition.edges.some((e) => e.to.node === node.id && e.to.port === input.name)).length;
      if (count !== 1) {
        problems.push({ code: count === 0 ? "WORKFLOW_INPUT_UNCONNECTED" : "WORKFLOW_INPUT_CHOICE_AMBIGUOUS", message: `Bước “${node.id}” cần nối đúng một cổng vào.`, node: node.id, edge: null });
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
  const all = entriesOf(key);
  const next = Math.max(0, ...all.map((entry) => entry.info.version)) + 1;
  all.push({
    info: { version: next, status: "DRAFT", origin: "USER", sha256: next.toString(16).padStart(64, "0"), note, createdAt: new Date().toISOString() },
    definition: structuredClone(definition),
  });
  return next;
}

export async function activateWorkflowVersion(key: string, version: number, note: string | null): Promise<void> {
  await wait(80);
  const all = entriesOf(key);
  const target = all.find((entry) => entry.info.version === version);
  if (!target) {
    throw { code: "WORKFLOW_VERSION_NOT_FOUND", message: "Không tìm thấy phiên bản workflow này." };
  }
  if (target.info.status === "ACTIVE") {
    throw { code: "WORKFLOW_ALREADY_ACTIVE", message: "Phiên bản này đang được dùng." };
  }
  for (const entry of all) {
    if (entry.info.status === "ACTIVE") {
      entry.info.status = "RETIRED";
    }
  }
  target.info.status = "ACTIVE";
  if (note) {
    target.info.note = note;
  }
}

/** Creates a workflow whose v1 draft is `definition` (WF-086), like the core. */
export async function createWorkflow(name: string, definition: WorkflowDefinition): Promise<string> {
  await wait(80);
  const trimmed = name.trim();
  if (!trimmed || trimmed.length > 80) {
    throw { code: "WORKFLOW_NAME_INVALID", message: "Tên quy trình cần 1–80 ký tự." };
  }
  const names = [stored.find((entry) => entry.info.status === "ACTIVE")?.definition.name ?? "", ...[...created.values()].map((w) => w.name)];
  if (names.some((n) => n.trim().toLowerCase() === trimmed.toLowerCase())) {
    throw { code: "WORKFLOW_NAME_TAKEN", message: "Đã có quy trình mang tên này; chọn tên khác." };
  }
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
    version: versions.length + 1,
    status: "DRAFT",
    definition,
    sha256: "preview",
    changeReason: reason,
    createdAt: new Date().toISOString(),
  };
  schemas.set(key, [...versions, saved]);
  return withColumns(saved);
}

// shortcut: a few of the 18 preset columns, enough to click through the preview;
// the desktop app gets the full list from Rust.
const PRESET_COLUMNS: SchemaColumn[] = [
  { key: "document_code", label: "Mã chứng từ", type: "CODE", required: false, group_value: false },
  { key: "payment_method", label: "Phương thức thanh toán", type: "CODE", required: false, group_value: false },
  { key: "gross_amount", label: "Tổng tiền hàng", type: "MONEY", required: false, group_value: false },
  { key: "discount_amount", label: "Giảm giá", type: "MONEY", required: false, group_value: false },
  { key: "paid_amount", label: "Thực thu", type: "MONEY", required: false, group_value: false },
  { key: "debt_amount", label: "Ghi nợ", type: "MONEY", required: false, group_value: false },
  { key: "payment_group", label: "Nhóm thanh toán", type: "TEXT", required: false, group_value: false },
];

function withColumns(
  version: DefinitionVersion<SourceSchemaDefinition>,
): DefinitionVersion<SourceSchemaDefinition> {
  const columns =
    version.definition.layout.kind === "KIOTVIET_DAILY_REPORT" ? PRESET_COLUMNS : version.definition.columns;
  return { ...version, columns };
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
    version: versions.length + 1,
    status: "DRAFT",
    definition,
    sha256: "preview",
    changeReason: reason,
    createdAt: new Date().toISOString(),
  };
  reconcileSets.set(key, [...versions, saved]);
  return saved;
}

/** Browser preview of one chosen file (WF-087): sample counts; the end-of-day preset lists left-out rows like Rust. */
export async function previewSourceTable(source: {
  path: string;
  schema: SourceSchemaDefinition;
}): Promise<ReconcilePreviewSide> {
  await wait(120);
  const fileName = source.path.split(/[\\/]/).pop() ?? source.path;
  if (source.schema.layout.kind !== "KIOTVIET_DAILY_REPORT") {
    return { fileName, sheet: "Sheet1", records: 4, issues: [] };
  }
  const note = (code: string, rows: number[], message: string) => ({ code, blocking: false, column: null, rows, message });
  return {
    fileName,
    sheet: "EndOfDayDocumentLC",
    records: 312,
    issues: [
      note("ROW_EXCLUDED_SECTION_TOTAL", [12, 340], "2 dòng tổng của phần hóa đơn / trả hàng không đưa vào đối soát."),
      note(
        "ROW_EXCLUDED_PAYMENT_GROUP",
        [14, 15, 90, 300],
        "4 dòng tổng / tiêu đề nhóm thanh toán không đưa vào đối soát; chứng từ bên dưới nhận cột “Nhóm thanh toán”.",
      ),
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
        const comparisons = definition.comparisons.map((c) => ({
          id: c.id,
          left: l === null ? missing : money(l),
          right: r === null ? missing : money(r),
          difference: l !== null && r !== null ? money(l - r) : null,
          truth: (l === null || r === null ? "UNKNOWN" : l === r ? "TRUE" : "FALSE") as "TRUE" | "FALSE" | "UNKNOWN",
        }));
        const truths = comparisons.map((c) => c.truth);
        const outcome =
          truths.includes("UNKNOWN") || truths.length === 0
            ? "INSUFFICIENT_DATA"
            : truths.every((t) => t === "TRUE")
              ? "FULL_MATCH"
              : truths.every((t) => t === "FALSE")
                ? "NO_MATCH"
                : "PARTIAL_MATCH";
        return {
          key: [key],
          presence,
          left_rows: l === null ? [] : [index + 2],
          right_rows: r === null ? [] : [index + 3],
          left_duplicate: false,
          right_duplicate: false,
          comparisons,
          outcome,
        };
      }),
      keyless_left: [],
      keyless_right: [],
    },
  };
}

// --- Criteria sets (WF-075) -------------------------------------------------

const criteriaSets = new Map<string, DefinitionVersion<CriteriaSetDefinition>[]>();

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
  if (definition.criteria.length === 0) {
    throw { code: "DEFINITION_INVALID", message: "Cần 1–50 tiêu chí." };
  }
  const versions = criteriaSets.get(key) ?? [];
  const newest = versions[versions.length - 1];
  if (newest && JSON.stringify(newest.definition) === JSON.stringify(definition)) {
    return newest;
  }
  const saved: DefinitionVersion<CriteriaSetDefinition> = {
    key,
    version: versions.length + 1,
    status: "DRAFT",
    definition,
    sha256: "preview",
    changeReason: reason,
    createdAt: new Date().toISOString(),
  };
  criteriaSets.set(key, [...versions, saved]);
  return saved;
}

// shortcut: mirrors ReconcileSet::table_columns for the preview only (money columns);
// the desktop app asks Rust.
export async function reconcileTableColumns(
  definition: ReconcileSetDefinition,
  _leftSchema: SourceSchemaDefinition,
): Promise<SchemaColumn[]> {
  const col = (key: string, label: string, type: SchemaColumn["type"]): SchemaColumn => ({
    key,
    label,
    type,
    required: false,
    group_value: false,
  });
  return [
    ...definition.keys.map((pair, i) =>
      definition.keys.length === 1 ? col("key", "Mã", "CODE") : col(`key_${i + 1}`, `Mã (${pair.left})`, "CODE"),
    ),
    col("presence", "Có ở", "CODE"),
    col("outcome", "Kết quả", "CODE"),
    ...definition.comparisons.flatMap((c) => [
      col(`${c.id}_left`, `${c.id} · trái`, "MONEY"),
      col(`${c.id}_right`, `${c.id} · phải`, "MONEY"),
      col(`${c.id}_diff`, `${c.id} · chênh lệch`, "MONEY"),
      col(`${c.id}_result`, `${c.id} · kết quả`, "CODE"),
    ]),
  ];
}

/** The preview's stand-in: four records with a fixed pattern of results. */
export async function previewCriteria(input: CheckInput, definition: CriteriaSetDefinition): Promise<CheckPreview> {
  await wait(150);
  const files = input.kind === "FILE" ? [input.source.path] : [input.left.path, input.right.path];
  const labels = input.kind === "FILE" ? ["Dòng 2", "Dòng 3", "Dòng 4", "Dòng 5"] : ["HD1", "HD2", "HD3", "CHHD9"];
  const patterns: ("TRUE" | "FALSE" | "UNKNOWN")[] = ["TRUE", "FALSE", "UNKNOWN", "FALSE"];
  return {
    sides: files.map((path) => ({ fileName: path.split(/[\\/]/).pop() ?? path, sheet: "Sheet1", records: 4, issues: [] })),
    results: labels.map((label, index) => {
      const truth = patterns[index];
      const outcome =
        truth === "UNKNOWN" ? "INSUFFICIENT_DATA" : truth === "TRUE" ? "FULL_MATCH" : "NO_MATCH";
      return {
        label,
        rows: [index + 2],
        group: null,
        criteria: definition.criteria.map((c) => [c.id, truth] as [string, typeof truth]),
        outcome,
        severity: definition.severity[outcome] ?? null,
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
    const reason = "Quy trình theo đơn (CR-004)";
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

export async function runWorkflowFromEditor(
  key: string,
  version: number,
  _date: string,
  files: Record<string, string>,
): Promise<EditorRun> {
  await wait(200);
  const entries = Object.entries(files);
  // One example finding per check step, worded like the step's criteria set.
  const checks = (find(key, version)?.definition.nodes ?? []).filter((n) => n.type === "check.criteria");
  if (checks.length > 0) {
    const firstFile = entries[0]?.[1] ?? "";
    return {
      trial: true,
      trialReasons: ["Bản xem trước trên trình duyệt không đọc tệp: mỗi bước kiểm tra trả một kết quả ví dụ."],
      status: entries.length > 0 ? "COMPLETED" : "FAILED",
      nodes: entries.map(([nodeId]) => ({
        nodeId,
        nodeKind: "source.excel",
        status: "SUCCEEDED",
        errorCode: null,
        recordsIn: 1,
        recordsOut: 4,
      })),
      workflowRunId: null,
      auditRunId: null,
      findings: checks.map((node, index) => {
        const set = criteriaSets.get(String(node.params?.criteria ?? ""))?.at(-1)?.definition;
        return {
          ruleCode: String(node.params?.criteria ?? node.id),
          severity: "WARNING",
          title: set?.name ?? "Kiểm tra",
          message: set?.message ?? "Chênh lệch cần kiểm tra",
          origin: "USER_DEFINED",
          record: `HD90000${index + 1} (ví dụ)`,
          sources: [{ fileName: firstFile.split(/[\\/]/).pop() ?? firstFile, sheet: "Sheet1", rows: [index + 2] }],
        };
      }),
    };
  }
  return {
    trial: true,
    trialReasons: ["Bản xem trước trên trình duyệt chỉ chạy thử; kết quả dưới đây là ví dụ."],
    status: entries.length > 0 ? "COMPLETED" : "FAILED",
    nodes: entries.map(([nodeId]) => ({
      nodeId,
      nodeKind: "source.excel",
      status: "SUCCEEDED",
      errorCode: null,
      recordsIn: 1,
      recordsOut: 4,
    })),
    workflowRunId: null,
    auditRunId: null,
    findings: entries.map(([, path]) => ({
      ruleCode: "vi-du",
      severity: "WARNING",
      title: "Ví dụ kiểm tra",
      message: "Chênh lệch cần kiểm tra",
      origin: "USER_DEFINED",
      record: "Dòng 2",
      sources: [{ fileName: path.split(/[\/]/).pop() ?? path, sheet: "Sheet1", rows: [2] }],
    })),
  };
}

// --- Definition approval (WF-079) -------------------------------------------

// Mirrors `DefinitionStatus::next` in Rust; the desktop app asks Rust instead.
const NEXT: Record<DefinitionStatus, DefinitionStatus[]> = {
  DRAFT: ["VALIDATED", "REJECTED", "ARCHIVED"],
  VALIDATED: ["APPROVED", "REJECTED", "ARCHIVED"],
  APPROVED: ["ACTIVE", "ARCHIVED"],
  ACTIVE: ["DEPRECATED"],
  DEPRECATED: ["ACTIVE", "ARCHIVED"],
  ARCHIVED: [],
  REJECTED: ["ARCHIVED"],
};

const statusEvents = new Map<string, StatusEvent[]>();

function storeOf(kind: DefinitionKind): Map<string, DefinitionVersion<{ name?: string }>[]> {
  return kind === "SOURCE_SCHEMA" ? schemas : kind === "RECONCILE_SET" ? reconcileSets : criteriaSets;
}

function eventsOf(kind: DefinitionKind, key: string): StatusEvent[] {
  const id = `${kind}/${key}`;
  if (!statusEvents.has(id)) {
    const created = (storeOf(kind).get(key) ?? []).map((v) => ({
      version: v.version,
      status: "DRAFT" as const,
      actor: "LOCAL_USER",
      reason: v.changeReason,
      at: v.createdAt,
    }));
    statusEvents.set(id, created);
  }
  return statusEvents.get(id)!;
}

export async function definitionLifecycle(kind: DefinitionKind, key: string): Promise<Lifecycle> {
  await wait(60);
  const versions = (storeOf(kind).get(key) ?? []).map((v) => ({
    version: v.version,
    status: v.status,
    next: NEXT[v.status],
    name: v.definition.name ?? null,
    sha256: v.sha256,
    changeReason: v.changeReason,
    createdAt: v.createdAt,
  }));
  return { versions: versions.reverse(), events: structuredClone(eventsOf(kind, key)) };
}

export async function setDefinitionStatus(
  kind: DefinitionKind,
  key: string,
  version: number,
  status: DefinitionStatus,
  reason: string | null,
): Promise<Lifecycle> {
  const versions = storeOf(kind).get(key) ?? [];
  const target = versions.find((v) => v.version === version);
  if (!target || !NEXT[target.status].includes(status)) {
    throw { code: "DEFINITION_TRANSITION_INVALID", message: "Không chuyển được sang trạng thái này." };
  }
  const events = eventsOf(kind, key);
  const at = new Date().toISOString();
  if (status === "ACTIVE") {
    for (const other of versions.filter((v) => v.status === "ACTIVE")) {
      other.status = "DEPRECATED";
      events.push({ version: other.version, status: "DEPRECATED", actor: "LOCAL_USER", reason: "Thay bằng phiên bản mới", at });
    }
  }
  target.status = status;
  events.push({ version, status, actor: "LOCAL_USER", reason: reason?.trim() || null, at });
  return definitionLifecycle(kind, key);
}
