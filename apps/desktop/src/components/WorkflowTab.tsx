import { ArrowLeft, Play, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import {
  archiveWorkflow,
  createWorkflow,
  errorMessage,
  getWorkflowCatalog,
  getWorkflowGraph,
  getWorkflowRun,
  listWorkflowRuns,
  listWorkflowVersions,
  listWorkflows,
  renameWorkflow,
  restoreWorkflow,
  loadAuditRun,
  rerunWorkflowRun,
  getVersionDraft,
} from "../api";
import { RunResultTables } from "./ResultTable";
import { RunFindings } from "./RunFindings";
import { RunWorkflowModal } from "./RunWorkflowModal";
import { diffLines, paramValueText } from "../lib/plainWorkflow";
import type { Side } from "../lib/plainWorkflow";
import { definitionFromGraph, diffDefinitions, isEmptyDiff } from "../lib/workflowEditor";
import type { DefEdge, Definition } from "../lib/workflowEditor";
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
import { WorkflowMenu } from "./WorkflowMenu";
import { TechnicalToggle, useTechnicalView } from "./TechnicalToggle";
import { WorkflowDiagram } from "./WorkflowDiagram";
import { WorkflowEditor } from "./WorkflowEditor";
import { Select } from "./Select";
import { Button } from "./ui/button";
import { Popover, PopoverClose, PopoverContent, PopoverTrigger } from "./ui/popover";

/** How long a success notice stays (owner, 05/12/2026). */
const NOTICE_MS = 3000;

const sourceLabels: Record<string, string> = {
  DAILY_SUMMARY: "Báo cáo cuối ngày",
  INVOICE_DETAIL: "Chi tiết hóa đơn",
};

/** Names of one version for the comparison, from its diagram. */
function sideOf(graph: WorkflowGraph): Side {
  const same = (edge: DefEdge) => (item: WorkflowGraph["edges"][number]) =>
    item.fromNode === edge.from.node &&
    item.fromPort === edge.from.port &&
    item.toNode === edge.to.node &&
    item.toPort === edge.to.port;
  return {
    name: graph.name,
    stepName: (id) => graph.nodes.find((node) => node.id === id)?.label ?? id,
    dataOf: (edge) => graph.edges.find(same(edge))?.dataLabel || null,
  };
}

/**
 * Workflow tab (WF-030, WF-031): the steps of a workflow as a read-only
 * diagram, the run log, each step of one run, and running a past run again
 * with exactly what it used (WF-021). Nothing here edits a workflow.
 */
interface WorkflowTabProps {
  /** Back to the workflow list (chủ dự án 09/12/2026). */
  onBack?: () => void;
  /** WF-166: the workflow opened from the list; empty = the first one listed. */
  initialKey?: string;
  /** WF-166: a run opened from the list's run dialog. */
  initialRunId?: string | null;
  /** WF-166: "Quy trình mới" on the list opens straight on the name field. */
  startCreating?: boolean;
}

export function WorkflowTab({ onBack, initialKey = "", initialRunId = null, startCreating = false }: WorkflowTabProps = {}) {
  const [workflows, setWorkflows] = useState<WorkflowSummary[]>([]);
  // Empty until the list says which workflow opens first (WF-096: there may be none).
  const [key, setKey] = useState(initialKey);
  const [versions, setVersions] = useState<WorkflowVersion[]>([]);
  const [version, setVersion] = useState<number | null>(null);
  const [graph, setGraph] = useState<WorkflowGraph | null>(null);
  const [runs, setRuns] = useState<WorkflowRun[]>([]);
  const [runId, setRunId] = useState<string | null>(initialRunId);
  const [detail, setDetail] = useState<WorkflowRunDetail | null>(null);
  const [auditRun, setAuditRun] = useState<AuditRun | null>(null);
  const [nodeId, setNodeId] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [rerunning, setRerunning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<{ title: string; text: string } | null>(null);
  // Editing (WF-040) and comparing versions (WF-041).
  const [reloadToken, setReloadToken] = useState(0);
  const [catalog, setCatalog] = useState<WorkflowCatalog | null>(null);
  // `isNew`: a new workflow not stored yet; the first save creates it (WF-096).
  // CR-007: `saved` is the version itself; `definition` may be its draft.
  const [editing, setEditing] = useState<{
    definition: Definition;
    saved: Definition;
    version: number;
    isNew?: boolean;
    draftSavedAt: string | null;
    newVersion?: boolean;
  } | null>(null);
  const [viewedDraft, setViewedDraft] = useState(false);
  // WF-078: the run dialog of the viewed version.
  const [runOpen, setRunOpen] = useState(false);
  const [acting, setActing] = useState(false);
  const [compareWith, setCompareWith] = useState<number | null>(null);
  const [compareGraph, setCompareGraph] = useState<WorkflowGraph | null>(null);
  // WF-086: a new workflow, empty or cloned from the version on screen.
  const [newMenuOpen, setNewMenuOpen] = useState(false);
  const [naming, setNaming] = useState<"new" | "clone" | "rename" | null>(startCreating ? "new" : null);
  // WF-086: archived workflows are listed only on request.
  const [showArchived, setShowArchived] = useState(false);
  const [newName, setNewName] = useState("");
  const newMenu = useRef<HTMLDivElement>(null);
  const nameInput = useRef<HTMLInputElement>(null);
  const technical = useTechnicalView();
  // Runs as a badge over the canvas (WF-045); its list opens as a popover.
  const [runsOpen, setRunsOpen] = useState(false);

  // A success notice is a short confirmation: it closes by itself (WF-045).
  useEffect(() => {
    if (!notice) {
      return;
    }
    const timer = window.setTimeout(() => setNotice(null), NOTICE_MS);
    return () => window.clearTimeout(timer);
  }, [notice]);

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
        const nextWorkflows = await listWorkflows();
        if (!key) {
          if (!cancelled) {
            setWorkflows(nextWorkflows);
            const first = nextWorkflows.find((item) => !item.archived);
            if (first) {
              setKey(first.key);
            }
          }
          return;
        }
        const [nextVersions] = await Promise.all([listWorkflowVersions(key), loadRuns(key)]);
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

  // CR-005: no version in use; the newest version opens first.
  useEffect(() => {
    if (version === null && !loading && versions.length > 0) {
      setVersion(versions[0].version);
    }
  }, [version, loading, versions]);

  // The diagram of the chosen version.
  useEffect(() => {
    if (version === null) {
      return;
    }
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
  // WF-107 (CR-009 §3): a run is shown on its own page, without the workflow toolbar.
  const runView = runId !== null;
  const current = workflows.find((item) => item.key === key) ?? null;
  const workflowName = current?.name ?? key;
  // WF-086: archived ones only on request; the one on screen stays listed.
  const listed = workflows.filter((item) => showArchived || !item.archived || item.key === key);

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
      setNotice({
        title: "Đã chạy lại",
        text: `Đã chạy lại lần ${formatDateTime(selectedRun.startedAt)} với đúng phiên bản workflow, từ khóa, cặp đối soát và các lô dữ liệu đã dùng: ${formatNumber(result.findings.length)} kết quả, ${formatNumber(result.errorCount)} lỗi. Lần cũ giữ nguyên.`,
      });
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setRerunning(false);
    }
  };

  const currentVersion = shown?.version ?? null;
  const schemaVersion = catalog?.schemaVersion ?? 1;
  // Version actions apply to the version on screen, not to a run's version.
  const viewed = !detail ? graph : null;
  // CR-005: a version with a step no longer in the catalog stays viewable only (its old runs too).
  const removedStep =
    viewed && catalog ? viewed.nodes.some((node) => !catalog.nodes.some((spec) => spec.kind === node.kind)) : false;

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

  const paramLabelOf = (kind: string, name: string) =>
    catalog?.nodes.find((spec) => spec.kind === kind)?.params.find((param) => param.name === name)?.label;

  const reload = () => setReloadToken((token) => token + 1);

  const openEditor = (next: NonNullable<typeof editing>) => {
    setEditing(next);
    setNodeId(null);
    setCompareWith(null);
    setNotice(null);
    setError(null);
  };

  // CR-007: Sửa opens the draft of the version when there is one.
  const startEdit = async () => {
    if (!viewed || acting) {
      return;
    }
    const saved = definitionFromGraph(viewed, schemaVersion);
    setActing(true);
    try {
      const draft = await getVersionDraft(key, viewed.version.version);
      openEditor({
        definition: draft ? (draft.definition as Definition) : saved,
        saved,
        version: viewed.version.version,
        draftSavedAt: draft?.updatedAt ?? null,
      });
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setActing(false);
    }
  };

  // CR-007: a copy of the version on screen, opened in the editor; nothing is stored until saved.
  const startNewVersion = () => {
    if (!viewed) {
      return;
    }
    const saved = definitionFromGraph(viewed, schemaVersion);
    // A copy of the newest version needs a change; an older one may become newest again as it is.
    openEditor({ definition: saved, saved, version: viewed.version.version, draftSavedAt: null, newVersion: true });
  };

  // Whether the version on screen has a draft (CR-007).
  useEffect(() => {
    setViewedDraft(false);
    if (!key || version === null || editing) {
      return;
    }
    let cancelled = false;
    getVersionDraft(key, version)
      .then((draft) => {
        if (!cancelled) {
          setViewedDraft(draft !== null);
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [key, version, editing, reloadToken]);

  useEffect(() => {
    if (!newMenuOpen) {
      return;
    }
    const outside = (event: MouseEvent) => {
      if (!newMenu.current?.contains(event.target as Node)) {
        setNewMenuOpen(false);
      }
    };
    document.addEventListener("mousedown", outside);
    return () => document.removeEventListener("mousedown", outside);
  }, [newMenuOpen]);

  // WF-107: Esc leaves the run view; an open run list, step drawer or dialog closes first.
  useEffect(() => {
    if (runId === null) {
      return;
    }
    const onKey = (event: KeyboardEvent) => {
      if (
        event.key !== "Escape" ||
        event.defaultPrevented ||
        runsOpen ||
        nodeId !== null ||
        document.querySelector('[aria-modal="true"]')
      ) {
        return;
      }
      setRunId(null);
      setNotice(null);
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [runId, runsOpen, nodeId]);

  useEffect(() => {
    if (naming) {
      nameInput.current?.focus();
    }
  }, [naming]);

  const startNaming = (mode: "new" | "clone" | "rename") => {
    setNewMenuOpen(false);
    setNaming(mode);
    setNewName(mode === "clone" && viewed ? `${viewed.name} (bản sao)` : mode === "rename" ? workflowName : "");
    setError(null);
    setNotice(null);
  };

  /** Opens another workflow at its default version. */
  const switchTo = (workflowKey: string) => {
    // Versions of the old workflow must not pick the new one's version.
    setLoading(true);
    setGraph(null);
    setKey(workflowKey);
    setVersion(null);
    chooseRun(null);
    setNodeId(null);
  };

  const openWorkflow = (workflowKey: string, workflowVersion: number) => {
    setLoading(true);
    setGraph(null);
    setKey(workflowKey);
    setVersion(workflowVersion);
    chooseRun(null);
    setNodeId(null);
    setCompareWith(null);
    reload();
  };

  const create = async () => {
    if (!naming || acting) {
      return;
    }
    const name = newName.trim();
    if (naming === "rename") {
      setActing(true);
      setError(null);
      try {
        await renameWorkflow(key, name);
        setNaming(null);
        setWorkflows(await listWorkflows());
        setNotice({ title: "Đã đổi tên", text: `Quy trình nay tên “${name}”. Phiên bản và lần chạy cũ không đổi.` });
      } catch (cause) {
        setError(errorMessage(cause));
      } finally {
        setActing(false);
      }
      return;
    }
    const definition: Definition =
      naming === "clone" && viewed
        ? { ...definitionFromGraph(viewed, schemaVersion), name }
        : {
            schema_version: schemaVersion,
            name,
            nodes: [{ id: "start", type: "trigger.manual", params: {}, position: { x: 40, y: 120 } }],
            edges: [],
          };
    if (naming === "new") {
      // WF-096: nothing is stored until the editor's first save; Hủy leaves nothing behind.
      setNaming(null);
      setNodeId(null);
      setCompareWith(null);
      setEditing({ definition, saved: definition, version: 0, isNew: true, draftSavedAt: null });
      return;
    }
    setActing(true);
    setError(null);
    try {
      const created = await createWorkflow(name, definition, viewed ? { key, version: viewed.version.version } : undefined);
      setNaming(null);
      openWorkflow(created, 1);
      setNotice({
        title: "Đã nhân bản thành quy trình mới",
        text: `Đã tạo quy trình “${name}” (v1) từ v${viewed?.version.version}. Quy trình gốc không đổi.`,
      });
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setActing(false);
    }
  };

  /** "Lưu trữ" / "Hiện lại" the workflow on screen (WF-086). */
  const setArchived = async (archive: boolean) => {
    setActing(true);
    setError(null);
    try {
      await (archive ? archiveWorkflow(key) : restoreWorkflow(key));
      const next = await listWorkflows();
      setWorkflows(next);
      if (archive && !showArchived) {
        switchTo(next.find((item) => !item.archived)?.key ?? "");
        if (!next.some((item) => !item.archived)) {
          setVersions([]);
          setLoading(false);
        }
      }
      setNotice(
        archive
          ? { title: "Đã lưu trữ", text: `“${workflowName}” đã ẩn khỏi danh sách. Lần chạy cũ vẫn mở được; bật “Hiện quy trình đã lưu trữ” để hiện lại.` }
          : { title: "Đã hiện lại", text: `“${workflowName}” đã trở lại danh sách.` },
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
          <h2 id="wf-edit-title">
            {editing.isNew
              ? `Quy trình mới · ${editing.definition.name}`
              : editing.newVersion
                ? `Phiên bản mới · sao chép từ v${editing.version}`
                : `Sửa quy trình · v${editing.version}`}
          </h2>
          <p className="panel-lede">
            Chỉ đặt được các bước có trong danh mục; mọi thay đổi được lõi kiểm tra ngay.{" "}
            {editing.isNew
              ? "Quy trình chỉ được tạo khi bấm Lưu; bấm Hủy thì không còn gì."
              : "Lưu nháp giữ bản đang sửa; Lưu thành phiên bản tạo phiên bản mới, các phiên bản cũ giữ nguyên."}
          </p>
        </div>
        <WorkflowEditor
          workflowKey={editing.isNew ? null : key}
          catalog={catalog}
          initial={editing.definition}
          saved={editing.saved}
          baseVersion={editing.version}
          draftSavedAt={editing.draftSavedAt}
          allowUnchanged={editing.newVersion && editing.version !== versions[0]?.version}
          technical={technical}
          onCancel={() => setEditing(null)}
          onSaved={(saved, savedKey) => {
            const isNew = editing.isNew;
            setEditing(null);
            if (savedKey !== key) {
              openWorkflow(savedKey, saved);
            } else {
              setVersion(saved);
              reload();
            }
            setNotice({
              title: isNew ? "Đã tạo quy trình" : "Đã lưu",
              text: `Đã lưu phiên bản v${saved}. Bấm Chạy… để chạy và lưu kết quả.`,
            });
          }}
        />
      </section>
    );
  }

  return (
    <section className="panel wf-panel wf-detail" aria-label={workflowName || "Quy trình"}>
      {runView ? (
        <div className="wf-run-head">
          <Button variant="secondary" onClick={() => chooseRun(null)}>
            ← Quay lại sơ đồ
          </Button>
          <div className="wf-run-head-title">
            <h2 id="wf-title">{workflowName}</h2>
            <p className="wf-run-head-meta">
              v{detail?.graph.version.version ?? selectedRun?.version ?? "…"}
              {selectedRun && (
                <>
                  {" "}
                  · Ngày bán {formatDate(selectedRun.businessDate)} · chạy lúc {formatDateTime(selectedRun.startedAt)}{" "}
                  <Badge tone={runStatusTone[selectedRun.status]}>{runStatusLabels[selectedRun.status]}</Badge>
                </>
              )}
            </p>
          </div>
          <span className="wf-tools-gap" />
          <TechnicalToggle allowed={technical.allowed} on={technical.on} onChange={technical.setOn} />
        </div>
      ) : (
        <>
          {/* Chủ dự án 09/12/2026: one compact bar on top of the canvas; back to the list first. */}
          <div className="wf-detail-bar">
            {onBack && (
              <Button
                variant="secondary"
                className="wf-back"
                onClick={onBack}
                aria-label="Về danh sách quy trình"
                title="Về danh sách quy trình"
              >
                <ArrowLeft size={16} aria-hidden />
              </Button>
            )}
            <div className="wf-bar-group" role="group" aria-label="Quản lý quy trình">
              <label className="audit-field">
                <span className="aside-label">Quy trình</span>
                <Select
                  value={key}
                  onChange={(event) => switchTo(event.target.value)}
                  disabled={loading}
                >
                  {(listed.length > 0 ? listed : [{ key: "", name: loading ? "…" : "Chưa có quy trình", archived: false }]).map(
                    (item) => (
                      <option key={item.key} value={item.key}>
                        {item.archived ? `${item.name} (đã lưu trữ)` : item.name}
                      </option>
                    ),
                  )}
                </Select>
              </label>
              <WorkflowMenu
                disabled={!current || loading || acting}
                archived={current?.archived ?? false}
                onRename={() => startNaming("rename")}
                onArchive={() => void setArchived(true)}
                onRestore={() => void setArchived(false)}
              />
              <div
                ref={newMenu}
                className="wf-new-menu"
                onKeyDown={(event) => {
                  if (event.key === "Escape" && newMenuOpen) {
                    event.preventDefault();
                    setNewMenuOpen(false);
                  }
                }}
              >
                <Button
                  variant="secondary"
                  aria-haspopup="menu"
                  aria-expanded={newMenuOpen}
                  onClick={() => setNewMenuOpen((open) => !open)}
                  disabled={loading || acting}
                >
                  Quy trình mới ▾
                </Button>
                {newMenuOpen && (
                  <div className="wf-new-menu-list" role="menu">
                    <button type="button" role="menuitem" onClick={() => startNaming("new")}>
                      Tạo quy trình mới…
                      <span className="finding-sub">Sơ đồ trống, chỉ có bước “Bấm chạy”.</span>
                    </button>
                    <button type="button" role="menuitem" disabled={!viewed} onClick={() => startNaming("clone")}>
                      Nhân bản thành quy trình mới…
                      <span className="finding-sub">
                        {viewed ? `Sao chép v${viewed.version.version} của quy trình đang xem.` : "Mở một phiên bản trước."}
                      </span>
                    </button>
                  </div>
                )}
            </div>
              {workflows.some((item) => item.archived) && (
                <label className="flex items-center gap-1.5 self-end pb-2 text-[13px] text-ink-soft">
                  <input type="checkbox" checked={showArchived} onChange={(event) => setShowArchived(event.target.checked)} />
                  Hiện quy trình đã lưu trữ
                </label>
              )}
            </div>
            <div className="wf-bar-group" role="group" aria-label="Phiên bản và thao tác">
              <label className="audit-field">
                <span className="aside-label">Phiên bản sơ đồ</span>
                <Select
                  value={version ?? ""}
                  onChange={(event) => {
                    setVersion(event.target.value ? Number(event.target.value) : null);
                    chooseRun(null);
                  }}
                  disabled={loading || versions.length === 0}
                >
                  {versions.map((item) => (
                    <option key={item.version} value={item.version}>
                      v{item.version}
                      {item.note ? ` · ${item.note}` : ""}
                    </option>
                  ))}
                </Select>
              </label>
              {currentVersion && technical.on && (
                <code title={currentVersion.sha256}>
                  {shortHash(currentVersion.sha256)}
                </code>
              )}
              {viewedDraft && !detail && (
                <Badge tone="warn">
                  Có bản nháp
                </Badge>
              )}
              <Button
                variant="secondary"
                onClick={() => void startEdit()}
                disabled={!viewed || !catalog || removedStep || acting}
              >
                Sửa
              </Button>
              <Button
                variant="secondary"
                onClick={startNewVersion}
                disabled={!viewed || !catalog || removedStep}
              >
                Tạo phiên bản mới
              </Button>
            </div>
            <span className="wf-tools-gap" />
            <TechnicalToggle allowed={technical.allowed} on={technical.on} onChange={technical.setOn} />
            {viewed && (
              <Button variant="primary" onClick={() => setRunOpen(true)} disabled={removedStep}>
                <Play size={15} aria-hidden />
                Chạy v{viewed.version.version}…
              </Button>
            )}
          </div>
        </>
      )}

      {naming && !runView && (
        <form
          className="wf-confirm wf-new-name"
          onSubmit={(event) => {
            event.preventDefault();
            void create();
          }}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              event.preventDefault();
              setNaming(null);
            }
          }}
        >
          <label className="audit-field wf-grow">
            <span className="aside-label">
              {naming === "new"
                ? "Tên quy trình mới"
                : naming === "rename"
                  ? "Tên mới của quy trình"
                  : `Tên quy trình mới, sao chép từ v${viewed?.version.version ?? ""}`}
            </span>
            <input
              ref={nameInput}
              type="text"
              value={newName}
              maxLength={80}
              placeholder="Ví dụ: Đối soát trả hàng"
              onChange={(event) => setNewName(event.target.value)}
            />
          </label>
          <Button
            type="submit"
            variant="primary"
            disabled={!newName.trim() || acting || (naming === "rename" && newName.trim() === workflowName)}
          >
            {acting ? "Đang lưu…" : naming === "new" ? "Tạo và mở sơ đồ" : naming === "rename" ? "Đổi tên" : "Nhân bản"}
          </Button>
          <Button variant="secondary" onClick={() => setNaming(null)}>
            Hủy
          </Button>
        </form>
      )}

      {viewed && runOpen && (
        <RunWorkflowModal
          workflowKey={key}
          version={viewed.version.version}
          nodes={viewed.nodes}
          onClose={() => setRunOpen(false)}
          onOpenRun={(id) => {
            setRunOpen(false);
            void loadRuns(key).then(() => chooseRun(id));
          }}
        />
      )}

      {diff && compareGraph && viewed && technical.on && !runView && (
        <section className="wf-card wf-diff" aria-labelledby="wf-diff-title">
          <h3 id="wf-diff-title">
            Từ v{compareGraph.version.version} tới v{viewed.version.version}
          </h3>
          {isEmptyDiff(diff) ? (
            <p className="muted">Hai phiên bản giống nhau.</p>
          ) : (
            <ul>
              {diffLines(diff, sideOf(compareGraph), sideOf(viewed)).map((line) => (
                <li key={line.key}>
                  <Badge tone={line.tone}>{line.tag}</Badge> {line.text}
                  {technical.on && line.code && (
                    <>
                      {" "}
                      <code className="wf-diff-code">{line.code}</code>
                    </>
                  )}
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
          <span className="notice-kicker">{notice.title}</span>
          <span className="notice-body">{notice.text}</span>
        </div>
      )}

      <div className="wf-view">
        <div className="wf-main">
          {viewed && !runView && (removedStep || technical.on) && (
            <div className="wf-stage-bar">
              {removedStep && (
                <span className="finding-sub">
                  Phiên bản này có bước không còn trong danh mục: chỉ xem được sơ đồ và các lần chạy cũ.
                </span>
              )}
              {technical.on && (
                <label className="audit-field wf-compare">
                  <span className="aside-label">So sánh với</span>
                  <Select
                    value={compareWith ?? ""}
                    onChange={(event) => setCompareWith(event.target.value ? Number(event.target.value) : null)}
                  >
                    <option value="">— Không so sánh —</option>
                    {versions
                      .filter((item) => item.version !== viewed.version.version)
                      .map((item) => (
                        <option key={item.version} value={item.version}>
                          v{item.version}
                        </option>
                      ))}
                  </Select>
                </label>
              )}
            </div>
          )}
          {detail && (
            <p className="wf-caption">
              Lần chạy ngày bán {formatDate(detail.run.businessDate)} lúc{" "}
              {formatDateTime(detail.run.startedAt)} dùng sơ đồ v{detail.graph.version.version}
              . Bấm một bước để xem chi tiết.
            </p>
          )}
          <div
            className="wf-stage wf-view-stage"
            onKeyDown={(event) => {
              // preventDefault: this Esc closed something, so it must not also leave the run page.
              if (event.key === "Escape" && runsOpen) {
                event.preventDefault();
              } else if (event.key === "Escape" && nodeId !== null) {
                event.preventDefault();
                setNodeId(null);
              }
            }}
          >
            {shown ? (
              <WorkflowDiagram
                graph={shown}
                steps={steps}
                selected={nodeId}
                onSelect={setNodeId}
                marks={detail ? null : marks}
                technical={technical.on}
              />
            ) : (
              <p className="muted">{loading ? "Đang mở sơ đồ…" : "Chưa có sơ đồ."}</p>
            )}
            <div className="wf-runs-anchor">
              <Popover open={runsOpen} onOpenChange={setRunsOpen}>
                <PopoverTrigger className={`wf-runs-badge${runsOpen ? " is-open" : ""}`}>
                  {runs.length > 0 && <span className="wf-runs-count">{formatNumber(runs.length)}</span>}
                  {runs.length === 0 ? "Chưa có lần chạy" : "Lần chạy"}
                  {selectedRun && (
                    <>
                      <span className="wf-runs-sep" aria-hidden="true">·</span>
                      Đang xem ngày {formatDate(selectedRun.businessDate)}
                      <Badge tone={runStatusTone[selectedRun.status]}>{runStatusLabels[selectedRun.status]}</Badge>
                    </>
                  )}
                  <span className="wf-runs-caret" aria-hidden="true">{runsOpen ? "▴" : "▾"}</span>
                </PopoverTrigger>
                <PopoverContent className="wf-popover w-[min(380px,calc(100vw-48px))]" aria-labelledby="wf-runs-title">
                  <PopoverClose className="wf-close" aria-label="Đóng danh sách lần chạy">
                    <X size={16} aria-hidden />
                  </PopoverClose>
                  <section className="wf-pop-section" aria-labelledby="wf-runs-title">
                    <h3 id="wf-runs-title">Lần chạy ({formatNumber(runs.length)})</h3>
                    {runs.length === 0 ? (
                      <p className="muted">
                        Chưa có lần chạy nào. Bấm “Chạy” trên phiên bản đang xem, lần chạy sẽ hiện ở đây.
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
                    <section className="wf-pop-section" aria-labelledby="wf-run-title">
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
                                  {technical.on && <code title={source.sha256}>SHA-256 {shortHash(source.sha256)}</code>}
                                  {source.profileVersion !== null && ` · cấu hình cột v${source.profileVersion}`}
                                </dd>
                              </div>
                            ))}
                          </>
                        )}
                      </dl>
                      <div className="wf-actions">
                        <Button
                          variant="primary"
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
                        </Button>
                      </div>
                      {!selectedRun.rerunnable && (
                        <p className="muted wf-hint">
                          Lần chạy này được ghi trước khi ứng dụng lưu đầu vào nên không chạy lại được.
                        </p>
                      )}
                    </section>
                  )}
                </PopoverContent>
              </Popover>
            </div>

            {node && (
              <aside className="wf-drawer wf-drawer-right" aria-labelledby="wf-node-title">
                <button type="button" className="wf-close" aria-label="Đóng chi tiết bước" onClick={() => setNodeId(null)}>
                  <X size={16} aria-hidden />
                </button>
                <h3 id="wf-node-title">{node.label}</h3>
                {technical.on && (
                  <p className="wf-node-kind">
                    <code>{node.kind}</code> · <code>{node.id}</code>
                  </p>
                )}
                {node.description && <p>{node.description}</p>}
                {Object.keys(node.params).length > 0 && (
                  <dl className="wf-facts">
                    {Object.entries(node.params).map(([name, value]) => (
                      <div key={name}>
                        <dt>{technical.on ? name : (paramLabelOf(node.kind, name) ?? name)}</dt>
                        <dd>
                          {technical.on ? (
                            <code>{typeof value === "string" ? value : JSON.stringify(value)}</code>
                          ) : (
                            paramValueText(name, value)
                          )}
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
                        <dt>{technical.on ? "Mã" : "Lý do"}</dt>
                        <dd>
                          {technical.on ? (
                            <>
                              <code>{step.errorCode}</code>
                              {stepCodeText(step.errorCode) && ` · ${stepCodeText(step.errorCode)}`}
                            </>
                          ) : (
                            (stepCodeText(step.errorCode) ?? "Bước gặp lỗi; bật “Kỹ thuật” để xem mã lỗi.")
                          )}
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
                      Kết quả của bước{technical.on ? ` (${step.ruleCodes.join(", ")})` : ""}:{" "}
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
                            {technical.on && <code>{finding.ruleCode}</code>} {finding.invoiceCode ?? ""} ·{" "}
                            {ruleLabel(finding.ruleCode, finding.title)}
                          </li>
                        ))}
                      </ul>
                    )}
                    {stepFindings.length > 50 && (
                      <p className="muted">
                        Còn {formatNumber(stepFindings.length - 50)} kết quả; xem hết và xác minh ở bảng
                        kết quả dưới sơ đồ.
                      </p>
                    )}
                  </div>
                )}
              </aside>
            )}
          </div>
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
                        {technical.on && <code className="wf-node-id">{item.nodeId}</code>}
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

          {auditRun && <RunResultTables key={`results-${auditRun.id}`} runId={auditRun.id} />}
          {auditRun && (
            <RunFindings
              key={auditRun.id}
              run={auditRun}
              onChanged={(updated) =>
                setAuditRun((current) =>
                  current
                    ? { ...current, findings: current.findings.map((f) => (f.id === updated.id ? updated : f)) }
                    : current,
                )
              }
            />
          )}
        </div>
      </div>
    </section>
  );
}
