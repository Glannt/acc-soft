import { useId, useState } from "react";

import { chooseWorkbook, errorMessage, runWorkflowDraft, runWorkflowFromEditor, saveWorkflowRun } from "../api";
import { Badge } from "./Badge";
import { FileDetailModal, RowsTable, SourceRowsView } from "./FileDetailModal";
import { PAGE_SIZE, pageLabel, sourceCellText } from "../lib/sourceRows";
import { matchesSearch } from "../lib/search";
import { SearchBox } from "./SearchBox";
import { TablePager } from "./TablePager";
import { USER_DEFINED, USER_RULE_LABEL, severityLabels, severityTone } from "../lib/audit";
import { formatDate, formatNumber } from "../lib/format";
import { checkMark } from "../lib/resultTable";
import { FilterMenu, FilterSwitch } from "./FilterMenu";
import type { CheckTable, EditorRun, FilterTable, WorkflowDefinition, WorkflowGraph, WorkflowNode, WorkflowNodeRun } from "../types";
import { WorkflowDiagram } from "./WorkflowDiagram";
import { ResultTables } from "./ResultTable";
import { StepSummary } from "./StepSummary";
import { stepRefName, stepRefOf, stepRefsKey, useStepNames } from "./StepBadge";
import { TableIssues } from "./TableIssues";
import { ZoomControls } from "./ZoomControls";
import type { Zoom } from "../lib/zoom";
import { Button } from "./ui/button";
import { Dialog, DialogTitle } from "./ui/dialog";
import { ModalBody, ModalCloseButton, ModalContent, ModalFooter, ModalHeader } from "./Modal";
import { Input } from "./ui/input";
import { Checkbox } from "./ui/checkbox";
import { Field, FieldLabel } from "./ui/field";
import { Alert, AlertDescription, AlertTitle } from "./ui/alert";
import { useToast } from "../lib/toast";

/** Steps that read a file the user picks for the run. */
const FILE_STEPS = new Set(["source.excel", "source.daily_report", "source.invoice_detail"]);

const runStatusLabels: Record<EditorRun["status"], string> = {
  COMPLETED: "Chạy xong mọi bước",
  PARTIAL: "Có bước không chạy",
  FAILED: "Không chạy được",
};

/** CR-023 "Luôn lưu khi chạy", kept on this computer. */
const ALWAYS_SAVE_KEY = "acc-soft.run.always-save";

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
 * Runs a saved version with one file per file step (WF-078). CR-023: the
 * result stays in memory only (closing the dialog drops it) until "Lưu lần
 * đối soát", or at once with "Luôn lưu khi chạy". A draft's run is never
 * stored: its version is not saved yet.
 */
export function RunWorkflowModal({ workflowKey, version, nodes, onClose, onOpenRun, draft }: RunWorkflowModalProps) {
  const fileSteps = nodes.filter((node) => FILE_STEPS.has(node.kind));
  // The name of the file declaration (e.g. "HDTH"), like the diagram shows it.
  const names = useStepNames(stepRefsKey(fileSteps));
  const declarationName = (node: WorkflowNode) => {
    const ref = stepRefOf(node, node.kind);
    return ref ? stepRefName(ref, names) : "";
  };
  const [date, setDate] = useState(vietnamToday);
  const id = useId();
  const [files, setFiles] = useState<Record<string, string>>({});
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<EditorRun | null>(null);
  const [error, setError] = useState<string | null>(null);
  useToast(error, "error", "Không chạy được");
  // WF-097: the "Tệp Excel" step whose picked file is shown in detail.
  const [detailOf, setDetailOf] = useState<WorkflowNode | null>(null);
  const [saving, setSaving] = useState(false);
  const [alwaysSave, setAlwaysSave] = useState(() => localStorage.getItem(ALWAYS_SAVE_KEY) === "1");
  const toggleAlwaysSave = (on: boolean) => {
    setAlwaysSave(on);
    localStorage.setItem(ALWAYS_SAVE_KEY, on ? "1" : "0");
  };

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
        draft ? await runWorkflowDraft(draft, date, files) : await runWorkflowFromEditor(workflowKey, version, date, files, alwaysSave),
      );
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setRunning(false);
    }
  };

  const save = async () => {
    if (!result?.inputs) {
      return;
    }
    setSaving(true);
    setError(null);
    try {
      setResult(await saveWorkflowRun(workflowKey, version, date, result.inputs));
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setSaving(false);
    }
  };

  const stopped = result?.nodes.filter((node) => node.status === "FAILED" || node.status === "INSUFFICIENT_DATA") ?? [];

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <ModalContent className="sm:max-w-[1180px]">
        <ModalHeader>
          <div>
            <p className="eyebrow">{draft ? "Chạy thử" : "Chạy quy trình"}</p>
            <DialogTitle asChild>
              <h3 className="mt-0.5 mb-0">{draft ? "Bản đang sửa, chưa lưu" : `Bản v${version}`}</h3>
            </DialogTitle>
          </div>
          <ModalCloseButton label="Đóng" />
        </ModalHeader>

        <ModalBody>
          <Field>
            <FieldLabel htmlFor={`${id}-date`}>Ngày bán</FieldLabel>
            <Input id={`${id}-date`} type="date" value={date} onChange={(event) => setDate(event.target.value)} />
          </Field>

          {fileSteps.length === 0 ? (
            <p className="muted">Quy trình này không có bước nào cần chọn tệp.</p>
          ) : (
            <ul className="run-files">
              {fileSteps.map((node) => (
                <li key={node.id}>
                  <span>
                    <strong>{declarationName(node) || node.label}</strong>{" "}
                    <span className="muted">· {declarationName(node) ? node.label : node.id}</span>
                  </span>
                  <span className="run-file-name">
                    {files[node.id] ? fileName(files[node.id]) : <span className="muted">Chưa chọn tệp</span>}
                  </span>
                  <span className="run-file-actions">
                    <Button variant="outline" onClick={() => void pick(node.id)}>
                      Chọn tệp…
                    </Button>
                    {files[node.id] && node.kind === "source.excel" && typeof node.params.schema === "string" && (
                      <Button variant="outline" onClick={() => setDetailOf(node)}>
                        Xem chi tiết
                      </Button>
                    )}
                  </span>
                </li>
              ))}
            </ul>
          )}


          {result && (
            <section aria-live="polite">
              {draft ? (
                <Alert className="mt-4" role="status">
                  <AlertTitle>Chạy thử — không lưu kết quả</AlertTitle>
                  <AlertDescription>
                    {result.trialReasons.join(" ")} Bấm Lưu rồi chạy từ phiên bản đó để lưu lần chạy.
                  </AlertDescription>
                </Alert>
              ) : !result.workflowRunId ? (
                <Alert className="mt-4" role="status">
                  <AlertTitle>Chưa lưu</AlertTitle>
                  <AlertDescription>
                    Kết quả chỉ nằm trong bộ nhớ; đóng hộp này là bỏ đi. Bấm “Lưu lần đối soát” để xem lại và xác minh sau.
                  </AlertDescription>
                  <Button variant="outline" className="col-start-2 mt-2 justify-self-start" disabled={!result.inputs || saving} onClick={() => void save()}>
                    {saving ? "Đang lưu…" : "Lưu lần đối soát"}
                  </Button>
                </Alert>
              ) : (
                <Alert className="mt-4" role="status">
                  <AlertTitle>
                    {result.auditRunId ? "Đã lưu" : "Chưa lưu được"}
                  </AlertTitle>
                  <AlertDescription>
                    {result.auditRunId
                      ? `Đã lưu lần chạy ngày ${formatDate(date)}; xem và xác minh dưới sơ đồ quy trình.`
                      : "Lần chạy đã ghi vào nhật ký nhưng không có kết quả nào được lưu."}
                  </AlertDescription>
                  {result.workflowRunId && (
                    <Button
                      variant="outline"
                      className="col-start-2 mt-2 justify-self-start"
                      onClick={() => result.workflowRunId && onOpenRun(result.workflowRunId)}
                    >
                      Xem và xác minh kết quả
                    </Button>
                  )}
                </Alert>
              )}
              {result.status === "COMPLETED" && stopped.length === 0 && result.findings.length === 0 ? (
                <Alert className="mt-4 border-in-line bg-in-wash text-in-text" role="status">
                  <AlertTitle>✓ Không phát hiện sai sót</AlertTitle>
                  <AlertDescription>
                    Mọi bước chạy xong, không có chênh lệch nào theo quy tắc đã cấu hình.
                  </AlertDescription>
                </Alert>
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
        </ModalBody>

        {detailOf && files[detailOf.id] && (
          <FileDetailModal
            path={files[detailOf.id]}
            schema={String(detailOf.params.schema)}
            schemaVersion={typeof detailOf.params.schema_version === "number" ? detailOf.params.schema_version : null}
            stepLabel={detailOf.label}
            onClose={() => setDetailOf(null)}
          />
        )}

        <ModalFooter>
          <Button variant="outline" onClick={onClose}>
            Hủy
          </Button>
          <span className="finding-sub dialog-foot-note">
            {draft
              ? "Tệp chỉ được đọc, không bị sửa. Chạy thử không lưu kết quả và không ghi vào Lịch sử."
              : "Tệp chỉ được đọc, không bị sửa. Lần chạy được lưu ghi lại mã SHA-256 của từng tệp; lưu khi tệp đã đổi thì bị từ chối."}
          </span>
          {!draft && (
            <Field orientation="horizontal" className="w-auto">
              <Checkbox
                id={`${id}-always-save`}
                checked={alwaysSave}
                onCheckedChange={(checked) => toggleAlwaysSave(checked === true)}
              />
              <FieldLabel htmlFor={`${id}-always-save`}>Luôn lưu khi chạy</FieldLabel>
            </Field>
          )}
          <Button variant="default" disabled={!ready || running} onClick={() => void run()}>
            {running ? "Đang chạy…" : draft ? "Chạy thử" : "Chạy"}
          </Button>
        </ModalFooter>
      </ModalContent>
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
  // Feedback 10/12/2026: the canvas takes the width; a step's details open in a dialog.
  return (
    <>
      <div className="run-diagram" aria-label="Kết quả trên sơ đồ" role="group">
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
      </div>
      <p className="muted">Bấm một bước trên sơ đồ để xem chi tiết của bước đó.</p>
      <ResultTables results={tables} />
      {step && picked && (
        <Dialog open onOpenChange={(open) => !open && setSelected(null)}>
          <ModalContent className="sm:max-w-[1180px]" aria-label="Kết quả của bước">
            <ModalHeader>
              <div>
                <p className="eyebrow">Chi tiết bước</p>
                <DialogTitle asChild>
                  <h3 className="mt-0.5 mb-0">{label}</h3>
                </DialogTitle>
              </div>
              <ModalCloseButton label="Đóng" />
            </ModalHeader>
            <ModalBody>
            <div className="step-detail">
            <StepSummary node={picked} nodes={nodes} edges={graph.edges} />
            <section className="step-detail-run" aria-label="Lần chạy thử">
            <h4 className="run-diagram-title">Lần chạy thử</h4>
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
            </section>
            </div>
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
            {(picked.kind === "table.filter" || picked.kind === "table.group" || picked.kind === "table.totals") &&
              (() => {
                const kept = result.filters?.find((table) => table.nodeId === picked.id);
                return kept ? (
                  <FilterRows table={kept} grouped={picked.kind === "table.group"} totals={picked.kind === "table.totals"} />
                ) : null;
              })()}
            {picked.kind === "check.criteria" &&
              (() => {
                const checked = result.checkTables?.find((table) => table.nodeId === picked.id);
                return checked ? <CheckRows check={checked} /> : null;
              })()}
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
            </ModalBody>
          </ModalContent>
        </Dialog>
      )}
    </>
  );
}

/**
 * What a "Kiểm tra" step read and each record's result, passed ones too
 * (owner, 11/12/2026). A file input shows its lines with a result column; a
 * reconciliation input shows each key, its table being on the "Đối soát" step.
 */
function CheckRows({ check }: { check: CheckTable }) {
  const [flaggedOnly, setFlaggedOnly] = useState(false);
  const [page, setPage] = useState(0);
  const [query, setQuery] = useState("");
  const flagged = check.results.filter((r) => r.severity).length;
  const unknown = check.results.filter((r) => r.outcome === "INSUFFICIENT_DATA").length;
  const lines = check.results.map((result, index) => ({ result, record: check.input?.rows[index] }));
  const found = lines.filter(
    ({ result, record }) =>
      (!flaggedOnly || result.severity || result.outcome === "INSUFFICIENT_DATA") &&
      matchesSearch(query, [
        ...(result.record.keys ?? []),
        ...Object.values(record?.cells ?? {}).flatMap((cell) => [cell.raw, sourceCellText(cell)]),
        ...(record?.group_rows ?? []),
      ]),
  );
  const shown = found.slice(page * PAGE_SIZE, (page + 1) * PAGE_SIZE);
  return (
    <section aria-label="Dữ liệu vào và kết quả">
      <h4 className="run-diagram-title">Dữ liệu vào và kết quả</h4>
      <p className="finding-sub">
        {check.input
          ? `Tệp ${check.input.fileName} · trang “${check.input.sheet}” · `
          : "Bảng của bước Đối soát · "}
        {formatNumber(check.total)} {check.input ? "dòng" : "mã"} được kiểm tra: {formatNumber(check.total - flagged - unknown)} đạt ·{" "}
        {formatNumber(flagged)} cần kiểm tra · {formatNumber(unknown)} chưa đủ dữ liệu
        {check.total > check.results.length && ` · hiện ${formatNumber(check.results.length)} dòng đầu`}
      </p>
      <div className="table-tools">
        <SearchBox
          value={query}
          onChange={(next) => {
            setQuery(next);
            setPage(0);
          }}
          label="Tìm trong dữ liệu vào"
          placeholder="Tìm mã, tên hàng, số tiền…"
        />
        <FilterMenu active={flaggedOnly ? 1 : 0}>
          <FilterSwitch
            label={`Chỉ dòng chưa đạt (${formatNumber(flagged + unknown)})`}
            checked={flaggedOnly}
            onChange={(on) => {
              setFlaggedOnly(on);
              setPage(0);
            }}
          />
        </FilterMenu>
      </div>
      {check.input ? (
        <RowsTable
          columns={check.input.columns}
          rows={shown.map((line) => line.record!).filter(Boolean)}
          marks={shown.map((line) => checkMark(line.result.outcome, line.result.severity))}
          caption="Các dòng bước Kiểm tra đã đọc và kết quả"
        />
      ) : (
        <div className="table-frame">
          <table>
            <caption className="sr-only">Các mã bước Kiểm tra đã đọc và kết quả</caption>
            <thead>
              <tr>
                <th scope="col">Kết quả</th>
                <th scope="col">Mã</th>
              </tr>
            </thead>
            <tbody>
              {shown.map(({ result }, index) => {
                const mark = checkMark(result.outcome, result.severity);
                return (
                  <tr key={index}>
                    <td className={`result-cell result-${mark.tone}`}>
                      {mark.symbol} {mark.label}
                    </td>
                    <td>{(result.record.keys ?? []).join(" · ")}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
      <div className="table-pager">
        <span className="muted">{pageLabel(page * PAGE_SIZE, shown.length, found.length)}</span>
        <TablePager page={page} pageCount={Math.ceil(found.length / PAGE_SIZE)} onChange={setPage} label="Phân trang dữ liệu vào" />
      </div>
    </section>
  );
}

/**
 * CR-023: the lines a "Lọc bảng" step kept; CR-027: the table a "Gom nhóm"
 * step made, one line per group with its source rows and what it could not
 * place. A page at a time (first 500 only).
 */
function FilterRows({ table, grouped = false, totals = false }: { table: FilterTable; grouped?: boolean; totals?: boolean }) {
  const [page, setPage] = useState(0);
  const [query, setQuery] = useState("");
  const found = table.rows.filter((record) =>
    matchesSearch(query, [
      ...Object.values(record.cells).flatMap((cell) => [cell.raw, sourceCellText(cell)]),
      ...(record.group_rows ?? []),
    ]),
  );
  const shown = found.slice(page * PAGE_SIZE, (page + 1) * PAGE_SIZE);
  const title = totals ? "Các tổng" : grouped ? "Bảng sau khi gom nhóm" : "Bảng sau khi lọc";
  if (totals) {
    // CR-034: one record; its row is not an Excel row, each issue names its table.
    return (
      <section aria-label={title}>
        <h4 className="run-diagram-title">{title}</h4>
        <p className="finding-sub">Cộng mọi dòng của {table.fileName} · {formatNumber(table.columns.length)} tổng</p>
        {(table.issues?.length ?? 0) > 0 && <TableIssues issues={(table.issues ?? []).map((issue) => ({ ...issue, file: table.fileName }))} />}
        <RowsTable columns={table.columns} rows={table.rows} caption="Các tổng bước Tính tổng tạo ra" />
      </section>
    );
  }
  const lines = table.rows.reduce((sum, record) => sum + (record.group_rows?.length || 1), 0);
  return (
    <section aria-label={title}>
      <h4 className="run-diagram-title">{title}</h4>
      <p className="finding-sub">
        Tệp {table.fileName} · trang “{table.sheet}” · {formatNumber(table.columns.length)} cột ·{" "}
        {grouped ? `${formatNumber(table.total)} nhóm` : `${formatNumber(table.total)} dòng giữ lại`}
        {grouped && table.total === table.rows.length && ` từ ${formatNumber(lines)} dòng của tệp`}
        {table.filteredRows > 0 && ` · ${formatNumber(table.filteredRows)} dòng bị lọc`}
        {table.total > table.rows.length && ` · hiện ${formatNumber(table.rows.length)} ${grouped ? "nhóm" : "dòng"} đầu`}
      </p>
      {(table.issues?.length ?? 0) > 0 && (
        <TableIssues issues={(table.issues ?? []).map((issue) => ({ ...issue, file: table.fileName }))} />
      )}
      <SearchBox
        className="mb-3"
        value={query}
        onChange={(next) => {
          setQuery(next);
          setPage(0);
        }}
        label={grouped ? "Tìm trong bảng đã gom" : "Tìm trong bảng đã lọc"}
        placeholder="Tìm mã, tên hàng, số tiền…"
      />
      <RowsTable
        columns={table.columns}
        rows={shown}
        caption={grouped ? "Các nhóm bước Gom nhóm tạo ra" : "Các dòng bước Lọc bảng giữ lại"}
      />
      <div className="table-pager">
        <span className="muted">{pageLabel(page * PAGE_SIZE, shown.length, found.length)}</span>
        <TablePager
          page={page}
          pageCount={Math.ceil(found.length / PAGE_SIZE)}
          onChange={setPage}
          label="Phân trang bảng sau khi lọc"
        />
      </div>
    </section>
  );
}
