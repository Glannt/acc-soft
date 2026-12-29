// Presentation helpers for the Workflow tab (WF-030, WF-031). Layout and
// wording only: what each step does and its results come from the Rust core.

import type { NodeRunStatus, WorkflowGraph, WorkflowNodeRun, WorkflowRunStatus, WorkflowVersion } from "../types";
import type { Tone } from "./format";

export const NODE_WIDTH = 196;
export const NODE_HEIGHT = 66;
const PADDING = 28;
/** Spacing used for steps saved without a position. */
const GRID_X = 240;
const GRID_Y = 110;

export interface Box {
  id: string;
  x: number;
  y: number;
}

export interface Layout {
  boxes: Map<string, Box>;
  viewBox: { x: number; y: number; width: number; height: number };
}

/**
 * Places each step at its saved position. Steps without one go on a row
 * below the others, in definition order, so nothing overlaps silently.
 */
export function layout(graph: Pick<WorkflowGraph, "nodes">): Layout {
  const boxes = new Map<string, Box>();
  const placed = graph.nodes.filter((node) => node.x !== null && node.y !== null);
  const maxY = placed.reduce((max, node) => Math.max(max, node.y ?? 0), 0);
  let loose = 0;
  for (const node of graph.nodes) {
    if (node.x !== null && node.y !== null) {
      boxes.set(node.id, { id: node.id, x: node.x, y: node.y });
    } else {
      const row = placed.length > 0 ? maxY + GRID_Y : 0;
      boxes.set(node.id, { id: node.id, x: loose * GRID_X, y: row });
      loose += 1;
    }
  }

  const all = [...boxes.values()];
  if (all.length === 0) {
    return { boxes, viewBox: { x: 0, y: 0, width: NODE_WIDTH, height: NODE_HEIGHT } };
  }
  const minX = Math.min(...all.map((box) => box.x));
  const minY = Math.min(...all.map((box) => box.y));
  const maxX = Math.max(...all.map((box) => box.x + NODE_WIDTH));
  const maxBottom = Math.max(...all.map((box) => box.y + NODE_HEIGHT));
  return {
    boxes,
    viewBox: {
      x: minX - PADDING,
      y: minY - PADDING,
      width: maxX - minX + PADDING * 2,
      height: maxBottom - minY + PADDING * 2,
    },
  };
}

export const shorten = (text: string, max: number) => (text.length > max ? `${text.slice(0, max - 1)}…` : text);

/** A curve from the right side of `from` to the left side of `to`. */
export function edgePath(from: Box, to: Box): string {
  const x1 = from.x + NODE_WIDTH;
  const y1 = from.y + NODE_HEIGHT / 2;
  const x2 = to.x;
  const y2 = to.y + NODE_HEIGHT / 2;
  const bend = Math.max(40, Math.abs(x2 - x1) / 2);
  return `M ${x1} ${y1} C ${x1 + bend} ${y1}, ${x2 - bend} ${y2}, ${x2} ${y2}`;
}

export const runStatusLabels: Record<WorkflowRunStatus, string> = {
  COMPLETED: "Hoàn tất",
  PARTIAL: "Chưa đầy đủ",
  FAILED: "Không lưu được",
};

export const runStatusTone: Record<WorkflowRunStatus, Tone> = {
  COMPLETED: "ok",
  PARTIAL: "warn",
  FAILED: "error",
};

export const nodeStatusLabels: Record<NodeRunStatus, string> = {
  SUCCEEDED: "Chạy xong",
  FAILED: "Lỗi",
  SKIPPED: "Bỏ qua",
  INSUFFICIENT_DATA: "Thiếu dữ liệu",
};

export const nodeStatusTone: Record<NodeRunStatus, Tone> = {
  SUCCEEDED: "ok",
  FAILED: "error",
  SKIPPED: "muted",
  INSUFFICIENT_DATA: "warn",
};

export const versionStatusLabels: Record<WorkflowVersion["status"], string> = {
  ACTIVE: "Đang dùng",
  DRAFT: "Nháp",
  RETIRED: "Ngừng dùng",
};

export const versionStatusTone: Record<WorkflowVersion["status"], Tone> = {
  ACTIVE: "ok",
  DRAFT: "warn",
  RETIRED: "muted",
};

export function triggerLabel(trigger: string): string {
  if (trigger === "manual") {
    return "Bấm chạy";
  }
  if (trigger === "rerun") {
    return "Chạy lại";
  }
  return trigger;
}

/** Plain words for the step error codes the user is likely to meet. */
const stepCodes: Record<string, string> = {
  LEDGER_DAY_NOT_IMPORTED: "Chưa nhập tệp này cho ngày bán",
  AUDIT_INVOICE_DETAIL_MISSING: "Chưa có chi tiết hóa đơn để lưu lần đối soát",
  SOURCE_FILE_NOT_GIVEN: "Chưa chọn tệp",
  // CR-042 §3: a draft's step that is not set up right yet.
  SOURCE_FILE_CHANGED: "Tệp đã thay đổi sau khi đọc; chạy lại với tệp hiện tại",
  // CR-044 §3: several files in one table.
  SOURCE_FILE_NOT_ONE: "Bước chỉ đọc một tệp mỗi lần chạy; chọn “Gộp các ngày” để đọc nhiều tệp",
  SOURCE_FILES_IDENTICAL: "Hai tệp giống hệt nhau; bỏ một tệp rồi chạy lại",
  SOURCE_TOO_MANY_FILES: "Quá nhiều tệp trong một lần chạy",
  CODE_COLUMN_UNKNOWN: "Khai báo cột không có cột đã chọn ở “Cột mã đơn”",
  HEADER_NOT_FOUND: "Tệp không có dòng tiêu đề như khai báo cột",
  HEADER_MISSING: "Tệp không có dòng tiêu đề như khai báo cột",
  COLUMN_MISSING: "Tệp thiếu cột bắt buộc trong khai báo cột",
  SHEET_EMPTY: "Trang tính trống",
  // CMB-003: "Gộp các tệp".
  COMBINE_CONFLICTS: "Có đơn khác nội dung giữa các tệp; chọn tệp cho từng đơn rồi chạy lại",
  COMBINE_CHOICE_INVALID: "Tệp đã thay đổi sau khi chọn; chọn lại tệp cho các đơn trùng",
  COMBINE_KEY_COLUMN_UNKNOWN: "Bước Gộp các tệp chưa chọn cột nhận ra đơn trùng, hoặc khai báo không còn cột đó",
  COMBINE_DATE_COLUMN_UNKNOWN: "Bước Gộp các tệp chưa chọn cột ngày, hoặc khai báo không còn cột đó",
  COMBINE_COLUMN_EXISTS: "Khai báo cột có cột trùng mã với cột bước Gộp các tệp thêm vào (ten_tep, ngay_giao_dich, ly_do, giu_o_tep, cot_khac); đổi mã cột đó",
  IMPORT_SPREADSHEET_UNREADABLE: "Không mở được tệp Excel này",
  IMPORT_REQUIRED_FIELD_MISSING: "Tệp không có trang tính đã khai báo",
  FILE_IO_ERROR: "Không đọc được tệp; kiểm tra tệp còn đó và bạn có quyền mở",
  PRESET_NOT_RECOGNIZED: "Tệp không đúng mẫu đã chọn trong khai báo cột",
  EXPORT_SOURCE_UNREADABLE: "Không đọc lại được tệp nguồn để xuất",
  EXPORT_WRITE_FAILED: "Không ghi được tệp Excel; kiểm tra thư mục lưu còn đó và ghi được",
  PARAM_MISSING: "Bước chưa cấu hình xong",
  PARAM_INVALID: "Cấu hình của bước không hợp lệ",
  PARAM_UNKNOWN: "Cấu hình của bước không hợp lệ",
  INPUT_UNCONNECTED: "Chưa nối dữ liệu vào bước",
  INPUT_CHOICE_AMBIGUOUS: "Bước chỉ nhận một đường nối vào",
  INPUT_ALREADY_CONNECTED: "Cổng vào có nhiều hơn một đường nối",
  EDGE_TYPE_MISMATCH: "Đường nối vào sai kiểu dữ liệu",
  EDGE_PORT_UNKNOWN: "Đường nối vào sai cổng",
  NODE_UNREACHABLE: "Bước không nối từ “Bắt đầu”",
  TRIGGER_MULTIPLE: "Chỉ được có một bước “Bắt đầu”",
  WORKFLOW_CYCLE: "Bước nằm trong hoặc sau một vòng lặp",
  NODE_NOT_IMPLEMENTED: "Bước này chưa chạy được trong bản hiện tại",
  KEYWORD_VERSION_NOT_FOUND: "Không tìm thấy phiên bản từ khóa đã ghim",
  PROFILE_VERSION_NOT_FOUND: "Không tìm thấy phiên bản cấu hình đã ghim",
  PROFILE_CORRUPT: "Cấu hình đã lưu bị hỏng",
  FILE_UNREADABLE: "Không đọc được tệp",
  DATABASE_ERROR: "Lỗi đọc/ghi sổ cục bộ",
  // CR-014 §3.7: the run stopped; the preview lists each row and column.
  CRITERIA_UNDETERMINED:
    "Dữ liệu có ô không xác định được (sai định dạng, trống, thiếu mã nhóm) nên bước dừng. Mở “Xem trước” của bộ tiêu chí với tệp này để thấy từng dòng, cột cần sửa",
  // CR-023 §3.3: "Lọc bảng".
  GROUP_BY_INVALID: "Bước Gom dòng cần 1–5 cột để nhóm theo",
  GROUP_DATE_UNIT: "Bước Gom dòng gom theo ngày hoặc tháng ở một cột không phải Ngày giờ; mở bước, chọn lại cột",
  GROUP_EXTREME_TYPE: "Bước Gom dòng lấy nhỏ nhất / lớn nhất ở một cột không phải Tiền, Số lượng, Ngày giờ; mở bước, chọn lại cột",
  GROUP_SPLIT_TYPE: "Bước Gom dòng tách thành cột ở một cột không hợp kiểu; mở bước, chọn lại cột",
  GROUP_SPLIT_INVALID: "Bước Gom dòng tách thành cột chưa có cột số để cộng",
  GROUP_COLUMN_EXISTS: "Bước Gom dòng ra hai cột cùng mã; mở bước, bỏ bớt một cột",
  FILTER_COLUMN_UNKNOWN: "Bước Lọc dòng chọn một cột bảng vào không có (hoặc một bước Lọc dòng trước đã bỏ cột đó)",
  FILTER_RANGE_MISSING: "Chưa chọn Từ ngày, Đến ngày cho bước Lọc dòng theo khoảng ngày",
  FILTER_RANGE_INVALID: "Khoảng ngày của bước Lọc dòng không đúng: Từ ngày phải trước hoặc bằng Đến ngày",
  FILTER_RANGE_COLUMN_INVALID: "Cột lọc theo khoảng ngày không phải cột Ngày giờ; mở bước Lọc dòng, chọn lại cột",
  FILTER_ROWS_INCOMPLETE: "Bước Lọc dòng có cột lọc dòng nhưng chưa có giá trị cần giữ (hoặc ngược lại)",
  // CR-044 §5: "Phân loại".
  CLASSES_CHANGED: "Các loại của bước không còn khớp điều kiện đã lưu; mở bước Phân loại, xem lại rồi bấm Lưu",
  CLASS_COLUMN_EXISTS: "Bảng vào đã có cột trùng với cột kết quả của bước Phân loại; đặt tên cột kết quả khác",
  // CR-044 §5.2: "Kiểm tra" by groups of lines.
  CHECK_GROUP_COLUMN_UNKNOWN: "Bước Kiểm tra xét theo nhóm nhưng bảng vào không còn cột nhóm; mở bước, chọn lại cột",
  CHECK_GROUP_SET_UNSUPPORTED: "Bộ tiêu chí dạng cũ không xét theo nhóm được; dùng bộ “Nếu – thì” hoặc chọn xét từng dòng",
  CHECK_GROUP_NEEDS_LINES: "Bước Kiểm tra chỉ xét theo nhóm khi đọc một bảng; bảng đối soát và Tính tổng không có nhóm dòng",
  // CR-044 §4: "Ghép bảng".
  LINK_KEYS_INVALID: "Bước Dò và ghép bảng chưa có cặp cột phải bằng nhau (hoặc có quá 5 cặp)",
  LINK_COLUMN_UNKNOWN: "Bước Dò và ghép bảng chọn một cột bảng vào không còn; mở bước, chọn lại cột",
  LINK_TYPE_MISMATCH: "Bước Dò và ghép bảng so hai cột khác kiểu; mở bước, chọn lại cột",
  LINK_COLUMN_DUPLICATE: "Bước Dò và ghép bảng lấy ra hai cột trùng tên; mở bước, đặt tên khác",
  LINK_TOO_MANY_ROWS:
    "Ghép ra quá nhiều dòng nên bước dừng, không cắt bớt. Thêm điều kiện ghép, hoặc Gom dòng mỗi đơn một dòng trước khi ghép",
  // WF-104 (versions before CR-023): the set reported one-sided keys, but the version did not store them.
  FINDINGS_NOT_STORED:
    "Cấu hình đối soát đang bật báo kết quả (đơn chỉ có ở một tệp hoặc phép so không khớp), nhưng cổng “Kết quả” của bước chưa nối tới “Lưu lần đối soát” trong phiên bản quy trình này",
};

/** What stopped a step, with its file when one did; `null` for a code without words and without a file. */
export function stepErrorText(step: { errorCode: string | null; errorFile?: string | null }): string | null {
  const text = stepCodeText(step.errorCode);
  return step.errorFile ? `${text ?? "Bước dừng ở một tệp"}. Tệp: ${step.errorFile}` : text;
}

export function stepCodeText(code: string | null): string | null {
  if (!code) {
    return null;
  }
  return stepCodes[code] ?? null;
}

/** Why a step did not run, naming the step it started from. */
export function skipText(step: WorkflowNodeRun, labelOf: (id: string) => string): string | null {
  if (step.status !== "SKIPPED" || !step.skipKind) {
    return null;
  }
  const origin = step.skipNode ? `“${labelOf(step.skipNode)}”` : "phía trước";
  switch (step.skipKind) {
    case "UPSTREAM_FAILED":
      return `Bước ${origin} bị lỗi hoặc thiếu dữ liệu nên bước này không chạy.`;
    case "BLOCKED":
      return `Bước ${origin} chạy xong nhưng không cho dữ liệu đi tiếp (ví dụ tệp có lỗi kiểm tra).`;
    case "BRANCH_NOT_TAKEN":
      return `Nhánh này không được chọn ở bước ${origin}; không phải lỗi.`;
    default:
      return null;
  }
}

export function formatDuration(ms: number): string {
  if (ms < 1000) {
    return `${ms} ms`;
  }
  return `${(ms / 1000).toLocaleString("vi-VN", { maximumFractionDigits: 1 })} s`;
}

/** Findings a step made: by the step they name, else (old runs) by the codes the core says it produces. */
export function findingsOfStep<F extends { ruleCode: string; nodeId?: string | null }>(findings: F[], step: { nodeId: string; ruleCodes: string[] }): F[] {
  const codes = new Set(step.ruleCodes);
  return findings.filter((finding) => (finding.nodeId ? finding.nodeId === step.nodeId : codes.has(finding.ruleCode)));
}

export function shortHash(sha256: string): string {
  return sha256.slice(0, 12);
}

/** WF-133 (CR-015 §3.4): the colour band of a step, by what it does. */
export type StepFamily = "file" | "reconcile" | "check" | "output" | "flow";

export function stepFamily(kind: string): StepFamily {
  const head = kind.split(".")[0];
  if (head === "source" || head === "import") {
    return "file";
  }
  if (head === "reconcile") {
    return "reconcile";
  }
  if (head === "check" || head === "rule") {
    return "check";
  }
  return head === "output" ? "output" : "flow";
}

/** Steps that judge records and gave no result in a run. */
export const silentChecks = (steps: { nodeId: string; nodeKind: string; status: string }[]): string[] =>
  steps.filter((step) => ["check.criteria", "reconcile.tables"].includes(step.nodeKind) && step.status !== "SUCCEEDED").map((step) => step.nodeId);
