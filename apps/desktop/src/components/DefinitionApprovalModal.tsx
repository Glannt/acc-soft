import { useCallback, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

import {
  definitionLifecycle,
  errorMessage,
  listCriteriaSets,
  listReconcileSets,
  listSourceSchemas,
  setDefinitionStatus,
} from "../api";
import { Badge } from "./Badge";
import { formatDateTime } from "../lib/format";
import type { Tone } from "../lib/format";
import type { DefinitionKind, DefinitionStatus, Lifecycle, LifecycleVersion } from "../types";
import { Select } from "./Select";

export const DEFINITION_STATUS_LABEL: Record<DefinitionStatus, string> = {
  DRAFT: "Nháp",
  VALIDATED: "Đã kiểm tra",
  APPROVED: "Đã duyệt",
  ACTIVE: "Đang dùng",
  DEPRECATED: "Ngừng dùng",
  ARCHIVED: "Lưu trữ",
  REJECTED: "Từ chối",
};

const STATUS_TONE: Record<DefinitionStatus, Tone> = {
  DRAFT: "neutral",
  VALIDATED: "accent",
  APPROVED: "teal",
  ACTIVE: "teal",
  DEPRECATED: "muted",
  ARCHIVED: "muted",
  REJECTED: "danger",
};

const KIND_LABEL: Record<DefinitionKind, string> = {
  SOURCE_SCHEMA: "Tệp Excel",
  RECONCILE_SET: "Đối chiếu hai tệp",
  CRITERIA_SET: "Bộ tiêu chí",
};

/** The button for moving a version to `next`; Deprecated → Active is going back. */
function actionLabel(from: DefinitionStatus, next: DefinitionStatus): string {
  switch (next) {
    case "VALIDATED":
      return "Đánh dấu đã kiểm tra";
    case "APPROVED":
      return "Duyệt";
    case "ACTIVE":
      return from === "DEPRECATED" ? "Dùng lại bản này" : "Đưa vào dùng";
    case "DEPRECATED":
      return "Ngừng dùng";
    case "ARCHIVED":
      return "Lưu trữ";
    case "REJECTED":
      return "Từ chối";
    default:
      return DEFINITION_STATUS_LABEL[next];
  }
}

interface Entry {
  kind: DefinitionKind;
  key: string;
  name: string;
}

/**
 * Approval of user definitions (WF-079): Nháp → Đã kiểm tra → Đã duyệt →
 * Đang dùng, and back to an earlier approved version. Rust owns the allowed
 * steps (`next`) and the history; the user approves their own work (Q-1).
 */
export function DefinitionApprovalModal({ onClose }: { onClose: () => void }) {
  const [entries, setEntries] = useState<Entry[] | null>(null);
  const [selected, setSelected] = useState<Entry | null>(null);
  const [lifecycle, setLifecycle] = useState<Lifecycle | null>(null);
  const [reason, setReason] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const close = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    close.current?.focus();
    Promise.all([listSourceSchemas(), listReconcileSets(), listCriteriaSets()])
      .then(([schemas, sets, criteria]) => {
        const list: Entry[] = [
          ...schemas.map((d) => ({ kind: "SOURCE_SCHEMA" as const, key: d.key, name: d.definition.name })),
          ...sets.map((d) => ({ kind: "RECONCILE_SET" as const, key: d.key, name: d.definition.name })),
          ...criteria.map((d) => ({ kind: "CRITERIA_SET" as const, key: d.key, name: d.definition.name })),
        ];
        setEntries(list);
        setSelected(list[0] ?? null);
      })
      .catch((cause) => setError(errorMessage(cause)));
  }, []);

  const load = useCallback((entry: Entry) => {
    setLifecycle(null);
    definitionLifecycle(entry.kind, entry.key)
      .then(setLifecycle)
      .catch((cause) => setError(errorMessage(cause)));
  }, []);

  useEffect(() => {
    if (selected) {
      load(selected);
    }
  }, [selected, load]);

  const move = async (version: LifecycleVersion, next: DefinitionStatus) => {
    if (!selected) {
      return;
    }
    setBusy(true);
    setError(null);
    try {
      setLifecycle(await setDefinitionStatus(selected.kind, selected.key, version.version, next, reason || null));
      setReason("");
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  };

  return createPortal(
    <div className="wf-modal-layer is-page">
      <div
        className="wf-modal wf-modal-wide"
        role="dialog"
        aria-modal="true"
        aria-labelledby="wf-approve-title"
        onKeyDown={(event) => {
          event.stopPropagation();
          if (event.key === "Escape") {
            event.preventDefault();
            onClose();
          }
        }}
      >
        <header className="wf-modal-head">
          <div>
            <p className="eyebrow">Quy tắc do bạn tạo</p>
            <h3 id="wf-approve-title">Duyệt định nghĩa</h3>
          </div>
          <button ref={close} type="button" className="wf-close" aria-label="Đóng" onClick={onClose}>
            ×
          </button>
        </header>

        <div className="wf-modal-body">
          <p className="finding-sub">
            Chỉ bản Đang dùng mới chạy thật và lưu kết quả. Mỗi bước phải đi lần lượt: Nháp → Đã kiểm tra → Đã duyệt →
            Đang dùng. Đưa một bản vào dùng sẽ ngừng bản đang dùng trước đó.
          </p>

          {error && (
            <div className="notice notice-error" role="alert">
              <span className="notice-kicker">Không thực hiện được</span>
              <span className="notice-body">{error}</span>
            </div>
          )}

          {entries === null ? (
            <p className="muted">Đang tải…</p>
          ) : entries.length === 0 ? (
            <p className="muted">Chưa có định nghĩa nào. Tạo tệp Excel, đối chiếu hoặc bộ tiêu chí khi sửa quy trình.</p>
          ) : (
            <>
              <label className="audit-field">
                <span className="aside-label">Định nghĩa</span>
                <Select
                  value={selected ? `${selected.kind}/${selected.key}` : ""}
                  onChange={(event) =>
                    setSelected(entries.find((e) => `${e.kind}/${e.key}` === event.target.value) ?? null)
                  }
                >
                  {entries.map((e) => (
                    <option key={`${e.kind}/${e.key}`} value={`${e.kind}/${e.key}`}>
                      {KIND_LABEL[e.kind]} · {e.name}
                    </option>
                  ))}
                </Select>
              </label>

              <label className="audit-field">
                <span className="aside-label">Lý do (không bắt buộc)</span>
                <input value={reason} maxLength={500} onChange={(event) => setReason(event.target.value)} />
              </label>

              {lifecycle === null ? (
                <p className="muted">Đang tải…</p>
              ) : (
                <>
                  <div className="table-frame">
                    <table>
                      <thead>
                        <tr>
                          <th scope="col">Bản</th>
                          <th scope="col">Tên</th>
                          <th scope="col">Trạng thái</th>
                          <th scope="col">Lưu lúc</th>
                          <th scope="col">Thao tác</th>
                        </tr>
                      </thead>
                      <tbody>
                        {lifecycle.versions.map((v) => (
                          <tr key={v.version}>
                            <td className="nowrap">v{v.version}</td>
                            <td>
                              {v.name ?? "—"}
                              {v.changeReason && <span className="muted"> · {v.changeReason}</span>}
                            </td>
                            <td>
                              <Badge tone={STATUS_TONE[v.status]}>{DEFINITION_STATUS_LABEL[v.status]}</Badge>
                            </td>
                            <td className="nowrap">{formatDateTime(v.createdAt)}</td>
                            <td>
                              <span className="approval-actions">
                                {v.next.map((next) => (
                                  <button
                                    key={next}
                                    type="button"
                                    className={next === "REJECTED" || next === "ARCHIVED" || next === "DEPRECATED"
                                      ? "button button-secondary"
                                      : "button"}
                                    disabled={busy}
                                    onClick={() => void move(v, next)}
                                  >
                                    {actionLabel(v.status, next)}
                                  </button>
                                ))}
                              </span>
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>

                  <h4 className="reconcile-heading">Lịch sử trạng thái</h4>
                  <ol className="approval-history">
                    {[...lifecycle.events].reverse().map((event, index) => (
                      <li key={index}>
                        <span className="nowrap">{formatDateTime(event.at)}</span> · v{event.version} →{" "}
                        <strong>{DEFINITION_STATUS_LABEL[event.status]}</strong>
                        {event.reason && <span className="muted"> · {event.reason}</span>}
                      </li>
                    ))}
                  </ol>
                </>
              )}
            </>
          )}
        </div>

        <footer className="wf-modal-foot">
          <span className="finding-sub">Kết quả từ các định nghĩa này được ghi “Quy tắc do bạn tạo”.</span>
          <button type="button" className="button button-secondary" onClick={onClose}>
            Đóng
          </button>
        </footer>
      </div>
    </div>,
    document.body,
  );
}
