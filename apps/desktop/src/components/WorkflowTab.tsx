import { useCallback, useEffect, useMemo, useState } from "react";

import {
  activateWorkflowVersion,
  errorMessage,
  getWorkflowCatalog,
  getWorkflowGraph,
  getWorkflowRun,
  listWorkflowRuns,
  listWorkflowVersions,
  listWorkflows,
  loadAuditRun,
  rerunWorkflowRun,
  saveWorkflowDraft,
} from "../api";
import { definitionFromGraph, diffDefinitions, isEmptyDiff } from "../lib/workflowEditor";
import type { Definition } from "../lib/workflowEditor";
import { ruleLabel, severityLabels, severityTone } from "../lib/audit";
import { formatDate, formatDateTime, formatNumber } from "../lib/format";
import {
  findingsOfStep,
  formatDuration,
  nodeStatusLabels,
  nodeStatusTone,
  runStatusLabels,
  runStatusTone,
  shortHash,
  skipText,
  stepCodeText,
  triggerLabel,
  versionStatusLabels,
  versionStatusTone,
} from "../lib/workflow";
import type {
  AuditRun,
  WorkflowGraph,
  WorkflowRun,
  WorkflowRunDetail,
  WorkflowCatalog,
  WorkflowSummary,
  WorkflowVersion,
} from "../types";
import { Badge } from "./Badge";
import { WorkflowDiagram } from "./WorkflowDiagram";
import { WorkflowEditor } from "./WorkflowEditor";

interface WorkflowTabProps {
  /** Opens a stored audit run in the Đối soát tab. */
  onOpenAuditRun: (auditRunId: string) => void;
}

const DEFAULT_KEY = "daily-audit-ledger";

const sourceLabels: Record<string, string> = {
  DAILY_SUMMARY: "Báo cáo cuối ngày",
  INVOICE_DETAIL: "Chi tiết hóa đơn",
};

/**
 * Workflow tab (WF-030, WF-031): the steps of a workflow as a read-only
 * diagram, the run log, each step of one run, and running a past run again
 * with exactly what it used (WF-021). Nothing here edits a workflow.
 */
export function WorkflowTab({ onOpenAuditRun }: WorkflowTabProps) {
  const [workflows, setWorkflows] = useState<WorkflowSummary[]>([]);
  const [key, setKey] = useState(DEFAULT_KEY);
  const [versions, setVersions] = useState<WorkflowVersion[]>([]);
  const [version, setVersion] = useState<number | null>(null);
  const [graph, setGraph] = useState<WorkflowGraph | null>(null);
  const [runs, setRuns] = useState<WorkflowRun[]>([]);
  const [runId, setRunId] = useState<string | null>(null);
  const [detail, setDetail] = useState<WorkflowRunDetail | null>(null);
  const [auditRun, setAuditRun] = useState<AuditRun | null>(null);
  const [nodeId, setNodeId] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [rerunning, setRerunning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  // Editing (WF-040) and comparing versions (WF-041).
  const [reloadToken, setReloadToken] = useState(0);
  const [catalog, setCatalog] = useState<WorkflowCatalog | null>(null);
  const [editing, setEditing] = useState<{ definition: Definition; version: number } | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [activationNote, setActivationNote] = useState("");
  const [acting, setActing] = useState(false);
  const [compareWith, setCompareWith] = useState<number | null>(null);
  const [compareGraph, setCompareGraph] = useState<WorkflowGraph | null>(null);

  const loadRuns = useCallback(async (workflowKey: string) => {
    const next = await listWorkflowRuns(workflowKey);
    setRuns(next);
    return next;
  }, []);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      setLoading(true);
      try {
        const [nextWorkflows, nextVersions] = await Promise.all([
          listWorkflows(),
          listWorkflowVersions(key),
          loadRuns(key),
        ]);
        if (!cancelled) {
          setWorkflows(nextWorkflows);
          setVersions(nextVersions);
          setError(null);
        }
      } catch (cause) {
        if (!cancelled) {
          setError(errorMessage(cause));
        }
      } finally {
        if (!cancelled) {
          setLoading(false);
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [key, loadRuns, reloadToken]);

  // The diagram of the chosen version (the active one by default).
  useEffect(() => {
    let cancelled = false;
    getWorkflowGraph(key, version)
      .then((next) => {
        if (!cancelled) {
          setGraph(next);
        }
      })
      .catch((cause) => {
        if (!cancelled) {
          setError(errorMessage(cause));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [key, version, reloadToken]);

  // The version to compare with (WF-041).
  useEffect(() => {
    setCompareGraph(null);
    if (compareWith === null) {
      return;
    }
    let cancelled = false;
    getWorkflowGraph(key, compareWith)
      .then((next) => {
        if (!cancelled) {
          setCompareGraph(next);
        }
      })
      .catch((cause) => {
        if (!cancelled) {
          setError(errorMessage(cause));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [key, compareWith, reloadToken]);

  useEffect(() => {
    getWorkflowCatalog()
      .then(setCatalog)
      .catch((cause) => setError(errorMessage(cause)));
  }, []);

  // One run with its steps, and the audit run it stored.
  useEffect(() => {
    setDetail(null);
    setAuditRun(null);
    if (!runId) {
      return;
    }
    let cancelled = false;
    (async () => {
      try {
        const next = await getWorkflowRun(runId);
        if (cancelled) {
          return;
        }
        setDetail(next);
        if (next.run.auditRunId) {
          const stored = await loadAuditRun(next.run.auditRunId);
          if (!cancelled) {
            setAuditRun(stored);
          }
        }
      } catch (cause) {
        if (!cancelled) {
          setError(errorMessage(cause));
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [runId]);

  const shown = detail?.graph ?? graph;
  const steps = useMemo(
    () => (detail ? new Map(detail.nodes.map((step) => [step.nodeId, step])) : null),
    [detail],
  );
  const labelOf = (id: string) => shown?.nodes.find((node) => node.id === id)?.label ?? id;
  const node = shown?.nodes.find((item) => item.id === nodeId) ?? null;
  const step = nodeId ? steps?.get(nodeId) ?? null : null;
  const stepFindings = step && auditRun ? findingsOfStep(auditRun.findings, step) : [];
  const selectedRun = runs.find((item) => item.id === runId) ?? detail?.run ?? null;

  const chooseRun = (id: string | null) => {
    setRunId(id);
    setNotice(null);
  };

  const rerun = async () => {
    if (!selectedRun || rerunning) {
      return;
    }
    setRerunning(true);
    setError(null);
    setNotice(null);
    try {
      const result = await rerunWorkflowRun(selectedRun.id);
      await loadRuns(key);
      setRunId(result.workflowRunId ?? null);
      setNotice(
        `Đã chạy lại lần ${formatDateTime(selectedRun.startedAt)} với đúng phiên bản workflow, từ khóa, cặp đối soát và các lô dữ liệu đã dùng: ${formatNumber(result.findings.length)} kết quả, ${formatNumber(result.errorCount)} lỗi. Lần cũ giữ nguyên.`,
      );
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setRerunning(false);
    }
  };

  const currentVersion = shown?.version ?? null;
  const schemaVersion = catalog?.schemaVersion ?? 1;
  const newestVersion = versions[0]?.version ?? null;
  // Version actions apply to the version on screen, not to a run's version.
  const viewed = !detail ? graph : null;

  const diff = useMemo(
    () =>
      compareGraph && graph
        ? diffDefinitions(definitionFromGraph(compareGraph, 1), definitionFromGraph(graph, 1))
        : null,
    [compareGraph, graph],
  );
  const marks = useMemo(() => {
    if (!diff) {
      return null;
    }
    const next = new Map<string, "added" | "changed">();
    diff.added.forEach((id) => next.set(id, "added"));
    diff.changed.forEach((change) => next.set(change.id, "changed"));
    return next;
  }, [diff]);

  const reload = () => setReloadToken((token) => token + 1);

  const startEdit = () => {
    if (!viewed) {
      return;
    }
    setEditing({ definition: definitionFromGraph(viewed, schemaVersion), version: viewed.version.version });
    setNodeId(null);
    setCompareWith(null);
    setNotice(null);
    setError(null);
  };

  const duplicate = async () => {
    if (!viewed || acting) {
      return;
    }
    setActing(true);
    setError(null);
    try {
      const saved = await saveWorkflowDraft(
        key,
        definitionFromGraph(viewed, schemaVersion),
        `Nhân bản từ v${viewed.version.version}`,
      );
      setVersion(saved);
      reload();
      setNotice(`Đã nhân bản v${viewed.version.version} thành bản nháp v${saved}. Bản nháp chưa chạy.`);
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setActing(false);
    }
  };

  const activate = async () => {
    if (!viewed || acting) {
      return;
    }
    setActing(true);
    setError(null);
    try {
      await activateWorkflowVersion(key, viewed.version.version, activationNote.trim() || null);
      setConfirming(false);
      setActivationNote("");
      setVersion(null);
      reload();
      setNotice(
        `Tab Đối soát dùng v${viewed.version.version} từ lần chạy tiếp theo. Các lần đã chạy giữ nguyên và vẫn chạy lại được với phiên bản cũ.`,
      );
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setActing(false);
    }
  };

  if (editing && catalog) {
    return (
      <section className="panel wf-panel" aria-labelledby="wf-edit-title">
        <div className="panel-heading">
          <h2 id="wf-edit-title">Sửa quy trình · bản nháp mới</h2>
          <p className="panel-lede">
            Chỉ đặt được các bước có trong danh mục; mọi thay đổi được lõi kiểm tra ngay. Lưu tạo một
            phiên bản nháp, không đổi bản đang dùng.
          </p>
        </div>
        <WorkflowEditor
          workflowKey={key}
          catalog={catalog}
          initial={editing.definition}
          baseVersion={editing.version}
          onCancel={() => setEditing(null)}
          onSaved={(saved) => {
            setEditing(null);
            setVersion(saved);
            reload();
            setNotice(
              `Đã lưu bản nháp v${saved}. Bản nháp chưa chạy; bấm “Dùng bản này” khi muốn tab Đối soát dùng nó.`,
            );
          }}
        />
      </section>
    );
  }

  return (
    <section className="panel wf-panel" aria-labelledby="wf-title">
      <div className="panel-heading">
        <h2 id="wf-title">Quy trình đối soát</h2>
        <p className="panel-lede">
          Xem các bước của quy trình và từng lần chạy. Chỉ xem: sơ đồ không sửa được ở đây, chạy
          lại không đổi lần cũ.
        </p>
      </div>

      <div className="wf-toolbar">
        <label className="audit-field">
          <span className="aside-label">Quy trình</span>
          <select
            value={key}
            onChange={(event) => {
              setKey(event.target.value);
              setVersion(null);
              chooseRun(null);
              setNodeId(null);
            }}
            disabled={loading}
          >
            {(workflows.length > 0 ? workflows : [{ key: DEFAULT_KEY, name: "…", activeVersion: null }]).map(
              (item) => (
                <option key={item.key} value={item.key}>
                  {item.name}
                </option>
              ),
            )}
          </select>
        </label>
        <label className="audit-field">
          <span className="aside-label">Phiên bản sơ đồ</span>
          <select
            value={version ?? ""}
            onChange={(event) => {
              setVersion(event.target.value ? Number(event.target.value) : null);
              chooseRun(null);
            }}
            disabled={loading || versions.length === 0}
          >
            <option value="">Bản đang dùng</option>
            {versions.map((item) => (
              <option key={item.version} value={item.version}>
                v{item.version} · {versionStatusLabels[item.status]}
                {item.note ? ` · ${item.note}` : ""}
              </option>
            ))}
          </select>
        </label>
        {currentVersion && (
          <dl className="wf-version">
            <div>
              <dt>Đang xem</dt>
              <dd>
                v{currentVersion.version}{" "}
                <Badge tone={versionStatusTone[currentVersion.status]}>
                  {versionStatusLabels[currentVersion.status]}
                </Badge>
                {currentVersion.origin === "BUILTIN" && <Badge tone="muted">Mẫu có sẵn</Badge>}
              </dd>
            </div>
            <div>
              <dt>Mã định nghĩa</dt>
              <dd>
                <code title={currentVersion.sha256}>{shortHash(currentVersion.sha256)}</code>
              </dd>
            </div>
          </dl>
        )}
      </div>

      {viewed && (
        <div className="wf-version-actions">
          <button type="button" className="button button-primary" onClick={startEdit} disabled={!catalog}>
            Sửa thành bản nháp mới
          </button>
          {viewed.version.version !== newestVersion && (
            <button
              type="button"
              className="button button-secondary"
              onClick={() => void duplicate()}
              disabled={acting}
            >
              Nhân bản thành bản nháp
            </button>
          )}
          {viewed.version.status !== "ACTIVE" && (
            <button
              type="button"
              className="button button-secondary"
              onClick={() => setConfirming(true)}
              disabled={acting || confirming}
            >
              Dùng bản này
            </button>
          )}
          <label className="audit-field wf-compare">
            <span className="aside-label">So sánh với</span>
            <select
              value={compareWith ?? ""}
              onChange={(event) => setCompareWith(event.target.value ? Number(event.target.value) : null)}
            >
              <option value="">— Không so sánh —</option>
              {versions
                .filter((item) => item.version !== viewed.version.version)
                .map((item) => (
                  <option key={item.version} value={item.version}>
                    v{item.version} · {versionStatusLabels[item.status]}
                  </option>
                ))}
            </select>
          </label>
        </div>
      )}

      {viewed && confirming && (
        <div className="notice wf-confirm" role="group" aria-labelledby="wf-confirm-title">
          <span className="notice-kicker" id="wf-confirm-title">
            Dùng v{viewed.version.version} cho tab Đối soát?
          </span>
          <span className="notice-body">
            Từ lần bấm “Chạy đối soát” tiếp theo, ứng dụng chạy các bước của v{viewed.version.version}
            {currentVersion && workflows.find((w) => w.key === key)?.activeVersion
              ? ` thay cho v${workflows.find((w) => w.key === key)?.activeVersion}`
              : ""}
            . Lần chạy cũ và kết quả đã xác minh không đổi.
          </span>
          <label className="audit-field">
            <span className="aside-label">Lý do (ghi vào lịch sử)</span>
            <input
              type="text"
              maxLength={300}
              value={activationNote}
              onChange={(event) => setActivationNote(event.target.value)}
            />
          </label>
          <div className="wf-actions">
            <button type="button" className="button button-primary" onClick={() => void activate()} disabled={acting}>
              {acting ? "Đang chuyển…" : "Xác nhận dùng bản này"}
            </button>
            <button type="button" className="button button-secondary" onClick={() => setConfirming(false)}>
              Thôi
            </button>
          </div>
        </div>
      )}

      {diff && compareGraph && viewed && (
        <section className="wf-card wf-diff" aria-labelledby="wf-diff-title">
          <h3 id="wf-diff-title">
            Từ v{compareGraph.version.version} tới v{viewed.version.version}
          </h3>
          {isEmptyDiff(diff) ? (
            <p className="muted">Hai phiên bản giống nhau.</p>
          ) : (
            <ul>
              {diff.nameChanged && (
                <li>
                  Tên: “{compareGraph.name}” → “{viewed.name}”
                </li>
              )}
              {diff.descriptionChanged && <li>Mô tả đổi.</li>}
              {diff.added.map((id) => (
                <li key={`a-${id}`}>
                  <Badge tone="teal">Thêm</Badge> bước <code>{id}</code>
                </li>
              ))}
              {diff.removed.map((id) => (
                <li key={`r-${id}`}>
                  <Badge tone="danger">Bỏ</Badge> bước <code>{id}</code>
                </li>
              ))}
              {diff.changed.map((change) => (
                <li key={`c-${change.id}`}>
                  <Badge tone="amber">Đổi</Badge> bước <code>{change.id}</code>:{" "}
                  {change.fields
                    .map((field) => ({ type: "loại bước", params: "tham số", position: "vị trí" })[field] ?? field)
                    .join(", ")}
                </li>
              ))}
              {diff.edgesAdded.map((edge) => (
                <li key={`ea-${edge.from.node}.${edge.from.port}-${edge.to.node}.${edge.to.port}`}>
                  <Badge tone="teal">Nối</Badge>{" "}
                  <code>
                    {edge.from.node}.{edge.from.port} → {edge.to.node}.{edge.to.port}
                  </code>
                </li>
              ))}
              {diff.edgesRemoved.map((edge) => (
                <li key={`er-${edge.from.node}.${edge.from.port}-${edge.to.node}.${edge.to.port}`}>
                  <Badge tone="danger">Gỡ nối</Badge>{" "}
                  <code>
                    {edge.from.node}.{edge.from.port} → {edge.to.node}.{edge.to.port}
                  </code>
                </li>
              ))}
            </ul>
          )}
        </section>
      )}

      {error && (
        <div className="notice notice-error" role="alert">
          <span className="notice-kicker">Không đọc được quy trình</span>
          <span className="notice-body">{error}</span>
        </div>
      )}
      {notice && (
        <div className="notice notice-success" role="status">
          <span className="notice-kicker">Đã chạy lại</span>
          <span className="notice-body">{notice}</span>
        </div>
      )}

      <div className="wf-layout">
        <div className="wf-main">
          {detail && (
            <p className="wf-caption">
              Lần chạy ngày bán {formatDate(detail.run.businessDate)} lúc{" "}
              {formatDateTime(detail.run.startedAt)} dùng sơ đồ v{detail.graph.version.version}
              {detail.graph.version.status !== "ACTIVE" &&
                ` (nay ${versionStatusLabels[detail.graph.version.status].toLowerCase()})`}
              . Bấm một bước để xem chi tiết.
            </p>
          )}
          {shown ? (
            <WorkflowDiagram
              graph={shown}
              steps={steps}
              selected={nodeId}
              onSelect={setNodeId}
              marks={detail ? null : marks}
            />
          ) : (
            <p className="muted">{loading ? "Đang mở sơ đồ…" : "Chưa có sơ đồ."}</p>
          )}
          {shown?.description && <p className="wf-description">{shown.description}</p>}

          {detail && (
            <div className="table-frame wf-steps-frame">
              <table className="wf-steps">
                <caption className="sr-only">Các bước của lần chạy theo thứ tự chạy</caption>
                <thead>
                  <tr>
                    <th scope="col">#</th>
                    <th scope="col">Bước</th>
                    <th scope="col">Trạng thái</th>
                    <th scope="col" className="numeric">
                      Vào
                    </th>
                    <th scope="col" className="numeric">
                      Ra
                    </th>
                    <th scope="col" className="numeric">
                      Thời gian
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {detail.nodes.map((item) => (
                    <tr key={item.seq} className={item.nodeId === nodeId ? "is-selected" : undefined}>
                      <td className="numeric">{item.seq + 1}</td>
                      <td>
                        <button
                          type="button"
                          className="link-button"
                          onClick={() => setNodeId(item.nodeId)}
                          aria-pressed={item.nodeId === nodeId}
                        >
                          {labelOf(item.nodeId)}
                        </button>
                        <code className="wf-node-id">{item.nodeId}</code>
                      </td>
                      <td>
                        <Badge tone={nodeStatusTone[item.status]}>{nodeStatusLabels[item.status]}</Badge>
                      </td>
                      <td className="numeric">{formatNumber(item.recordsIn)}</td>
                      <td className="numeric">{formatNumber(item.recordsOut)}</td>
                      <td className="numeric">{formatDuration(item.durationMs)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>

        <aside className="wf-side">
          <section className="wf-card" aria-labelledby="wf-runs-title">
            <h3 id="wf-runs-title">Lần chạy ({formatNumber(runs.length)})</h3>
            {runs.length === 0 ? (
              <p className="muted">
                Chưa có lần chạy nào. Chạy đối soát ở tab Đối soát, lần chạy sẽ hiện ở đây.
              </p>
            ) : (
              <ul className="wf-runs">
                <li>
                  <button
                    type="button"
                    className={`wf-run${runId === null ? " is-active" : ""}`}
                    aria-pressed={runId === null}
                    onClick={() => chooseRun(null)}
                  >
                    <span className="wf-run-date">Chỉ xem sơ đồ</span>
                  </button>
                </li>
                {runs.map((item) => (
                  <li key={item.id}>
                    <button
                      type="button"
                      className={`wf-run${runId === item.id ? " is-active" : ""}`}
                      aria-pressed={runId === item.id}
                      onClick={() => chooseRun(item.id)}
                    >
                      <span className="wf-run-date">
                        Ngày {formatDate(item.businessDate)}
                        <Badge tone={runStatusTone[item.status]}>{runStatusLabels[item.status]}</Badge>
                      </span>
                      <span className="wf-run-meta">
                        {formatDateTime(item.startedAt)} · v{item.version} · {triggerLabel(item.trigger)}
                      </span>
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </section>

          {selectedRun && (
            <section className="wf-card" aria-labelledby="wf-run-title">
              <h3 id="wf-run-title">Lần chạy đang xem</h3>
              <dl className="wf-facts">
                <div>
                  <dt>Kết quả</dt>
                  <dd>
                    <Badge tone={runStatusTone[selectedRun.status]}>
                      {runStatusLabels[selectedRun.status]}
                    </Badge>
                  </dd>
                </div>
                <div>
                  <dt>Kích hoạt</dt>
                  <dd>
                    {triggerLabel(selectedRun.trigger)}
                    {selectedRun.rerunOf && (
                      <>
                        {" "}
                        của{" "}
                        <button
                          type="button"
                          className="link-button"
                          onClick={() => chooseRun(selectedRun.rerunOf)}
                        >
                          {(() => {
                            const original = runs.find((item) => item.id === selectedRun.rerunOf);
                            return original ? formatDateTime(original.startedAt) : "lần gốc";
                          })()}
                        </button>
                      </>
                    )}
                  </dd>
                </div>
                {detail?.inputs && (
                  <>
                    <div>
                      <dt>Đã ghim</dt>
                      <dd>
                        từ khóa SALE v{detail.inputs.keywordVersion ?? "—"} · cặp đối soát v
                        {detail.inputs.reconcileProfileVersion ?? "—"}
                      </dd>
                    </div>
                    {detail.inputs.sources.map((source) => (
                      <div key={`${source.fileType}-${source.sha256}`}>
                        <dt>{sourceLabels[source.fileType] ?? source.fileType}</dt>
                        <dd>
                          {source.fileName}
                          <br />
                          <code title={source.sha256}>SHA-256 {shortHash(source.sha256)}</code>
                          {source.profileVersion !== null && ` · cấu hình cột v${source.profileVersion}`}
                        </dd>
                      </div>
                    ))}
                  </>
                )}
              </dl>
              <div className="wf-actions">
                <button
                  type="button"
                  className="button button-primary"
                  onClick={() => void rerun()}
                  disabled={!selectedRun.rerunnable || rerunning}
                  title={
                    selectedRun.rerunnable
                      ? "Chạy lại với đúng những gì lần này đã dùng"
                      : "Lần chạy này được ghi trước khi lưu đầu vào nên không chạy lại được"
                  }
                >
                  {rerunning ? (
                    <>
                      <span className="spinner" aria-hidden="true" />
                      Đang chạy lại…
                    </>
                  ) : (
                    "Chạy lại"
                  )}
                </button>
                {selectedRun.auditRunId && (
                  <button
                    type="button"
                    className="button button-secondary"
                    onClick={() => selectedRun.auditRunId && onOpenAuditRun(selectedRun.auditRunId)}
                  >
                    Mở trong tab Đối soát
                  </button>
                )}
              </div>
              {!selectedRun.rerunnable && (
                <p className="muted wf-hint">
                  Lần chạy này được ghi trước khi ứng dụng lưu đầu vào nên không chạy lại được.
                </p>
              )}
            </section>
          )}

          <section className="wf-card" aria-labelledby="wf-node-title" aria-live="polite">
            <h3 id="wf-node-title">{node ? node.label : "Chi tiết bước"}</h3>
            {!node ? (
              <p className="muted">Bấm một bước trên sơ đồ để xem.</p>
            ) : (
              <>
                <p className="wf-node-kind">
                  <code>{node.kind}</code> · <code>{node.id}</code>
                </p>
                {node.description && <p>{node.description}</p>}
                {Object.keys(node.params).length > 0 && (
                  <dl className="wf-facts">
                    {Object.entries(node.params).map(([name, value]) => (
                      <div key={name}>
                        <dt>{name}</dt>
                        <dd>
                          <code>{typeof value === "string" ? value : JSON.stringify(value)}</code>
                        </dd>
                      </div>
                    ))}
                  </dl>
                )}

                {detail && !step && (
                  <p className="muted">Bước này không có trong nhật ký của lần chạy.</p>
                )}
                {step && (
                  <dl className="wf-facts">
                    <div>
                      <dt>Trạng thái</dt>
                      <dd>
                        <Badge tone={nodeStatusTone[step.status]}>{nodeStatusLabels[step.status]}</Badge>
                      </dd>
                    </div>
                    {skipText(step, labelOf) && (
                      <div>
                        <dt>Vì sao</dt>
                        <dd>{skipText(step, labelOf)}</dd>
                      </div>
                    )}
                    {step.errorCode && (
                      <div>
                        <dt>Mã</dt>
                        <dd>
                          <code>{step.errorCode}</code>
                          {stepCodeText(step.errorCode) && ` · ${stepCodeText(step.errorCode)}`}
                        </dd>
                      </div>
                    )}
                    <div>
                      <dt>Bản ghi</dt>
                      <dd>
                        vào {formatNumber(step.recordsIn)} · ra {formatNumber(step.recordsOut)}
                      </dd>
                    </div>
                    <div>
                      <dt>Thời gian</dt>
                      <dd>{formatDuration(step.durationMs)}</dd>
                    </div>
                    {step.missingInputs.length > 0 && (
                      <div>
                        <dt>Không nhận được</dt>
                        <dd>{step.missingInputs.map(labelOf).join(", ")}</dd>
                      </div>
                    )}
                  </dl>
                )}

                {step && step.ruleCodes.length > 0 && (
                  <div className="wf-findings">
                    <h4>
                      Kết quả của bước ({step.ruleCodes.join(", ")}):{" "}
                      {auditRun ? formatNumber(stepFindings.length) : "…"}
                    </h4>
                    {step.status !== "SUCCEEDED" ? (
                      <p className="muted">Bước không chạy nên không có kết quả.</p>
                    ) : !detail?.run.auditRunId ? (
                      <p className="muted">Lần chạy này không lưu được lần đối soát.</p>
                    ) : stepFindings.length === 0 && auditRun ? (
                      <p className="muted">Không có chênh lệch cần kiểm tra ở bước này.</p>
                    ) : (
                      <ul>
                        {stepFindings.slice(0, 50).map((finding) => (
                          <li key={finding.id}>
                            <Badge tone={severityTone(finding.severity)}>
                              {severityLabels[finding.severity]}
                            </Badge>{" "}
                            <code>{finding.ruleCode}</code> {finding.invoiceCode ?? ""} ·{" "}
                            {ruleLabel(finding.ruleCode, finding.title)}
                          </li>
                        ))}
                      </ul>
                    )}
                    {stepFindings.length > 50 && (
                      <p className="muted">
                        Còn {formatNumber(stepFindings.length - 50)} kết quả; mở trong tab Đối soát để
                        xem hết và xác minh.
                      </p>
                    )}
                  </div>
                )}
              </>
            )}
          </section>
        </aside>
      </div>
    </section>
  );
}
