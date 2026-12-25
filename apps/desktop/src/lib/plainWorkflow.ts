// Plain-language wording for the Quy trình tab (WF-FR-007, WF-043).
// The default view names steps by their label and connections by the data
// that travels on them; step ids, port names and codes are shown only in the
// "Kỹ thuật" view. Presentation only: nothing here changes a definition.

import type { Tone } from "./format";
import { CLASS_PORT, outputsOf, portType, specOf } from "./workflowEditor";
import type { DefEdge, DefNode, DefinitionDiff } from "./workflowEditor";
import type { LicenseView, WorkflowCatalog, WorkflowProblem } from "../types";

/**
 * Whether the "Kỹ thuật" button is offered: owner and admin only (owner,
 * 23/12/2026). A session carries permissions, not its role; only those two
 * roles have `settings.edit` (`role_template`). Kept in read-only mode.
 */
export function canUseTechnicalView(view: LicenseView | null): boolean {
  return view?.perms.includes("settings.edit") ?? false;
}

export const fileLabels: Record<string, string> = {
  daily_report: "Báo cáo cuối ngày",
  invoice_detail: "Chi tiết hóa đơn",
  return_detail: "Trả hàng",
};

const severityLabels: Record<string, string> = {
  ERROR: "Lỗi",
  WARNING: "Cảnh báo",
  INFO: "Thông tin",
};

/** CR-042 §5: the two kinds of "Xuất Excel" file. */
export const exportModes: Record<string, string> = {
  report: "Tệp mới + ghi chú",
  copy: "Tệp đã nạp, tô màu",
};

/** CR-044 §3: how a "Thư mục Excel" step runs. */
export const folderModes: Record<string, string> = {
  each_day: "Từng ngày",
  merged: "Gộp các ngày",
};

/** A parameter value as a user reads it ("invoice_detail" → "Chi tiết hóa đơn"). */
export function paramValueText(name: string, value: unknown): string {
  if (typeof value === "string") {
    if (name === "file") {
      return fileLabels[value] ?? value;
    }
    if (name === "mode") {
      return exportModes[value] ?? folderModes[value] ?? value;
    }
    if (name === "min_severity") {
      return severityLabels[value] ?? value;
    }
    return value;
  }
  if (typeof value === "number") {
    return name.endsWith("version") ? `phiên bản ${value}` : String(value);
  }
  return JSON.stringify(value);
}

/** A step of a definition by its name: catalog label, plus the file it reads. */
export function stepName(node: Pick<DefNode, "type" | "params">, catalog: WorkflowCatalog): string {
  const label = specOf(catalog, node.type)?.label ?? node.type;
  const file = typeof node.params.file === "string" ? fileLabels[node.params.file] : undefined;
  return file && !label.includes(file) ? `${label} · ${file}` : label;
}

/** What travels through a port of a step, e.g. "Chi tiết hóa đơn". */
/** The two inputs of a reconcile step carry the same type; their side tells them apart. */
const SIDE_LABEL: Record<string, string> = { left: "(bên trái)", right: "(bên phải)" };

export function portLabel(
  node: Pick<DefNode, "type" | "params">,
  port: string,
  catalog: WorkflowCatalog,
): string {
  const spec = specOf(catalog, node.type);
  const found = [...(spec?.inputs ?? []), ...outputsOf(catalog, node)].find((item) => item.name === port);
  if (!found) {
    return port.startsWith(CLASS_PORT) ? "loại đã xóa" : port;
  }
  if (found.label) {
    return found.label;
  }
  const type = portType(found, node.params);
  const label = type ? (catalog.dataTypes.find((item) => item.type === type)?.label ?? type) : "Dữ liệu theo loại tệp";
  return SIDE_LABEL[port] ? `${label} ${SIDE_LABEL[port]}` : label;
}

// --- Comparing two versions ------------------------------------------------

/** Names on one side of a comparison (the older or the newer version). */
export interface Side {
  name: string;
  stepName: (id: string) => string;
  /** What travels on a connection, when known. */
  dataOf: (edge: DefEdge) => string | null;
}

export interface DiffLine {
  key: string;
  tone: Tone;
  tag: string;
  text: string;
  /** The same change in codes, for the "Kỹ thuật" view. */
  code: string | null;
}

const fieldText: Record<string, string> = {
  type: "đổi loại bước",
  params: "đổi thiết lập",
  position: "đổi chỗ trên sơ đồ",
};

const edgeCode = (edge: DefEdge) => `${edge.from.node}.${edge.from.port} → ${edge.to.node}.${edge.to.port}`;

function edgeText(edge: DefEdge, side: Side): string {
  const data = side.dataOf(edge);
  return `${side.stepName(edge.from.node)} tới ${side.stepName(edge.to.node)}${data ? ` (${data})` : ""}`;
}

/** The comparison as sentences, older version → newer version. */
export function diffLines(diff: DefinitionDiff, before: Side, after: Side): DiffLine[] {
  const lines: DiffLine[] = [];
  if (diff.nameChanged) {
    lines.push({ key: "name", tone: "warn", tag: "Đổi tên", text: `“${before.name}” thành “${after.name}”`, code: null });
  }
  if (diff.descriptionChanged) {
    lines.push({ key: "description", tone: "warn", tag: "Đổi", text: "mô tả quy trình", code: null });
  }
  for (const id of diff.added) {
    lines.push({ key: `a-${id}`, tone: "ok", tag: "Thêm", text: `bước ${after.stepName(id)}`, code: id });
  }
  for (const id of diff.removed) {
    lines.push({ key: `r-${id}`, tone: "error", tag: "Bỏ", text: `bước ${before.stepName(id)}`, code: id });
  }
  for (const change of diff.changed) {
    const what = change.fields.map((field) => fieldText[field] ?? field).join(", ");
    lines.push({ key: `c-${change.id}`, tone: "warn", tag: "Đổi", text: `${after.stepName(change.id)}: ${what}`, code: change.id });
  }
  for (const edge of diff.edgesAdded) {
    lines.push({ key: `ea-${edgeCode(edge)}`, tone: "ok", tag: "Nối", text: edgeText(edge, after), code: edgeCode(edge) });
  }
  for (const edge of diff.edgesRemoved) {
    lines.push({ key: `er-${edgeCode(edge)}`, tone: "error", tag: "Gỡ nối", text: edgeText(edge, before), code: edgeCode(edge) });
  }
  return lines;
}

// --- Problems from the checker ---------------------------------------------

/**
 * A checker message with step ids and port names replaced by step names and
 * data labels. The message itself comes from the Rust validator; only the
 * quoted names are swapped.
 */
export function problemText(
  problem: WorkflowProblem,
  nodes: DefNode[],
  catalog: WorkflowCatalog,
): string {
  const byId = new Map(nodes.map((node) => [node.id, node]));
  const owner = problem.node ? byId.get(problem.node) : undefined;
  /** The step a port name belongs to: the problem's step, else any step that has it. */
  const portOwner = (port: string) =>
    owner ??
    nodes.find((node) => {
      const inputs = specOf(catalog, node.type)?.inputs ?? [];
      return [...inputs, ...outputsOf(catalog, node)].some((item) => item.name === port);
    });
  return (
    problem.message
      .replace(/^Cạnh \d+: /, "Đường nối: ")
      .replace(/một cạnh/g, "một đường nối")
      // After "cổng" a quoted word is a port name; elsewhere it may be a step
      // id. The two can be equal (step "invoices", port "invoices").
      // "cổng “table” của “doi_soat”": the port belongs to the step named after it,
      // not to the first step that has a port of that name (11/12/2026).
      .replace(/([Cc]ổng\s+)?“([^”]+)”(?=(\s+của\s+(?:bước\s+)?“([^”]+)”)?)/g, (whole, port: string | undefined, token: string, _of, after: string | undefined) => {
        if (port) {
          const step = (after ? byId.get(after) : undefined) ?? portOwner(token);
          const label = step ? portLabel(step, token, catalog) : token;
          return `${port}“${label}”`;
        }
        const step = byId.get(token);
        return step ? `“${stepName(step, catalog)}”` : whole;
      })
  );
}
