// Browser-preview stand-in for workflow editing (WF-040, WF-041). The
// desktop app uses the Rust catalog and validator; the checks here are a
// small subset so the preview can be clicked through.

import type {
  SourceRows,
  CatalogNode,
  CatalogPort,
  DefinitionVersion,
  EditorRun,
  CheckInput,
  CheckPreview,
  CriteriaRule,
  CriteriaSetDefinition,
  CriteriaTest,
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
  VersionDraft,
} from "./types";
import orderSeedJson from "./seeds/hdct-bc-theo-don.json";
import { findingsReachStore } from "./lib/workflowEditor";

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

const fixed = (name: string, type: WorkflowDataType, required = true, many = false): CatalogPort => ({
  name,
  data: { kind: "fixed", type },
  required,
  many,
});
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
    spec("source.excel", "Tệp Excel", "Tệp Excel bạn tự khai báo cột (CR-002). Đọc theo khai báo đã lưu; nối vào bước Đối soát.", [fixed("start", "SIGNAL")], [fixed("table", "SOURCE_TABLE", false)], [
      { name: "schema", label: "Khai báo cột", kind: { kind: "text", max: 64 }, required: true },
      version("schema_version", "Phiên bản khai báo cột"),
    ]),
    spec("reconcile.tables", "Đối soát", "Ghép hai Tệp Excel theo cột khóa, so các cột tiền theo cấu hình bạn tạo; ra bảng đối soát mỗi mã một dòng. Cổng Kết quả (tùy chọn): các đơn chỉ có ở một tệp, khi cấu hình bật báo.", [fixed("left", "SOURCE_TABLE"), fixed("right", "SOURCE_TABLE")], [fixed("table", "RECONCILE_TABLE", false), fixed("findings", "FINDINGS", false)], [
      { name: "set", label: "Cấu hình đối soát", kind: { kind: "text", max: 64 }, required: true },
      version("set_version", "Phiên bản cấu hình đối soát"),
    ]),
    spec("check.criteria", "Kiểm tra", "Kiểm tra từng dòng hoặc từng nhóm của một Tệp Excel, hoặc đọc bảng đối soát (chỉ đọc), theo tiêu chí bạn tạo. Nối đúng một cổng vào.", [fixed("table", "SOURCE_TABLE", false), fixed("reconcile", "RECONCILE_TABLE", false)], findingsOut, [
      { name: "criteria", label: "Bộ tiêu chí", kind: { kind: "text", max: 64 }, required: true },
      version("criteria_version", "Phiên bản bộ tiêu chí"),
    ]),
    spec("flow.merge_findings", "Gộp kết quả", "Gộp kết quả của nhiều bước.", [fixed("findings", "FINDINGS", true, true)], findingsOut),
    spec("output.store_run", "Lưu lần đối soát", "Lưu kết quả để xác minh.", [fixed("findings", "FINDINGS")], findingsOut),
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
  // WF-104: like the Rust check, a set that reports one-sided keys needs its findings port stored.
  for (const node of definition.nodes.filter((n) => n.type === "reconcile.tables")) {
    const versions = reconcileSets.get(String(node.params.set ?? "")) ?? [];
    const pinned = node.params.set_version;
    const set = versions.find((v) => v.version === pinned) ?? versions[versions.length - 1];
    if (set?.definition.missing && !findingsReachStore(definition, node.id)) {
      problems.push({
        code: "FINDINGS_NOT_STORED",
        message: `Bước “${node.id}” đang bật báo đơn chỉ có ở một tệp, nhưng cổng “Kết quả” chưa nối tới “Lưu lần đối soát”, nên các kết quả này sẽ không xem lại được.`,
        node: node.id,
        edge: null,
      });
    }
  }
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

export async function saveWorkflowDraft(key: string, definition: WorkflowDefinition, note: string | null, baseVersion: number | null = null): Promise<number> {
  await wait(120);
  const problems = await checkWorkflow(definition);
  if (problems.length > 0) {
    throw { code: "WORKFLOW_INVALID", message: problems.map((p) => p.message).join(" ") };
  }
  const all = entriesOf(key);
  const next = Math.max(0, ...all.map((entry) => entry.info.version)) + 1;
  all.push({
    info: { version: next, status: "DRAFT", origin: "USER", sha256: next.toString(16).padStart(64, "0"), note, createdAt: new Date().toISOString() },
    definition: structuredClone(definition),
  });
  if (baseVersion !== null) {
    drafts.delete(`${key}@${baseVersion}`);
  }
  return next;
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
  if ((definition.computed_columns?.length ?? 0) > 0 && definition.group_key.length === 0) {
    problems.push("Cột tính theo đơn cần chọn cột nhóm (ví dụ mã hóa đơn).");
  }
  // shortcut: payment labels checked only for blank / over 40 characters; Rust checks the rest.
  for (const c of definition.computed_columns ?? []) {
    const labels = c.formula.kind === "PAYMENT_LABEL" ? Object.values(c.formula.labels ?? {}) : [];
    if (labels.some((l) => !l.trim() || [...l.trim()].length > 40)) {
      problems.push(`Cột tính “${c.name}”: nhãn cần 1–40 ký tự.`);
    }
  }
  // shortcut: only the unknown-column check of WF-090 groups; Rust checks the rest.
  const keys = new Set(definition.columns.map((c) => c.key));
  for (const group of definition.column_groups ?? []) {
    if (group.columns.length === 0 || group.columns.some((k) => !keys.has(k))) {
      problems.push(`Nhóm cột “${group.name}”: chọn cột có trong danh sách cột.`);
    }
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
  { key: "staff_name", label: "Nhân viên", type: "TEXT", required: false, group_value: false },
  { key: "payment_group", label: "Nhóm thanh toán", type: "TEXT", required: false, group_value: false },
];

function withColumns(
  version: DefinitionVersion<SourceSchemaDefinition>,
): DefinitionVersion<SourceSchemaDefinition> {
  const columns =
    version.definition.layout.kind === "KIOTVIET_DAILY_REPORT" ? PRESET_COLUMNS : version.definition.columns;
  const orderColumns = orderColumnsOf(version.definition, columns);
  return { ...version, columns, ...(orderColumns.length > 0 ? { orderColumns } : {}) };
}

// shortcut: mirrors SourceSchema::order_columns for the preview only (WF-089);
// the desktop app gets the list from Rust.
function orderColumnsOf(definition: SourceSchemaDefinition, columns: SchemaColumn[]): SchemaColumn[] {
  if (definition.group_key.length === 0) {
    return [];
  }
  return [
    ...columns
      .filter((c) => c.group_value || definition.group_key.includes(c.key))
      .map((c) => ({ ...c, group_value: false })),
    ...(definition.computed_columns ?? []).map(
      (c): SchemaColumn => ({
        key: c.key,
        label: c.name,
        type:
          c.formula.kind === "PAYMENT_LABEL"
            ? "TEXT"
            : (columns.find((x) => c.formula.kind === "GROUP_SUM" && x.key === c.formula.column)?.type ?? "MONEY"),
        required: false,
        group_value: false,
      }),
    ),
  ];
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
/** The browser cannot read Excel files, so it shows no invented rows (WF-097). */
export async function readSourceRows(
  _path: string,
  _schema: string,
  _schemaVersion: number | null,
  _offset: number,
  _limit: number,
): Promise<SourceRows> {
  await wait(80);
  throw {
    code: "PREVIEW_NO_FILES",
    message: "Trình duyệt không đọc được tệp Excel. Mở app desktop để xem chi tiết tệp.",
  };
}

export async function previewSourceTable(source: {
  path: string;
  schema: SourceSchemaDefinition;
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
    return { fileName, sheet: "Sheet1", records: 4, issues: filtered };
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
          // HD4 repeats on the right: never collapsed into a match (as Rust).
          right_rows: key === "HD4" ? [index + 3, index + 4] : r === null ? [] : [index + 3],
          left_duplicate: false,
          right_duplicate: key === "HD4" && definition.right_aggregation === "NONE",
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

/**
 * WF-111: one WF-105 prefix table saved before CR-010, so the preview can
 * show it opening as a decision table (CR-010 §7).
 */
const legacyPrefixSet: DefinitionVersion<CriteriaSetDefinition> = {
  key: "loai_don_ma_nv_wf105",
  version: 1,
  status: "DRAFT",
  definition: {
    name: "Loại đơn theo mã nhân viên (WF-105)",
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
    message: "Dữ liệu chưa đủ để kết luận — cần xác minh với chứng từ nguồn",
  },
  sha256: "preview",
  changeReason: "Bộ đã lưu trước CR-010",
  createdAt: "2026-12-05T08:00:00.000Z",
};

const criteriaSets = new Map<string, DefinitionVersion<CriteriaSetDefinition>[]>([
  [legacyPrefixSet.key, [legacyPrefixSet]],
]);

// shortcut: mirrors CriteriaSet::prefix_as_table for the browser preview only;
// the desktop app asks Rust (`criteria_as_table`).
export async function criteriaAsTable(
  definition: CriteriaSetDefinition,
  columns: SchemaColumn[],
): Promise<CriteriaSetDefinition> {
  await wait(40);
  const c = definition.combination;
  if (c.kind !== "PREFIX_TABLE") {
    return definition;
  }
  const label = (key: string) => columns.find((col) => col.key === key)?.label ?? key;
  const keys = [...new Set(c.rows.flatMap((r) => [r.non_zero, r.zero]))];
  const id = (key: string) => `c${keys.indexOf(key) + 1}`;
  return {
    ...definition,
    criteria: [],
    combination: {
      kind: "DECISION_TABLE",
      key_column: c.staff_column,
      columns: keys.map((key) => ({ id: id(key), column: key })),
      rows: c.rows.map((r, i) => ({
        id: `m${i + 1}`,
        priority: (i + 1) * 10,
        name: `Mẫu ${r.prefix.trim()}`,
        key: { op: "STARTS_WITH", values: [r.prefix.trim()] },
        cells: {
          [id(r.non_zero)]: { op: "HAS_VALUE" },
          [id(r.zero)]: { op: "COMPARE", cmp: "EQ", right: { const: "0" } },
        },
        message: `${label(c.staff_column)} mã ${r.prefix.trim()}: ${label(r.non_zero)} cần khác 0 và ${label(r.zero)} cần bằng 0 — cần kiểm tra`,
        severity: r.severity,
      })),
      unmatched: c.unmatched,
    },
  };
}

// shortcut: only "bắt đầu" / "bằng" / "mẫu *" rows, like the sure cases of
// CriteriaSet::warnings; the desktop app asks Rust (`criteria_warnings`).
export async function criteriaWarnings(definition: CriteriaSetDefinition): Promise<string[]> {
  await wait(20);
  const c = definition.combination;
  if (c.kind !== "DECISION_TABLE") {
    return [];
  }
  const values = (t: CriteriaTest) =>
    t.op === "STARTS_WITH" || t.op === "TEXT_EQ" || t.op === "MATCHES" ? t.values.map((v) => v.trim().toLowerCase()) : [];
  const covers = (a: CriteriaTest, b: CriteriaTest) =>
    (a.op === "MATCHES" && values(a).includes("*")) ||
    (a.op === "STARTS_WITH" &&
      (b.op === "STARTS_WITH" || b.op === "TEXT_EQ") &&
      values(b).length > 0 &&
      values(b).every((v) => values(a).some((p) => v.startsWith(p))));
  const rows = [...c.rows].sort((x, y) => x.priority - y.priority);
  return rows.flatMap((row, i) => {
    const cover = rows.slice(0, i).find((r) => covers(r.key, row.key));
    return cover
      ? [`Dòng “${row.name}” không bao giờ được dùng: dòng “${cover.name}” (ưu tiên ${cover.priority}) luôn khớp trước.`]
      : [];
  });
}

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
  const groupTest = definition.criteria.find((c) => c.group && c.test.op !== "HAS_VALUE" && c.test.op !== "IS_EMPTY");
  if (groupTest) {
    throw {
      code: "DEFINITION_INVALID",
      message: `Tiêu chí “${groupTest.id}”: nhóm cột chỉ dùng phép thử “có giá trị” hoặc “trống”.`,
    };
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
    ...definition.comparisons.flatMap((c) =>
      c.text
        ? [
            col(`${c.id}_left`, `${c.id} · trái`, "TEXT"),
            col(`${c.id}_right`, `${c.id} · phải`, "TEXT"),
            col(`${c.id}_result`, `${c.id} · kết quả`, "CODE"),
          ]
        : [
            col(`${c.id}_left`, `${c.id} · trái`, "MONEY"),
            col(`${c.id}_right`, `${c.id} · phải`, "MONEY"),
            col(`${c.id}_diff`, `${c.id} · chênh lệch`, "MONEY"),
            col(`${c.id}_result`, `${c.id} · kết quả`, "CODE"),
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

function rulesPreview(
  files: string[],
  labels: string[],
  definition: CriteriaSetDefinition,
  rules: CriteriaRule[],
): CheckPreview {
  const fileOf = (path: string) => path.split(/[\\/]/).pop() ?? path;
  // Record n fails rule n (if any); the last record lacks data.
  return {
    sides: files.map((path) => ({ fileName: fileOf(path), sheet: "Sheet1", records: labels.length, issues: [] })),
    rules,
    results: labels.map((label, index) => {
      const unknown = index === labels.length - 1;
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
  _key: string,
  _version: number,
  _date: string,
  _files: Record<string, string>,
): Promise<EditorRun> {
  await wait(200);
  // The browser cannot read Excel files, so it invents no findings.
  return {
    trial: true,
    trialReasons: [
      "Trình duyệt không đọc được tệp Excel nên không có kết quả. Mở app desktop để chạy trên tệp thật.",
    ],
    status: "FAILED",
    nodes: [],
    workflowRunId: null,
    auditRunId: null,
    findings: [],
  };
}
