// Licensing helpers for the UI (CR-020 §3.4, LIC-006). Display only: the Rust
// gate decides; this hides or disables controls the session lacks.

import type { LicenseView } from "../types";
import { errorCode, errorMessage } from "./errors";

export type PermCode =
  | "workflow.view"
  | "workflow.edit"
  | "workflow.run"
  | "run.view"
  | "run.export"
  | "config.reconcile.edit"
  | "config.criteria.edit"
  | "settings.edit"
  | "license.view";

/** Labels from the CR-020 §3.4 table. */
export const PERM_LABELS: Record<PermCode, string> = {
  "workflow.view": "Xem danh sách, sơ đồ quy trình",
  "workflow.edit": "Tạo, sửa, lưu nháp, lưu phiên bản quy trình; khai báo cột",
  "workflow.run": "Chạy quy trình (kể cả chạy thử)",
  "run.view": "Xem lịch sử và kết quả lần chạy",
  "run.export": "Xuất Excel kết quả",
  "config.reconcile.edit": "Sửa cấu hình đối soát",
  "config.criteria.edit": "Sửa bộ tiêu chí kiểm tra",
  "settings.edit": "Sửa cài đặt chung (múi giờ, …)",
  "license.view": "Xem vé/giấy phép đang dùng",
};

const READ_ONLY_REASONS: Record<string, string> = {
  EXPIRED: "vé hết hạn",
  BLOCKED: "tài khoản bị chặn",
  CLOCK_ROLLBACK: "đồng hồ máy bị lùi",
};

export function readOnlyText(reason: string | null): string {
  const why = (reason && READ_ONLY_REASONS[reason]) || "vé chưa hợp lệ";
  return `Chế độ chỉ xem: ${why} — kết nối mạng để làm mới.`;
}

/** True when the session holds the permission; read-only keeps two only. */
export function can(view: LicenseView | null, perm: PermCode): boolean {
  if (!view?.signedIn || !view.perms.includes(perm)) {
    return false;
  }
  return view.mode !== "READ_ONLY" || perm === "run.view" || perm === "license.view";
}

const OWNER_PERMS: ReadonlySet<PermCode> = new Set(["workflow.edit", "config.reconcile.edit", "config.criteria.edit"]);

/** CR-042 §2: `can` inside a workflow this account made; `workflow.run` is enough to change it. */
export function canAsOwner(view: LicenseView | null, perm: PermCode): boolean {
  return can(view, perm) || (OWNER_PERMS.has(perm) && can(view, "workflow.run"));
}

const STATE_ERRORS: Record<string, string> = {
  LICENSE_REQUIRED: "Chưa có vé hợp lệ. Mở Sổ Cái từ PortableSoftwareHub.",
  PERMISSION_DENIED: "Tài khoản không có quyền thực hiện thao tác này.",
  LICENSE_STATE_UNAVAILABLE: "Chưa đọc được trạng thái giấy phép trên máy này. Thử lại sau.",
};

/** Message for a failed status read or a refused command. */
export function licenseErrorText(error: unknown): string {
  const code = errorCode(error);
  return (code && STATE_ERRORS[code]) || errorMessage(error);
}


/**
 * Re-reads the license status every `everyMs` and whenever `target` gets
 * `focus`, skipping a tick while the previous read is still running. Needed
 * because the session can expire or be blocked while the window stays open.
 * Returns the stop function.
 */
export function pollLicense(
  read: () => Promise<unknown>,
  target: EventTarget,
  everyMs = 60_000,
): () => void {
  let inFlight = false;
  const tick = () => {
    if (inFlight) {
      return;
    }
    inFlight = true;
    read()
      .catch(() => undefined)
      .finally(() => {
        inFlight = false;
      });
  };
  const timer = setInterval(tick, everyMs);
  target.addEventListener("focus", tick);
  return () => {
    clearInterval(timer);
    target.removeEventListener("focus", tick);
  };
}

/**
 * LIC-023: who created a workflow. The signed-in account shows its display
 * name; data saved before sign-in existed was the local user's.
 */
export function creatorLabel(createdBy: string | null | undefined, view: LicenseView | null): string {
  if (!createdBy) {
    return "—";
  }
  if (createdBy === "LOCAL_USER") {
    return "Người dùng cục bộ";
  }
  if (view?.accountId === createdBy && view.displayName) {
    return `${view.displayName} (${createdBy})`;
  }
  return createdBy;
}
