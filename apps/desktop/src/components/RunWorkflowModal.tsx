import { useState } from "react";

import { chooseWorkbook, errorMessage, runWorkflowDraft, runWorkflowFromEditor } from "../api";
import { Badge } from "./Badge";
import { FileDetailModal, SourceRowsView } from "./FileDetailModal";
import { USER_DEFINED, USER_RULE_LABEL, severityLabels, severityTone } from "../lib/audit";
import { formatDate, formatNumber } from "../lib/format";
import type { EditorRun, WorkflowDefinition, WorkflowGraph, WorkflowNode, WorkflowNodeRun } from "../types";
import { WorkflowDiagram } from "./WorkflowDiagram";
import { ResultTables } from "./ResultTable";
import { StepSummary } from "./StepSummary";
import { ZoomControls } from "./ZoomControls";
import { useSplit } from "./ui/split";
import type { Zoom } from "../lib/zoom";
import { Button } from "./ui/button";
import { Dialog, DialogBody, DialogCloseButton, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "./ui/dialog";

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
  /** CR-019: "Chạy thử" of the editor's unsaved definition; nothing is stored. */
  draft?: WorkflowDefinition;
}

/**
 * Runs a saved version with one file per file step (WF-078). Rust decides
 * whether it is a real run (stored, reviewed under the diagram) or a trial
 * run (nothing stored) and says why; this dialog only shows the result.
 */
export function RunWorkflowModal({ workflowKey, version, nodes, onClose, onOpenRun, draft }: RunWorkflowModalProps) {
  const fileSteps = nodes.filter((node) => FILE_STEPS.has(node.kind));
  const [date, setDate] = useState(vietnamToday);
  const [files, setFiles] = useState<Record<string, string>>({});
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<EditorRun | null>(null);
  const [error, setError] = useState<string | null>(null);
  // WF-097: the "Tệp Excel" step whose picked file is shown in detail.
  const [detailOf, setDetailOf] = useState<WorkflowNode | null>(null);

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
      setResult(
        draft ? await runWorkflowDraft(draft, date, files) : await runWorkflowFromEditor(workflowKey, version, date, files),
      );
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setRunning(false);
    }
  };

  const stopped = result?.nodes.filter((node) => node.status === "FAILED" || node.status === "INSUFFICIENT_DATA") ?? [];

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="max-w-[1180px]">
        <DialogHeader>
          <div>
            <p className="eyebrow">{draft ? "Chạy thử" : "Chạy quy trình"}</p>
            <DialogTitle asChild>
              <h3 className="mt-0.5 mb-0">{draft ? "Bản đang sửa, chưa lưu" : `Bản v${version}`}</h3>
            </DialogTitle>
          </div>
          <DialogCloseButton label="Đóng" />
        </DialogHeader>

        <DialogBody>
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
                    <Button variant="secondary" onClick={() => void pick(node.id)}>
                      Chọn tệp…
                    </Button>
                    {files[node.id] && node.kind === "source.excel" && typeof node.params.schema === "string" && (
                      <Button variant="secondary" onClick={() => setDetailOf(node)}>
                        Xem chi tiết
                      </Button>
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
                    <Button
                      variant="secondary"
                      onClick={() => result.workflowRunId && onOpenRun(result.workflowRunId)}
                    >
                      Xem và xác minh kết quả
                    </Button>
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
              {draft && result.nodes.length > 0 && (
                <RunOnDiagram draft={draft} nodes={nodes} result={result} version={version} workflowKey={workflowKey} files={files} />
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
        </DialogBody>

        {detailOf && files[detailOf.id] && (
          <FileDetailModal
            path={files[detailOf.id]}
            schema={String(detailOf.params.schema)}
            schemaVersion={typeof detailOf.params.schema_version === "number" ? detailOf.params.schema_version : null}
            stepLabel={detailOf.label}
            onClose={() => setDetailOf(null)}
          />
        )}

        <DialogFooter>
          <Button variant="secondary" onClick={onClose}>
            Hủy
          </Button>
          <span className="finding-sub dialog-foot-note">
            {draft
              ? "Tệp chỉ được đọc, không bị sửa. Chạy thử không lưu kết quả và không ghi vào Lịch sử."
              : "Tệp chỉ được đọc, không bị sửa. Lần chạy thật ghi lại mã SHA-256 của từng tệp để chạy lại đúng như cũ."}
          </span>
          <Button variant="primary" disabled={!ready || running} onClick={() => void run()}>
            {running ? "Đang chạy…" : draft ? "Chạy thử" : "Chạy"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

const nodeStatusLabels: Record<WorkflowNodeRun["status"], string> = {
  SUCCEEDED: "Chạy xong",
  FAILED: "Lỗi",
  SKIPPED: "Bỏ qua",
  INSUFFICIENT_DATA: "Thiếu dữ liệu",
};

/**
 * CR-022: the trial run on the diagram of the definition it ran; a picked
 * step shows its status, counts and its own findings on the right.
 */
function RunOnDiagram({
  draft,
  nodes,
  result,
  version,
  workflowKey,
  files,
}: {
  /** Step id → the file picked for it: a "Tệp Excel" step shows what it read. */
  files: Record<string, string>;
  draft: WorkflowDefinition;
  nodes: WorkflowNode[];
  result: EditorRun;
  version: number;
  workflowKey: string;
}) {
  const [selected, setSelected] = useState<string | null>(null);
  const [zoom, setZoom] = useState<Zoom>(1);
  const split = useSplit("trial-split", 62, 30, 80);
  const graph: WorkflowGraph = {
    key: `trial:${workflowKey}`,
    name: draft.name,
    description: null,
    version: { version, status: "DRAFT", origin: "USER", sha256: "", note: null, createdAt: "" },
    nodes,
    edges: draft.edges.map((edge) => ({
      fromNode: edge.from.node,
      fromPort: edge.from.port,
      toNode: edge.to.node,
      toPort: edge.to.port,
      dataLabel: "",
    })),
  };
  const steps = new Map<string, WorkflowNodeRun>(
    result.nodes.map((node, seq) => [
      node.nodeId,
      {
        seq,
        nodeId: node.nodeId,
        nodeKind: node.nodeKind,
        status: node.status,
        skipKind: null,
        skipNode: null,
        errorCode: node.errorCode,
        recordsIn: node.recordsIn,
        recordsOut: node.recordsOut,
        durationMs: 0,
        missingInputs: [],
        ruleCodes: node.ruleCodes,
      },
    ]),
  );
  const step = selected ? steps.get(selected) ?? null : null;
  const label = nodes.find((node) => node.id === selected)?.label ?? selected;
  const own = step ? result.findings.filter((finding) => step.ruleCodes.includes(finding.ruleCode)) : [];
  const picked = nodes.find((node) => node.id === selected) ?? null;
  const tables = { reconciles: result.reconciles, checks: result.checks };
  return (
    <div
      ref={split.frameRef}
      className="run-diagram"
      style={{ gridTemplateColumns: split.columns }}
      aria-label="Kết quả trên sơ đồ"
      role="group"
    >
      <div className="wf-canvas-frame wf-run-stage">
        <WorkflowDiagram
          graph={graph}
          steps={steps}
          selected={selected}
          onSelect={(id) => setSelected(id === selected ? null : id)}
          zoom={zoom}
          onZoom={setZoom}
        />
        <ZoomControls zoom={zoom} onChange={setZoom} />
      </div>
      <div {...split.handleProps} />
      <aside className="wf-run-side" aria-label="Kết quả của bước">
        {!step || !picked ? (
          <>
            <p className="muted">Bấm một bước trên sơ đồ để xem kết quả của bước đó.</p>
            <ResultTables results={tables} />
          </>
        ) : (
          <>
            <h4 className="run-diagram-title">{label}</h4>
            <StepSummary node={picked} nodes={nodes} edges={graph.edges} />
            <dl className="wf-facts">
              <div>
                <dt>Trạng thái</dt>
                <dd>{nodeStatusLabels[step.status]}</dd>
              </div>
              {step.errorCode && (
                <div>
                  <dt>Mã lỗi</dt>
                  <dd>
                    <code>{step.errorCode}</code>
                  </dd>
                </div>
              )}
              <div>
                <dt>Bản ghi</dt>
                <dd>
                  vào {formatNumber(step.recordsIn)} · ra {formatNumber(step.recordsOut)}
                </dd>
              </div>
            </dl>
            {step.ruleCodes.length > 0 && (
              <>
                <h4 className="run-diagram-title">Kết quả của bước: {formatNumber(own.length)}</h4>
                {own.length === 0 ? (
                  <p className="muted">Không có chênh lệch cần kiểm tra ở bước này.</p>
                ) : (
                  <ul className="run-diagram-findings">
                    {own.slice(0, 200).map((finding, index) => (
                      <li key={index}>
                        <Badge tone={severityTone(finding.severity)}>{severityLabels[finding.severity]}</Badge>{" "}
                        {finding.record ?? ""} · {finding.message}
                      </li>
                    ))}
                  </ul>
                )}
              </>
            )}
            <ResultTables results={tables} step={{ nodeId: step.nodeId, ruleCodes: step.ruleCodes }} />
            {FILE_STEPS.has(picked.kind) && files[picked.id] && typeof picked.params.schema === "string" && (
              <section aria-label="Dữ liệu đã đọc">
                <h4 className="run-diagram-title">Dữ liệu đã đọc</h4>
                <SourceRowsView
                  path={files[picked.id]}
                  schema={picked.params.schema}
                  schemaVersion={typeof picked.params.schema_version === "number" ? picked.params.schema_version : null}
                />
              </section>
            )}
          </>
        )}
      </aside>
    </div>
  );
}
