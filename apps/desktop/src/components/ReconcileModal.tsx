import { useEffect, useRef, useState } from "react";

import { getMapping } from "../api";
import { messageLines, versionLabel } from "../lib/mapping";
import { withCodes } from "../lib/sourceCodes";
import type { Mapping, ProfileSet } from "../types";
import { DailyEditor, HeaderEditor, RulesEditor } from "./MappingTab";
import { Select } from "./Select";

/** What the modal configures: a compare step, or the columns of one file. */
export type ConfigTarget =
  | { kind: "reconcile"; stepType: string }
  | { kind: "columns"; file: string };

interface ReconcileModalProps {
  target: ConfigTarget;
  /** The step's name as shown on the canvas. */
  stepTitle: string;
  /** Whether the step has a `profile_version` parameter to pin. */
  canPin: boolean;
  /** The step's `profile_version` (undefined = the version in use). */
  pinned: unknown;
  onPin: (version: number | undefined) => void;
  onClose: () => void;
}

/**
 * WF-048: the reconcile configuration (or a file's columns) opened over the
 * canvas, so a compare step is set up where it is connected. It edits the
 * same versioned mapping profiles as the mapping tab: every save is a new
 * version; the step may stay on the version in use or keep one version.
 */
export function ReconcileModal({ target, stepTitle, canPin, pinned, onPin, onClose }: ReconcileModalProps) {
  const [mapping, setMapping] = useState<Mapping | null>(null);
  const [error, setError] = useState<string[] | null>(null);
  const close = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    close.current?.focus();
    getMapping()
      .then(setMapping)
      .catch((cause) => setError(messageLines(cause)));
  }, []);

  const codes = mapping?.sourceCodes.active.definition.codes ?? {};
  const set: ProfileSet<unknown> | null = !mapping
    ? null
    : target.kind === "reconcile"
      ? mapping.reconcile
      : target.file === "daily_report"
        ? mapping.daily
        : target.file === "invoice_detail"
          ? mapping.invoice
          : mapping.returns;
  const heading = target.kind === "reconcile" ? "Cấu hình đối soát" : "Cột của tệp";

  return (
    <div className="wf-modal-layer">
      <div
        className="wf-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="wf-modal-title"
        onKeyDown={(event) => {
          // Keys typed in the modal never reach the canvas (Delete, arrows, undo).
          event.stopPropagation();
          if (event.key === "Escape") {
            event.preventDefault();
            onClose();
          }
        }}
      >
        <header className="wf-modal-head">
          <div>
            <p className="eyebrow">{heading}</p>
            <h3 id="wf-modal-title">{stepTitle}</h3>
          </div>
          <button ref={close} type="button" className="wf-close" aria-label={`Đóng ${heading.toLowerCase()}`} onClick={onClose}>
            ×
          </button>
        </header>

        <div className="wf-modal-body">
          {error && (
            <div className="notice notice-error" role="alert">
              <span className="notice-kicker">Không tải được cấu hình</span>
              <ul className="mapping-errors">
                {error.map((line) => (
                  <li key={line}>{line}</li>
                ))}
              </ul>
            </div>
          )}
          {!mapping && !error && <p className="muted">Đang tải cấu hình…</p>}

          {mapping && set && canPin && (
            <label className="audit-field wf-modal-pin">
              <span className="aside-label">Bước này dùng phiên bản</span>
              <Select
                value={typeof pinned === "number" ? String(pinned) : ""}
                onChange={(event) => onPin(event.target.value ? Number(event.target.value) : undefined)}
              >
                <option value="">Luôn dùng bản đang dùng ({versionLabel(set.active.version)})</option>
                {set.history.map((version) => (
                  <option key={version.version} value={version.version}>
                    Giữ cố định {versionLabel(version.version)}
                    {version.note ? ` · ${version.note}` : ""}
                  </option>
                ))}
              </Select>
              <span className="finding-sub">
                Lưu thay đổi bên dưới tạo phiên bản mới. Bước giữ cố định một phiên bản sẽ không dùng bản mới đó.
              </span>
            </label>
          )}

          {mapping && target.kind === "reconcile" && target.stepType === "rule.return_reconcile" && (
            <>
              <p className="wf-modal-note">
                {withCodes(
                  "Bước so hóa đơn trả hàng ({HDTH}) với báo cáo cuối ngày ({BC}) chưa chạy được: quy tắc so sánh của bước này chưa được duyệt. Có thể cấu hình trước các cột của tệp trả hàng.",
                  codes,
                )}
              </p>
              <HeaderEditor
                kind="RETURN_DETAIL"
                title={withCodes("Cột của tệp hóa đơn trả hàng ({HDTH})", codes)}
                lede="Chọn cột từ tiêu đề thật của tệp. Mỗi lần lưu là một phiên bản mới."
                fields={mapping.catalog.returnFields}
                set={mapping.returns}
                catalog={mapping.catalog}
                onSaved={setMapping}
              />
            </>
          )}
          {mapping && target.kind === "reconcile" && target.stepType !== "rule.return_reconcile" && (
            <RulesEditor set={mapping.reconcile} catalog={mapping.catalog} onSaved={setMapping} />
          )}

          {mapping && target.kind === "columns" && target.file === "daily_report" && (
            <DailyEditor set={mapping.daily} catalog={mapping.catalog} onSaved={setMapping} />
          )}
          {mapping && target.kind === "columns" && target.file === "invoice_detail" && (
            <HeaderEditor
              kind="INVOICE_DETAIL"
              title={withCodes("Cột của tệp hóa đơn chi tiết ({HDCT})", codes)}
              lede="Chọn cột từ tiêu đề thật của tệp. Mỗi lần lưu là một phiên bản mới."
              fields={mapping.catalog.invoiceFields}
              set={mapping.invoice}
              catalog={mapping.catalog}
              onSaved={setMapping}
            />
          )}
          {mapping && target.kind === "columns" && target.file === "return_detail" && (
            <HeaderEditor
              kind="RETURN_DETAIL"
              title={withCodes("Cột của tệp hóa đơn trả hàng ({HDTH})", codes)}
              lede="Chọn cột từ tiêu đề thật của tệp. Mỗi lần lưu là một phiên bản mới."
              fields={mapping.catalog.returnFields}
              set={mapping.returns}
              catalog={mapping.catalog}
              onSaved={setMapping}
            />
          )}
        </div>
        <footer className="wf-modal-foot">
          <span className="finding-sub">Thay đổi chưa lưu sẽ mất khi đóng.</span>
          <button type="button" className="button button-secondary" onClick={onClose}>
            Đóng
          </button>
        </footer>
      </div>
    </div>
  );
}
