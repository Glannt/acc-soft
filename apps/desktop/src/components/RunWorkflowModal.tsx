import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

import { chooseWorkbook, errorMessage, runWorkflowFromEditor } from "../api";
import { Badge } from "./Badge";
import { FileDetailModal } from "./FileDetailModal";
import { USER_DEFINED, USER_RULE_LABEL, severityLabels, severityTone } from "../lib/audit";
import { formatDate, formatNumber } from "../lib/format";
import type { EditorRun, WorkflowNode } from "../types";

/** Steps that read a file the user picks for the run. */
const FILE_STEPS = new Set(["source.excel", "source.daily_report", "source.invoice_detail"]);

const runStatusLabels: Record<EditorRun["status"], string> = {
  COMPLETED: "Chạy xong mọi bước",
  PARTIAL: "Có bước không chạy",
  FAILED: "Không chạy được",
};

/** Today in Vietnam (UTC+7), `YYYY-MM-DD`. */
function vietnamToday(): string {
  return new Date(Date.now() + 7 * 3600 * 1000).toISOString().slice(0, 10);
}

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

interface RunWorkflowModalProps {
  workflowKey: string;
  version: number;
  nodes: WorkflowNode[];
  onClose: () => void;
  /** Shows a stored run with its findings in the Workflow tab (WF-098). */
  onOpenRun: (workflowRunId: string) => void;
}

/**
 * Runs a saved version with one file per file step (WF-078). Rust decides
 * whether it is a real run (stored, reviewed under the diagram) or a trial
 * run (nothing stored) and says why; this dialog only shows the result.
 */
export function RunWorkflowModal({ workflowKey, version, nodes, onClose, onOpenRun }: RunWorkflowModalProps) {
  const fileSteps = nodes.filter((node) => FILE_STEPS.has(node.kind));
  const [date, setDate] = useState(vietnamToday);
  const [files, setFiles] = useState<Record<string, string>>({});
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<EditorRun | null>(null);
  const [error, setError] = useState<string | null>(null);
  // WF-097: the "Tệp Excel" step whose picked file is shown in detail.
  const [detailOf, setDetailOf] = useState<WorkflowNode | null>(null);
  const close = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    close.current?.focus();
  }, []);

  const ready = /^\d{4}-\d{2}-\d{2}$/.test(date) && fileSteps.every((node) => files[node.id]);

  const pick = async (nodeId: string) => {
    const path = await chooseWorkbook("file");
    if (path) {
      setFiles((current) => ({ ...current, [nodeId]: path }));
      setResult(null);
    }
  };

  const run = async () => {
    setRunning(true);
    setError(null);
    setResult(null);
    try {
      setResult(await runWorkflowFromEditor(workflowKey, version, date, files));
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setRunning(false);
    }
  };

  const stopped = result?.nodes.filter((node) => node.status === "FAILED" || node.status === "INSUFFICIENT_DATA") ?? [];

  // Over the whole window: the tab panel's entry animation leaves a transform
  // that would pin a fixed layer to the panel.
  return createPortal(
    <div className="wf-modal-layer is-page">
      <div
        className="wf-modal wf-modal-wide"
        role="dialog"
        aria-modal="true"
        aria-labelledby="wf-run-title"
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
            <p className="eyebrow">Chạy quy trình</p>
            <h3 id="wf-run-title">Bản v{version}</h3>
          </div>
          <button ref={close} type="button" className="wf-close" aria-label="Đóng" onClick={onClose}>
            ×
          </button>
        </header>

        <div className="wf-modal-body">
          <label className="audit-field">
            <span className="aside-label">Ngày bán</span>
            <input type="date" value={date} onChange={(event) => setDate(event.target.value)} />
          </label>

          {fileSteps.length === 0 ? (
            <p className="muted">Quy trình này không có bước nào cần chọn tệp.</p>
          ) : (
            <ul className="run-files">
              {fileSteps.map((node) => (
                <li key={node.id}>
                  <span>
                    <strong>{node.label}</strong> <span className="muted">· {node.id}</span>
                  </span>
                  <span className="run-file-name">
                    {files[node.id] ? fileName(files[node.id]) : <span className="muted">Chưa chọn tệp</span>}
                  </span>
                  <span className="run-file-actions">
                    <button type="button" className="button button-secondary" onClick={() => void pick(node.id)}>
                      Chọn tệp…
                    </button>
                    {files[node.id] && node.kind === "source.excel" && typeof node.params.schema === "string" && (
                      <button type="button" className="button button-secondary" onClick={() => setDetailOf(node)}>
                        Xem chi tiết
                      </button>
                    )}
                  </span>
                </li>
              ))}
            </ul>
          )}

          {error && (
            <div className="notice notice-error" role="alert">
              <span className="notice-kicker">Không chạy được</span>
              <span className="notice-body">{error}</span>
            </div>
          )}

          {result && (
            <section aria-live="polite">
              {result.trial ? (
                <div className="notice" role="status">
                  <span className="notice-kicker">Chạy thử — không lưu kết quả</span>
                  <span className="notice-body">
                    {result.trialReasons.join(" ")}
                  </span>
                </div>
              ) : (
                <div className="notice" role="status">
                  <span className="notice-kicker">
                    {result.auditRunId ? "Đã lưu" : "Chưa lưu được"}
                  </span>
                  <span className="notice-body">
                    {result.auditRunId
                      ? `Đã lưu lần chạy ngày ${formatDate(date)}; xem và xác minh dưới sơ đồ quy trình.`
                      : "Lần chạy đã ghi vào nhật ký nhưng không có kết quả nào được lưu."}
                  </span>
                  {result.workflowRunId && (
                    <button
                      type="button"
                      className="button button-secondary"
                      onClick={() => result.workflowRunId && onOpenRun(result.workflowRunId)}
                    >
                      Xem và xác minh kết quả
                    </button>
                  )}
                </div>
              )}
              {result.status === "COMPLETED" && stopped.length === 0 && result.findings.length === 0 ? (
                <div className="notice notice-success" role="status">
                  <div>
                    <span className="notice-kicker">✓ Không phát hiện sai sót</span>
                    <span className="notice-body">
                      Mọi bước chạy xong, không có chênh lệch nào theo quy tắc đã cấu hình.
                    </span>
                  </div>
                </div>
              ) : (
                <p className="finding-sub">
                  {runStatusLabels[result.status]} · {formatNumber(result.findings.length)} kết quả
                </p>
              )}
              {stopped.length > 0 && (
                <ul className="run-stopped">
                  {stopped.map((node) => (
                    <li key={node.nodeId}>
                      Bước “{node.nodeId}”: {node.status === "FAILED" ? "lỗi" : "thiếu dữ liệu"}
                      {node.errorCode ? <> (mã <code>{node.errorCode}</code>)</> : null}
                    </li>
                  ))}
                </ul>
              )}
              {result.findings.length > 0 && (
                <div className="table-frame">
                  <table>
                    <thead>
                      <tr>
                        <th scope="col">Mức</th>
                        <th scope="col">Quy tắc</th>
                        <th scope="col">Bản ghi</th>
                        <th scope="col">Nguồn</th>
                        <th scope="col">Nội dung</th>
                      </tr>
                    </thead>
                    <tbody>
                      {result.findings.slice(0, 500).map((finding, index) => (
                        <tr key={index}>
                          <td>
                            <Badge tone={severityTone(finding.severity)}>{severityLabels[finding.severity]}</Badge>
                          </td>
                          <td>
                            {finding.title}
                            {finding.origin === USER_DEFINED && <span className="muted"> · {USER_RULE_LABEL}</span>}
                          </td>
                          <td className="nowrap">{finding.record ?? "—"}</td>
                          <td>
                            {finding.sources
                              .map((s) => `${s.fileName}${s.rows.length > 0 ? ` · dòng ${s.rows.join(", ")}` : ""}`)
                              .join(" · ") || "—"}
                          </td>
                          <td>{finding.message}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </section>
          )}
        </div>

        {detailOf && files[detailOf.id] && (
          <FileDetailModal
            path={files[detailOf.id]}
            schema={String(detailOf.params.schema)}
            schemaVersion={typeof detailOf.params.schema_version === "number" ? detailOf.params.schema_version : null}
            stepLabel={detailOf.label}
            onClose={() => setDetailOf(null)}
          />
        )}

        <footer className="wf-modal-foot">
          <span className="finding-sub">
            Tệp chỉ được đọc, không bị sửa. Lần chạy thật ghi lại mã SHA-256 của từng tệp để chạy lại đúng như cũ.
          </span>
          <button type="button" className="button button-secondary" onClick={onClose}>
            Đóng
          </button>
          <button type="button" className="button button-primary" disabled={!ready || running} onClick={() => void run()}>
            {running ? "Đang chạy…" : "Chạy"}
          </button>
        </footer>
      </div>
    </div>,
    document.body,
  );
}
