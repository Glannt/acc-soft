import { zodResolver } from '@hookform/resolvers/zod';
import { ArrowLeft, Maximize2, Minimize2, Play, X } from 'lucide-react';
import { useCallback, useEffect, useId, useMemo, useState } from 'react';
import { useForm } from 'react-hook-form';
import { z } from 'zod';

import {
  archiveWorkflow,
  createWorkflow,
  errorMessage,
  getWorkflowCatalog,
  getWorkflowGraph,
  getWorkflowRun,
  getWorkflowStats,
  listWorkflowRuns,
  listWorkflowVersions,
  listWorkflows,
  renameWorkflow,
  restoreWorkflow,
  saveWorkflowDraft,
  createWorkflowVersion,
  loadAuditRun,
  rerunWorkflowRun,
  getVersionDraft,
} from '../api';
import { RunResultTables } from './ResultTable';
import { RunFindings } from './RunFindings';
import { RunWorkflowModal } from './RunWorkflowModal';
import { StepSummary } from './StepSummary';
import { useLicense } from '../lib/useLicense';
import { diffLines, paramValueText } from '../lib/plainWorkflow';
import type { Side } from '../lib/plainWorkflow';
import {
  definitionFromGraph,
  diffDefinitions,
  isEmptyDiff,
} from '../lib/workflowEditor';
import type { DefEdge, Definition } from '../lib/workflowEditor';
import { ruleLabel, severityLabels, severityTone } from '../lib/audit';
import { formatDate, formatDateTime, formatNumber } from '../lib/format';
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
} from '../lib/workflow';
import type {
  AuditRun,
  WorkflowGraph,
  WorkflowRun,
  WorkflowRunDetail,
  WorkflowStats,
  WorkflowCatalog,
  WorkflowSummary,
  WorkflowVersion,
} from '../types';
import { Badge } from './Badge';
import { Tooltip, TooltipContent, TooltipTrigger } from './ui/tooltip';
import { WorkflowMenu } from './WorkflowMenu';
import { AccountButton } from './Sidebar';
import { TechnicalToggle, useTechnicalView } from './TechnicalToggle';
import { WorkflowDiagram } from './WorkflowDiagram';
import { WorkflowEditor } from './WorkflowEditor';
import { ZoomControls } from './ZoomControls';
import { useSplit } from './ui/split';
import type { Zoom } from '../lib/zoom';
import { Select } from './Select';
import { SearchBox } from './SearchBox';
import { FilterField, FilterMenu } from './FilterMenu';
import { matchesSearch } from '../lib/search';
import { Button } from './ui/button';
import { Popover, PopoverContent, PopoverTrigger } from './ui/popover';
import { Tabs, TabsContent, TabsList, TabsTrigger } from './ui/tabs';
import { Input } from './ui/input';
import { Field, FieldError, FieldLabel } from './ui/field';
import { Alert, AlertDescription, AlertTitle } from './ui/alert';

/** WF-161 (CR-015 §5.4): the parts of a workflow page. */
type DetailTab = 'overview' | 'diagram' | 'versions' | 'history';

/** How long a success notice stays (owner, 05/12/2026). */
const NOTICE_MS = 3000;

const sourceLabels: Record<string, string> = {
  DAILY_SUMMARY: 'Báo cáo cuối ngày',
  INVOICE_DETAIL: 'Chi tiết hóa đơn',
};

/** Names of one version for the comparison, from its diagram. */
function sideOf(graph: WorkflowGraph): Side {
  const same = (edge: DefEdge) => (item: WorkflowGraph['edges'][number]) =>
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

/** Form checks only (CR-032); the name rules are enforced by the Rust core. */
const nameSchema = z.object({
  name: z.string().trim().min(1, 'Nhập tên quy trình.').max(80),
});
type NameValues = z.infer<typeof nameSchema>;

export function WorkflowTab({
  onBack,
  initialKey = '',
  initialRunId = null,
  startCreating = false,
}: WorkflowTabProps = {}) {
  const { can } = useLicense();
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
  const [notice, setNotice] = useState<{ title: string; text: string } | null>(
    null,
  );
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
  } | null>(null);
  const [viewedDraft, setViewedDraft] = useState(false);
  // WF-078: the run dialog of the viewed version.
  const [runOpen, setRunOpen] = useState(false);
  const [acting, setActing] = useState(false);
  const [compareWith, setCompareWith] = useState<number | null>(null);
  const [compareGraph, setCompareGraph] = useState<WorkflowGraph | null>(null);
  // WF-161: the canvas first; kept while a run is open, so "Quay lại" returns to the same tab.
  const [tab, setTab] = useState<DetailTab>('diagram');
  // WF-163: kept across versions and runs of this workflow.
  const [zoom, setZoom] = useState<Zoom>(1);
  // CR-022: the run page's canvas and result panel can fill the window.
  const [runFull, setRunFull] = useState(false);
  const runSplit = useSplit('run-split', 62, 30, 80);
  // WF-086: a new workflow, empty or cloned from the version on screen.
  const [naming, setNaming] = useState<'new' | 'clone' | 'rename' | null>(
    startCreating ? 'new' : null,
  );
  const nameForm = useForm<NameValues>({
    resolver: zodResolver(nameSchema),
    defaultValues: { name: '' },
  });
  const newName = nameForm.watch('name');
  const nameError = nameForm.formState.errors.name;
  const id = useId();
  const technical = useTechnicalView();
  // WF-162: counts by status and the mean duration, from the core.
  const [stats, setStats] = useState<WorkflowStats | null>(null);
  // Runs as a badge over the canvas (WF-045); its list opens as a popover.
  const [runsOpen, setRunsOpen] = useState(false);
  const [runFilter, setRunFilter] = useState<'all' | WorkflowRun['status']>(
    'all',
  );
  const [runQuery, setRunQuery] = useState('');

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
        const [nextVersions] = await Promise.all([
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

  // Recounted whenever the run list changes (a run, a rerun).
  useEffect(() => {
    if (!key) {
      return;
    }
    let cancelled = false;
    getWorkflowStats(key)
      .then((next) => {
        if (!cancelled) {
          setStats(next);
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
  }, [key, runs]);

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
    () =>
      detail ? new Map(detail.nodes.map((step) => [step.nodeId, step])) : null,
    [detail],
  );
  const labelOf = (id: string) =>
    shown?.nodes.find((node) => node.id === id)?.label ?? id;
  const node = shown?.nodes.find((item) => item.id === nodeId) ?? null;
  const step = nodeId ? (steps?.get(nodeId) ?? null) : null;
  const stepFindings =
    step && auditRun ? findingsOfStep(auditRun.findings, step) : [];
  const selectedRun =
    runs.find((item) => item.id === runId) ?? detail?.run ?? null;
  // WF-107 (CR-009 §3): a run is shown on its own page, without the workflow toolbar.
  const runView = runId !== null;
  const current = workflows.find((item) => item.key === key) ?? null;
  const workflowName = current?.name ?? key;

  const chooseRun = (id: string | null) => {
    setRunId(id);
    setRunsOpen(false);
    setNodeId(null);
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
        title: 'Đã chạy lại',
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
  // CR-023 §3.5: only the graph of the chosen version; "Lưu" would overwrite whichever version is open.
  const viewed =
    !detail && (version === null || graph?.version.version === version)
      ? graph
      : null;
  // CR-005: a version with a step no longer in the catalog stays viewable only (its old runs too).
  const removedStep =
    viewed && catalog
      ? viewed.nodes.some(
          (node) => !catalog.nodes.some((spec) => spec.kind === node.kind),
        )
      : false;

  const diff = useMemo(
    () =>
      compareGraph && graph
        ? diffDefinitions(
            definitionFromGraph(compareGraph, 1),
            definitionFromGraph(graph, 1),
          )
        : null,
    [compareGraph, graph],
  );
  const marks = useMemo(() => {
    if (!diff) {
      return null;
    }
    const next = new Map<string, 'added' | 'changed'>();
    diff.added.forEach((id) => next.set(id, 'added'));
    diff.changed.forEach((change) => next.set(change.id, 'changed'));
    return next;
  }, [diff]);

  const paramLabelOf = (kind: string, name: string) =>
    catalog?.nodes
      .find((spec) => spec.kind === kind)
      ?.params.find((param) => param.name === name)?.label;

  const reload = () => setReloadToken((token) => token + 1);

  const openEditor = (next: NonNullable<typeof editing>) => {
    setEditing(next);
    setNodeId(null);
    setCompareWith(null);
    setNotice(null);
    setError(null);
  };

  // CR-007: Sửa opens the draft of the version when there is one.
  const startEdit = async (target: WorkflowGraph | null = viewed) => {
    if (!target || acting) {
      return;
    }
    const saved = definitionFromGraph(target, schemaVersion);
    setActing(true);
    try {
      const draft = await getVersionDraft(key, target.version.version);
      openEditor({
        definition: draft ? (draft.definition as Definition) : saved,
        saved,
        version: target.version.version,
        draftSavedAt: draft?.updatedAt ?? null,
      });
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setActing(false);
    }
  };

  // CR-023 §3.5: the only way to make a version. The version on screen keeps the configuration it
  // uses now; the new one gets its own copy of each, which "Lưu" then rewrites.
  const startNewVersion = async () => {
    if (!viewed || acting) {
      return;
    }
    setActing(true);
    try {
      const made = await createWorkflowVersion(
        key,
        viewed.version.version,
        definitionFromGraph(viewed, schemaVersion),
        null,
      );
      setVersion(made);
      reload();
      setNotice({
        title: 'Đã tạo phiên bản',
        text: `Đã tạo v${made} từ v${viewed.version.version}. Bấm Sửa để sửa v${made}.`,
      });
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setActing(false);
    }
  };

  // WF-164: which versions have a draft, for the Phiên bản tab.
  const [drafted, setDrafted] = useState<Set<number>>(new Set());
  useEffect(() => {
    if (!key || editing || versions.length === 0) {
      return;
    }
    let cancelled = false;
    Promise.all(
      versions.map((item) =>
        getVersionDraft(key, item.version).then((draft) =>
          draft ? item.version : null,
        ),
      ),
    )
      .then((found) => {
        if (!cancelled) {
          setDrafted(
            new Set(found.filter((item): item is number => item !== null)),
          );
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [key, versions, editing]);

  // WF-164: "Khôi phục" asks first, then saves a copy of the old version as the newest.
  const [restoring, setRestoring] = useState<number | null>(null);
  const restoreVersion = async (from: number) => {
    if (acting || !catalog) {
      return;
    }
    setActing(true);
    setError(null);
    setNotice(null);
    try {
      const old = await getWorkflowGraph(key, from);
      if (
        old.nodes.some(
          (node) => !catalog.nodes.some((spec) => spec.kind === node.kind),
        )
      ) {
        setError(
          `v${from} có bước không còn trong danh mục nên không khôi phục được; vẫn xem được sơ đồ và lần chạy cũ.`,
        );
        return;
      }
      const made = await saveWorkflowDraft(
        key,
        definitionFromGraph(old, schemaVersion),
        `Khôi phục từ v${from}`,
        from,
      );
      setRestoring(null);
      setVersions(await listWorkflowVersions(key));
      setVersion(made);
      setNotice({
        title: 'Đã khôi phục',
        text: `Đã tạo v${made} giống hệt v${from}. Các phiên bản và lần chạy cũ giữ nguyên.`,
      });
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setActing(false);
    }
  };

  /** "Sửa" on a row: the editor opens on that version (or its draft). */
  const editVersion = async (target: number) => {
    try {
      const next = await getWorkflowGraph(key, target);
      setVersion(target);
      setTab('diagram');
      await startEdit(next);
    } catch (cause) {
      setError(errorMessage(cause));
    }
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

  // WF-107: Esc leaves the run view; an open run list, step drawer or dialog closes first.
  useEffect(() => {
    if (runId === null) {
      return;
    }
    const onKey = (event: KeyboardEvent) => {
      if (
        event.key !== 'Escape' ||
        event.defaultPrevented ||
        runsOpen ||
        document.querySelector('[aria-modal="true"]')
      ) {
        return;
      }
      if (runFull) {
        setRunFull(false);
        return;
      }
      if (nodeId !== null) {
        setNodeId(null);
        return;
      }
      setRunId(null);
      setNotice(null);
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [runId, runsOpen, nodeId, runFull]);

  useEffect(() => {
    if (naming) {
      nameForm.setFocus('name');
    }
  }, [naming, nameForm]);

  const startNaming = (mode: 'new' | 'clone' | 'rename') => {
    setNaming(mode);
    nameForm.reset({
      name:
        mode === 'clone' && viewed
          ? `${viewed.name} (bản sao)`
          : mode === 'rename'
            ? workflowName
            : '',
    });
    setError(null);
    setNotice(null);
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

  const create = async ({ name }: NameValues) => {
    if (!naming || acting) {
      return;
    }
    if (naming === 'rename') {
      setActing(true);
      setError(null);
      try {
        await renameWorkflow(key, name);
        setNaming(null);
        setWorkflows(await listWorkflows());
        setNotice({
          title: 'Đã đổi tên',
          text: `Quy trình nay tên “${name}”. Phiên bản và lần chạy cũ không đổi.`,
        });
      } catch (cause) {
        setError(errorMessage(cause));
      } finally {
        setActing(false);
      }
      return;
    }
    const definition: Definition =
      naming === 'clone' && viewed
        ? { ...definitionFromGraph(viewed, schemaVersion), name }
        : {
            schema_version: schemaVersion,
            name,
            nodes: [
              {
                id: 'start',
                type: 'trigger.manual',
                params: {},
                position: { x: 40, y: 120 },
              },
            ],
            edges: [],
          };
    if (naming === 'new') {
      // WF-096: nothing is stored until the editor's first save; Hủy leaves nothing behind.
      setNaming(null);
      setNodeId(null);
      setCompareWith(null);
      setEditing({
        definition,
        saved: definition,
        version: 0,
        isNew: true,
        draftSavedAt: null,
      });
      return;
    }
    setActing(true);
    setError(null);
    try {
      const created = await createWorkflow(
        name,
        definition,
        viewed ? { key, version: viewed.version.version } : undefined,
      );
      setNaming(null);
      openWorkflow(created, 1);
      setNotice({
        title: 'Đã nhân bản thành quy trình mới',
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
      setWorkflows(await listWorkflows());
      setNotice(
        archive
          ? {
              title: 'Đã lưu trữ',
              text: `“${workflowName}” đã ẩn khỏi danh sách quy trình. Lần chạy cũ vẫn mở được; bật “Hiện quy trình đã lưu trữ” ở danh sách để thấy lại.`,
            }
          : {
              title: 'Đã hiện lại',
              text: `“${workflowName}” đã trở lại danh sách.`,
            },
      );
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setActing(false);
    }
  };

  if (editing && catalog) {
    return (
      <section
        className='panel wf-panel wf-detail'
        aria-labelledby='wf-edit-title'
      >
        <WorkflowEditor
          workflowKey={editing.isNew ? null : key}
          catalog={catalog}
          initial={editing.definition}
          saved={editing.saved}
          baseVersion={editing.version}
          draftSavedAt={editing.draftSavedAt}
          technical={technical}
          context={
            editing.isNew
              ? 'Quy trình mới, chưa lưu'
              : `Sửa v${editing.version}`
          }
          onCancel={() => {
            // A new workflow left before its first save has nothing to show: back to the list.
            if (editing.isNew && onBack) {
              onBack();
            }
            setEditing(null);
          }}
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
              title: isNew ? 'Đã tạo quy trình' : 'Đã lưu',
              text: `Đã lưu phiên bản v${saved}. Bấm Chạy… để chạy và lưu kết quả.`,
            });
          }}
        />
      </section>
    );
  }

  // The selected step: shown in the canvas drawer, and on the run page (WF-134).
  const nodeDetail = node && (
    <>
      <h3 id='wf-node-title'>{node.label}</h3>
      {technical.on && (
        <p className='wf-node-kind'>
          <code>{node.kind}</code> · <code>{node.id}</code>
        </p>
      )}
      {node.description && <p>{node.description}</p>}
      {/* CR-019: what the step does, in words; the raw parameters in the technical view. */}
      {shown && (
        <StepSummary
          node={node}
          nodes={shown.nodes}
          edges={shown.edges}
        />
      )}
      {technical.on && Object.keys(node.params).length > 0 && (
        <dl className='wf-facts'>
          {Object.entries(node.params).map(([name, value]) => (
            <div key={name}>
              <dt>
                {technical.on ? name : (paramLabelOf(node.kind, name) ?? name)}
              </dt>
              <dd>
                {technical.on ? (
                  <code>
                    {typeof value === 'string' ? value : JSON.stringify(value)}
                  </code>
                ) : (
                  paramValueText(name, value)
                )}
              </dd>
            </div>
          ))}
        </dl>
      )}

      {detail && !step && (
        <p className='muted'>Bước này không có trong nhật ký của lần chạy.</p>
      )}
      {step && (
        <dl className='wf-facts'>
          <div>
            <dt>Trạng thái</dt>
            <dd>
              <Badge tone={nodeStatusTone[step.status]}>
                {nodeStatusLabels[step.status]}
              </Badge>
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
              <dt>{technical.on ? 'Mã' : 'Lý do'}</dt>
              <dd>
                {technical.on ? (
                  <>
                    <code>{step.errorCode}</code>
                    {stepCodeText(step.errorCode) &&
                      ` · ${stepCodeText(step.errorCode)}`}
                  </>
                ) : (
                  (stepCodeText(step.errorCode) ??
                  'Bước gặp lỗi; bật “Kỹ thuật” để xem mã lỗi.')
                )}
              </dd>
            </div>
          )}
          <div>
            <dt>Bản ghi</dt>
            <dd>
              vào {formatNumber(step.recordsIn)} · ra{' '}
              {formatNumber(step.recordsOut)}
            </dd>
          </div>
          <div>
            <dt>Thời gian</dt>
            <dd>{formatDuration(step.durationMs)}</dd>
          </div>
          {step.missingInputs.length > 0 && (
            <div>
              <dt>Không nhận được</dt>
              <dd>{step.missingInputs.map(labelOf).join(', ')}</dd>
            </div>
          )}
        </dl>
      )}

      {step && step.ruleCodes.length > 0 && (
        <div className='wf-findings'>
          <h4>
            Kết quả của bước
            {technical.on ? ` (${step.ruleCodes.join(', ')})` : ''}:{' '}
            {auditRun ? formatNumber(stepFindings.length) : '…'}
          </h4>
          {step.status !== 'SUCCEEDED' ? (
            <p className='muted'>Bước không chạy nên không có kết quả.</p>
          ) : !detail?.run.auditRunId ? (
            <p className='muted'>Lần chạy này không lưu được lần đối soát.</p>
          ) : stepFindings.length === 0 && auditRun ? (
            <p className='muted'>
              Không có chênh lệch cần kiểm tra ở bước này.
            </p>
          ) : (
            <ul>
              {stepFindings.slice(0, 50).map((finding) => (
                <li key={finding.id}>
                  <Badge tone={severityTone(finding.severity)}>
                    {severityLabels[finding.severity]}
                  </Badge>{' '}
                  {technical.on && <code>{finding.ruleCode}</code>}{' '}
                  {finding.invoiceCode ?? ''} ·{' '}
                  {ruleLabel(finding.ruleCode, finding.title)}
                </li>
              ))}
            </ul>
          )}
          {stepFindings.length > 50 && (
            <p className='muted'>
              Còn {formatNumber(stepFindings.length - 50)} kết quả; xem hết và
              xác minh ở bảng kết quả dưới sơ đồ.
            </p>
          )}
        </div>
      )}
    </>
  );

  // WF-165: the Sơ đồ tab's canvas.
  const diagramView = (
    <div className='wf-view'>
      <div className='wf-main'>
        {!runView &&
          ((technical.on && viewed) || viewedDraft || removedStep) && (
          <div
            className='wf-stage-bar'
            role='group'
            aria-label='Phiên bản và thao tác'
          >
            {currentVersion && technical.on && (
              <code title={currentVersion.sha256}>
                {shortHash(currentVersion.sha256)}
              </code>
            )}
            {viewedDraft && <Badge tone='warn'>Có bản nháp</Badge>}
            {removedStep && (
              <span className='finding-sub'>
                Phiên bản này có bước không còn trong danh mục: chỉ xem được sơ
                đồ và các lần chạy cũ.
              </span>
            )}
            {viewed && technical.on && (
              <Field className='wf-compare w-auto'>
                <FieldLabel htmlFor={`${id}-compare`}>So sánh với</FieldLabel>
                <Select
                  id={`${id}-compare`}
                  value={compareWith ?? ''}
                  onChange={(event) =>
                    setCompareWith(
                      event.target.value ? Number(event.target.value) : null,
                    )
                  }
                >
                  <option value=''>— Không so sánh —</option>
                  {versions
                    .filter((item) => item.version !== viewed.version.version)
                    .map((item) => (
                      <option
                        key={item.version}
                        value={item.version}
                      >
                        v{item.version}
                      </option>
                    ))}
                </Select>
              </Field>
            )}
          </div>
        )}
        <div
          className={`wf-stage wf-view-stage${node ? ' has-drawer' : ''}`}
          onKeyDown={(event) => {
            // preventDefault: this Esc closed something, so it must not also leave the run page.
            if (event.key === 'Escape' && runsOpen) {
              event.preventDefault();
            } else if (event.key === 'Escape' && nodeId !== null) {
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
              zoom={zoom}
              onZoom={setZoom}
            />
          ) : (
            <p className='muted'>
              {loading ? 'Đang mở sơ đồ…' : 'Chưa có sơ đồ.'}
            </p>
          )}
          {shown && (
            <ZoomControls
              zoom={zoom}
              onChange={setZoom}
            />
          )}
          <div className='wf-runs-anchor'>
            <Popover
              open={runsOpen}
              onOpenChange={setRunsOpen}
            >
              <PopoverTrigger
                className={`wf-runs-badge${runsOpen ? ' is-open' : ''}`}
              >
                {runs.length > 0 && (
                  <span className='wf-runs-count'>
                    {formatNumber(runs.length)}
                  </span>
                )}
                {runs.length === 0 ? 'Chưa có lần chạy' : 'Lần chạy'}
                <span
                  className='wf-runs-caret'
                  aria-hidden='true'
                >
                  {runsOpen ? '▴' : '▾'}
                </span>
              </PopoverTrigger>
              <PopoverContent
                className='wf-popover w-[min(380px,calc(100vw-48px))]'
                aria-labelledby='wf-runs-title'
              >
                <Button
                  variant='ghost'
                  size='icon-sm'
                  className='absolute top-2 right-2'
                  aria-label='Đóng danh sách lần chạy'
                  onClick={() => setRunsOpen(false)}
                >
                  <X />
                </Button>
                <section
                  className='wf-pop-section'
                  aria-labelledby='wf-runs-title'
                >
                  <h3 id='wf-runs-title'>
                    Lần chạy ({formatNumber(runs.length)})
                  </h3>
                  {runs.length === 0 ? (
                    <p className='muted'>
                      Chưa có lần chạy nào. Bấm “Chạy” trên phiên bản đang xem,
                      lần chạy sẽ hiện ở đây.
                    </p>
                  ) : (
                    <ul className='wf-runs'>
                      {runs.map((item) => (
                        <li key={item.id}>
                          <button
                            type='button'
                            className={`wf-run${runId === item.id ? ' is-active' : ''}`}
                            aria-pressed={runId === item.id}
                            onClick={() => chooseRun(item.id)}
                          >
                            <span className='wf-run-date'>
                              Ngày {formatDate(item.businessDate)}
                              <Badge tone={runStatusTone[item.status]}>
                                {runStatusLabels[item.status]}
                              </Badge>
                            </span>
                            <span className='wf-run-meta'>
                              {formatDateTime(item.startedAt)} · v{item.version}{' '}
                              · {triggerLabel(item.trigger)}
                            </span>
                          </button>
                        </li>
                      ))}
                    </ul>
                  )}
                </section>
              </PopoverContent>
            </Popover>
          </div>

          {node && (
            <aside
              className='wf-drawer wf-drawer-right'
              aria-labelledby='wf-node-title'
            >
              <button
                type='button'
                className='wf-close'
                aria-label='Đóng chi tiết bước'
                onClick={() => setNodeId(null)}
              >
                <X
                  size={16}
                  aria-hidden
                />
              </button>
              {nodeDetail}
            </aside>
          )}
        </div>
        {shown?.description && (
          <p className='wf-description'>{shown.description}</p>
        )}
      </div>
    </div>
  );

  // WF-166: "Quy trình mới" on the list asks only for the name; nothing else of a workflow yet.
  if (naming === 'new') {
    return (
      <section
        className='panel wf-panel m-5'
        aria-labelledby='wf-title'
      >
        <div className='panel-heading'>
          <h2 id='wf-title'>Quy trình mới</h2>
          <p className='panel-lede'>
            Đặt tên, rồi dựng sơ đồ. Quy trình chỉ được tạo khi bấm Lưu.
          </p>
        </div>
        {
          <form
            className='wf-confirm wf-new-name p-5 bg-accent'
            onSubmit={(event) => void nameForm.handleSubmit(create)(event)}
            noValidate
            onKeyDown={(event) => {
              if (event.key === 'Escape') {
                event.preventDefault();
                onBack ? onBack() : setNaming(null);
              }
            }}
          >
            <Field
              className='wf-grow'
              data-invalid={nameError ? true : undefined}
            >
              <FieldLabel htmlFor={`${id}-name`}>Tên quy trình mới</FieldLabel>
              <Input
                id={`${id}-name`}
                type='text'
                maxLength={80}
                placeholder='Ví dụ: Đối soát trả hàng'
                aria-invalid={nameError ? true : undefined}
                {...nameForm.register('name')}
              />
              <FieldError errors={[nameError]} />
            </Field>
            <Button
              type='submit'
              variant='default'
              disabled={!newName.trim() || acting}
            >
              {acting ? 'Đang lưu…' : 'Tạo và mở sơ đồ'}
            </Button>
            <Button
              type='button'
              variant='outline'
              onClick={() => (onBack ? onBack() : setNaming(null))}
            >
              Hủy
            </Button>
          </form>
        }

        {error && (
          <Alert
            className='mt-4'
            variant='destructive'
            role='alert'
          >
            <AlertTitle>Không đọc được quy trình</AlertTitle>
            <AlertDescription>{error}</AlertDescription>
          </Alert>
        )}
        {notice && (
          <Alert
            className='mt-4 border-in-line bg-in-wash text-in-text'
            role='status'
          >
            <AlertTitle>{notice.title}</AlertTitle>
            <AlertDescription>{notice.text}</AlertDescription>
          </Alert>
        )}
      </section>
    );
  }

  if (runView) {
    // WF-134 (CR-015 §3.2): the run's own page. Every number comes from the core's run log.
    return (
      <section
        className='panel wf-panel wf-detail wf-run-page'
        aria-label={workflowName || 'Quy trình'}
      >
        <div className='wf-run-head'>
          <Button
            variant='outline'
            onClick={() => chooseRun(null)}
          >
            ← Sơ đồ
          </Button>
          <div className='wf-run-head-title'>
            <h2 id='wf-title'>
              {workflowName}
              {selectedRun && (
                <span className='wf-run-head-when'>
                  {' '}
                  · lần chạy {formatDateTime(selectedRun.startedAt)}
                </span>
              )}
            </h2>
            <p className='wf-run-head-meta'>
              v{detail?.graph.version.version ?? selectedRun?.version ?? '…'}
              {selectedRun && (
                <>
                  {' '}
                  · Ngày bán {formatDate(selectedRun.businessDate)} ·{' '}
                  {triggerLabel(selectedRun.trigger)}{' '}
                  <Badge tone={runStatusTone[selectedRun.status]}>
                    {runStatusLabels[selectedRun.status]}
                  </Badge>
                </>
              )}
              {detail?.inputs?.sources.map((source) => (
                <span
                  key={`${source.fileType}-${source.sha256}`}
                  className='wf-run-head-file'
                >
                  {' '}
                  · {sourceLabels[source.fileType] ?? source.fileType}:{' '}
                  {source.fileName}
                  {technical.on && (
                    <code title={source.sha256}>
                      {' '}
                      {shortHash(source.sha256)}
                    </code>
                  )}
                </span>
              ))}
            </p>
          </div>
          <span className='wf-tools-gap' />
          <TechnicalToggle
            allowed={technical.allowed}
            on={technical.on}
            onChange={technical.setOn}
          />
          {selectedRun && (
            <Button
              variant='outline'
              onClick={() => void rerun()}
              disabled={
                !selectedRun.rerunnable || rerunning || !can('workflow.run')
              }
              title={
                selectedRun.rerunnable
                  ? 'Chạy lại với đúng những gì lần này đã dùng'
                  : 'Lần chạy này được ghi trước khi lưu đầu vào nên không chạy lại được'
              }
            >
              {rerunning ? 'Đang chạy lại…' : 'Chạy lại'}
            </Button>
          )}
          <AccountButton />
        </div>
        {error && (
          <Alert
            className='mt-4'
            variant='destructive'
            role='alert'
          >
            <AlertTitle>Không đọc được quy trình</AlertTitle>
            <AlertDescription>{error}</AlertDescription>
          </Alert>
        )}
        {notice && (
          <Alert
            className='mt-4 border-in-line bg-in-wash text-in-text'
            role='status'
          >
            <AlertTitle>{notice.title}</AlertTitle>
            <AlertDescription>{notice.text}</AlertDescription>
          </Alert>
        )}

        {/* CR-022: the run on its diagram; a step's result opens in the panel on the right. */}
        <div
          ref={runSplit.frameRef}
          className={`wf-run-body${runFull ? ' is-fullscreen' : ''}`}
          style={{ gridTemplateColumns: runSplit.columns }}
        >
          <div
            className='wf-canvas-frame wf-run-stage'
            aria-label='Sơ đồ của lần chạy'
          >
            {detail ? (
              <WorkflowDiagram
                graph={detail.graph}
                steps={steps}
                selected={nodeId}
                onSelect={(id) => setNodeId(id === nodeId ? null : id)}
                technical={technical.on}
                zoom={zoom}
                onZoom={setZoom}
              />
            ) : (
              <p className='muted'>
                {loading
                  ? 'Đang mở lần chạy…'
                  : 'Không đọc được nhật ký lần chạy.'}
              </p>
            )}
            {detail && (
              <ZoomControls
                zoom={zoom}
                onChange={setZoom}
              />
            )}
            <Button
              variant='outline'
              className='wf-run-full'
              aria-pressed={runFull}
              aria-label={runFull ? 'Thu nhỏ lại' : 'Phóng to toàn màn hình'}
              title={runFull ? 'Thu nhỏ lại (Esc)' : 'Phóng to toàn màn hình'}
              onClick={() => setRunFull((on) => !on)}
            >
              {runFull ? (
                <Minimize2
                  size={16}
                  aria-hidden
                />
              ) : (
                <Maximize2
                  size={16}
                  aria-hidden
                />
              )}
            </Button>
          </div>
          <div {...runSplit.handleProps} />
          <aside
            className='wf-run-side'
            aria-label='Kết quả'
          >
            {node ? (
              <section
                className='wf-run-step-detail'
                aria-labelledby='wf-node-title'
              >
                <button
                  type='button'
                  className='wf-close'
                  aria-label='Đóng chi tiết bước'
                  onClick={() => setNodeId(null)}
                >
                  <X
                    size={16}
                    aria-hidden
                  />
                </button>
                {nodeDetail}
              </section>
            ) : (
              <p className='muted wf-run-hint'>
                Bấm một bước trên sơ đồ để xem kết quả của bước đó.
              </p>
            )}
            {auditRun && (
              <RunResultTables
                key={`results-${auditRun.id}`}
                runId={auditRun.id}
                step={
                  node
                    ? { nodeId: node.id, ruleCodes: step?.ruleCodes ?? [] }
                    : undefined
                }
              />
            )}
            {auditRun && (
              <RunFindings
                key={auditRun.id}
                run={auditRun}
                onChanged={(updated) =>
                  setAuditRun((current) =>
                    current
                      ? {
                          ...current,
                          findings: current.findings.map((f) =>
                            f.id === updated.id ? updated : f,
                          ),
                        }
                      : current,
                  )
                }
              />
            )}
            {detail && !detail.run.auditRunId && (
              <p className='muted'>
                Lần chạy này không lưu được lần đối soát nên không có bảng kết
                quả.
              </p>
            )}
          </aside>
        </div>
      </section>
    );
  }

  const latestVersion = versions[0] ?? null;
  // The first version saved is when the workflow was made (versions come newest first).
  const firstVersion = versions[versions.length - 1] ?? null;
  const lastRun = stats?.lastRun ?? null;
  // Display only: a share of run counts, never money.
  const share = (part: number) =>
    stats && stats.total > 0
      ? ` (${new Intl.NumberFormat('vi-VN', { style: 'percent', maximumFractionDigits: 1 }).format(part / stats.total)})`
      : '';

  return (
    <section
      className='panel wf-panel wf-detail'
      aria-label={workflowName || 'Quy trình'}
    >
      <Tabs
        value={tab}
        onValueChange={(value) => setTab(value as DetailTab)}
        className='wf-tabs-root gap-0'
      >
        {/* WF-161 (CR-015 §5.4): one header line; the canvas keeps the rest of the window. */}
        <div
          className='wf-detail-bar'
          role='group'
          aria-label='Quản lý quy trình'
        >
          {onBack && (
            <Button
              variant='outline'
              className='wf-back'
              onClick={onBack}
              aria-label='Về danh sách quy trình'
              title='Về danh sách quy trình'
            >
              <ArrowLeft
                size={16}
                aria-hidden
              />
            </Button>
          )}
          <div className='wf-detail-title'>
            <h2
              id='wf-title'
              title={workflowName}
            >
              {workflowName || (loading ? '…' : 'Chưa có quy trình')}
            </h2>
            {current && (
              <span className='wf-detail-sub'>
                <span
                  className='truncate'
                  title={key}
                >
                  Mã {key}
                </span>
                <Badge tone={current.archived ? 'muted' : 'ok'}>
                  {current.archived ? 'Đã lưu trữ' : 'Đang dùng'}
                </Badge>
              </span>
            )}
          </div>
          <TabsList
            variant='line'
            className='wf-tabs'
            aria-label='Phần của quy trình'
          >
            <TabsTrigger value='overview'>Tổng quan</TabsTrigger>
            <TabsTrigger value='diagram'>Sơ đồ</TabsTrigger>
            <TabsTrigger value='versions'>Phiên bản</TabsTrigger>
            <TabsTrigger value='history'>Lịch sử</TabsTrigger>
          </TabsList>
          <span className='wf-tools-gap' />
          <TechnicalToggle
            allowed={technical.allowed}
            on={technical.on}
            onChange={technical.setOn}
          />
          {/* The version on screen, then Chạy for it, icon only. */}
          <Field className='w-auto'>
            <FieldLabel
              className='sr-only'
              htmlFor={`${id}-version`}
            >
              Phiên bản sơ đồ
            </FieldLabel>
            <Select
              id={`${id}-version`}
              value={version ?? ''}
              onChange={(event) => {
                setVersion(
                  event.target.value ? Number(event.target.value) : null,
                );
                chooseRun(null);
              }}
              disabled={loading || versions.length === 0}
            >
              {versions.map((item) => (
                <option
                  key={item.version}
                  value={item.version}
                >
                  v{item.version}
                  {item.note ? ` · ${item.note}` : ''}
                </option>
              ))}
            </Select>
          </Field>
          {viewed && (
            <Tooltip>
              <TooltipTrigger asChild>
                <Button
                  variant='default'
                  size='icon'
                  aria-label={`Chạy v${viewed.version.version}…`}
                  onClick={() => setRunOpen(true)}
                  disabled={removedStep || !can('workflow.run')}
                >
                  <Play aria-hidden />
                </Button>
              </TooltipTrigger>
              <TooltipContent>Chạy v{viewed.version.version}</TooltipContent>
            </Tooltip>
          )}
          <WorkflowMenu
            disabled={!can('workflow.edit') || !current || loading || acting}
            archived={current?.archived ?? false}
            canEdit={
              viewed !== null && catalog !== null && !removedStep && !acting
            }
            canCopy={viewed !== null}
            canVersion={viewed !== null && catalog !== null && !removedStep}
            onEdit={() => {
              setTab('diagram');
              void startEdit();
            }}
            onRename={() => startNaming('rename')}
            onClone={() => startNaming('clone')}
            onNewVersion={() => {
              setTab('diagram');
              void startNewVersion();
            }}
            onArchive={() => void setArchived(true)}
            onRestore={() => void setArchived(false)}
          />
          <AccountButton />
        </div>

        {naming && (
          <form
            className='wf-confirm wf-new-name m-auto'
            onSubmit={(event) => void nameForm.handleSubmit(create)(event)}
            noValidate
            onKeyDown={(event) => {
              if (event.key === 'Escape') {
                event.preventDefault();
                setNaming(null);
              }
            }}
          >
            <Field
              className='wf-grow'
              data-invalid={nameError ? true : undefined}
            >
              <FieldLabel htmlFor={`${id}-name`}>
                {naming === 'rename'
                  ? 'Tên mới của quy trình'
                  : `Tên quy trình mới, sao chép từ v${viewed?.version.version ?? ''}`}
              </FieldLabel>
              <Input
                id={`${id}-name`}
                type='text'
                maxLength={80}
                placeholder='Ví dụ: Đối soát trả hàng'
                aria-invalid={nameError ? true : undefined}
                {...nameForm.register('name')}
              />
              <FieldError errors={[nameError]} />
            </Field>
            <Button
              type='submit'
              variant='default'
              disabled={
                !newName.trim() ||
                acting ||
                (naming === 'rename' && newName.trim() === workflowName)
              }
            >
              {acting
                ? 'Đang lưu…'
                : naming === 'rename'
                  ? 'Đổi tên'
                  : 'Nhân bản'}
            </Button>
            <Button
              type='button'
              variant='outline'
              onClick={() => setNaming(null)}
            >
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

        {error && (
          <Alert
            className='mt-4'
            variant='destructive'
            role='alert'
          >
            <AlertTitle>Không đọc được quy trình</AlertTitle>
            <AlertDescription>{error}</AlertDescription>
          </Alert>
        )}
        {notice && (
          <Alert
            className='mt-4 border-in-line bg-in-wash text-in-text'
            role='status'
          >
            <AlertTitle>{notice.title}</AlertTitle>
            <AlertDescription>{notice.text}</AlertDescription>
          </Alert>
        )}

        <TabsContent
          value='overview'
          className='wf-tab-page'
        >
          {/* WF-162 (CR-015 §5.4): what the workflow is on the left, how its runs went on the right. */}
          <div className='wf-overview-grid'>
            <section
              className='wf-overview-card'
              aria-labelledby='wf-overview-info'
            >
              <h3 id='wf-overview-info'>Thông tin chung</h3>
              <dl className='wf-overview'>
                <div>
                  <dt>Mã</dt>
                  <dd>{key}</dd>
                </div>
                <div>
                  <dt>Trạng thái</dt>
                  <dd>
                    <Badge tone={current?.archived ? 'muted' : 'ok'}>
                      {current?.archived ? 'Đã lưu trữ' : 'Đang dùng'}
                    </Badge>
                  </dd>
                </div>
                <div>
                  <dt>Mô tả</dt>
                  <dd>{graph?.description || 'Chưa có mô tả'}</dd>
                </div>
                <div>
                  <dt>Ngày tạo</dt>
                  <dd>
                    {firstVersion
                      ? formatDateTime(firstVersion.createdAt)
                      : '—'}
                  </dd>
                </div>
                <div>
                  {/* G-3: no user accounts yet; every change is the local user's. */}
                  <dt>Người tạo</dt>
                  <dd>Người dùng cục bộ</dd>
                </div>
                <div>
                  <dt>Phiên bản mới nhất</dt>
                  <dd>
                    {latestVersion
                      ? `v${latestVersion.version} · lưu lúc ${formatDateTime(latestVersion.createdAt)}`
                      : 'Chưa lưu'}
                  </dd>
                </div>
                <div>
                  <dt>Số phiên bản</dt>
                  <dd>{formatNumber(versions.length)}</dd>
                </div>
              </dl>
            </section>
            <section
              className='wf-overview-card'
              aria-labelledby='wf-overview-runs'
            >
              <h3 id='wf-overview-runs'>Lần chạy</h3>
              {!stats ? (
                <p className='muted'>Đang đếm lần chạy…</p>
              ) : (
                <dl className='wf-overview'>
                  <div>
                    <dt>Số lần chạy</dt>
                    <dd>{formatNumber(stats.total)}</dd>
                  </div>
                  <div>
                    <dt>{runStatusLabels.COMPLETED}</dt>
                    <dd>
                      {formatNumber(stats.completed)}
                      {share(stats.completed)}
                    </dd>
                  </div>
                  <div>
                    <dt>{runStatusLabels.PARTIAL}</dt>
                    <dd>
                      {formatNumber(stats.partial)}
                      {share(stats.partial)}
                    </dd>
                  </div>
                  <div>
                    <dt>{runStatusLabels.FAILED}</dt>
                    <dd>
                      {formatNumber(stats.failed)}
                      {share(stats.failed)}
                    </dd>
                  </div>
                  <div>
                    <dt>Thời gian chạy trung bình</dt>
                    <dd>
                      {stats.averageDurationMs === null
                        ? 'Chưa có'
                        : formatDuration(stats.averageDurationMs)}
                    </dd>
                  </div>
                  <div>
                    <dt>Lần chạy gần nhất</dt>
                    <dd>
                      {lastRun ? (
                        <>
                          {formatDateTime(lastRun.startedAt)}{' '}
                          <Badge tone={runStatusTone[lastRun.status]}>
                            {runStatusLabels[lastRun.status]}
                          </Badge>
                        </>
                      ) : (
                        'Chưa chạy'
                      )}
                    </dd>
                  </div>
                </dl>
              )}
            </section>
          </div>
        </TabsContent>

        <TabsContent
          value='diagram'
          className='wf-tab-diagram'
        >
          {diff && compareGraph && viewed && technical.on && (
            <section
              className='wf-card wf-diff'
              aria-labelledby='wf-diff-title'
            >
              <h3 id='wf-diff-title'>
                Từ v{compareGraph.version.version} tới v{viewed.version.version}
              </h3>
              {isEmptyDiff(diff) ? (
                <p className='muted'>Hai phiên bản giống nhau.</p>
              ) : (
                <ul>
                  {diffLines(diff, sideOf(compareGraph), sideOf(viewed)).map(
                    (line) => (
                      <li key={line.key}>
                        <Badge tone={line.tone}>{line.tag}</Badge> {line.text}
                        {technical.on && line.code && (
                          <>
                            {' '}
                            <code className='wf-diff-code'>{line.code}</code>
                          </>
                        )}
                      </li>
                    ),
                  )}
                </ul>
              )}
            </section>
          )}

          {diagramView}
        </TabsContent>

        <TabsContent
          value='versions'
          className='wf-tab-page'
        >
          {/* WF-164 (CR-015 §5.4): versions are never changed or deleted; an old one comes back as a new copy. */}
          {restoring !== null && (
            <div
              className='wf-confirm'
              role='alertdialog'
              aria-labelledby='wf-restore-title'
            >
              <strong id='wf-restore-title'>
                Khôi phục v{restoring} thành v{(versions[0]?.version ?? 0) + 1}?
              </strong>
              <span>
                Phiên bản mới chép y nguyên sơ đồ của v{restoring}. Không phiên
                bản nào bị ghi đè hay xóa; các lần chạy cũ giữ nguyên.
              </span>
              <div className='wf-actions'>
                <Button
                  variant='default'
                  disabled={acting}
                  onClick={() => void restoreVersion(restoring)}
                >
                  {acting ? 'Đang khôi phục…' : `Khôi phục v${restoring}`}
                </Button>
                <Button
                  variant='outline'
                  onClick={() => setRestoring(null)}
                >
                  Hủy
                </Button>
              </div>
            </div>
          )}
          <div className='table-frame'>
            <table className='wf-table'>
              <caption className='sr-only'>
                Các phiên bản sơ đồ, mới nhất trước
              </caption>
              <thead>
                <tr>
                  <th scope='col'>Phiên bản</th>
                  <th scope='col'>Trạng thái</th>
                  <th scope='col'>Ngày lưu</th>
                  <th scope='col'>Ghi chú</th>
                  <th scope='col'>
                    <span className='sr-only'>Thao tác</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                {versions.map((item, index) => (
                  <tr
                    key={item.version}
                    className={
                      item.version === version ? 'is-selected' : undefined
                    }
                  >
                    <td>
                      v{item.version}
                      {item.version === version && (
                        <span className='sr-only'> (đang xem)</span>
                      )}
                    </td>
                    <td>
                      <span className='wf-table-badges'>
                        {index === 0 ? (
                          <Badge tone='info'>Mới nhất</Badge>
                        ) : (
                          <Badge tone='neutral'>Đã lưu</Badge>
                        )}
                        {drafted.has(item.version) && (
                          <Badge tone='warn'>Có bản nháp</Badge>
                        )}
                      </span>
                    </td>
                    <td>{formatDateTime(item.createdAt)}</td>
                    <td>{item.note ?? '—'}</td>
                    <td className='wf-table-actions'>
                      <Button
                        variant='outline'
                        aria-label={`Xem v${item.version}`}
                        onClick={() => {
                          setVersion(item.version);
                          setTab('diagram');
                        }}
                      >
                        Xem
                      </Button>
                      {index === 0 ? (
                        <Button
                          variant='outline'
                          aria-label={`Sửa v${item.version}`}
                          disabled={!can('workflow.edit') || !catalog || acting}
                          onClick={() => void editVersion(item.version)}
                        >
                          Sửa
                        </Button>
                      ) : (
                        <Button
                          variant='outline'
                          aria-label={`Khôi phục v${item.version}`}
                          disabled={!can('workflow.edit') || !catalog || acting}
                          onClick={() => setRestoring(item.version)}
                        >
                          Khôi phục
                        </Button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </TabsContent>

        <TabsContent
          value='history'
          className='wf-tab-page'
        >
          {runs.length === 0 ? (
            <p className='wf-list-empty'>
              Chưa có lần chạy nào. Bấm “Chạy” ở đầu trang, lần chạy sẽ hiện ở
              đây.
            </p>
          ) : (
            <>
              <div className='table-tools'>
                <SearchBox
                  value={runQuery}
                  onChange={setRunQuery}
                  label='Tìm lần chạy'
                  placeholder='Tìm ngày bán, phiên bản…'
                />
                <FilterMenu active={runFilter === 'all' ? 0 : 1}>
                  <FilterField label='Kết quả'>
                    <Select
                      aria-label='Lọc theo kết quả'
                      value={runFilter}
                      onChange={(event) =>
                        setRunFilter(event.target.value as typeof runFilter)
                      }
                    >
                      {(['all', 'COMPLETED', 'PARTIAL', 'FAILED'] as const).map(
                        (value) => (
                          <option
                            key={value}
                            value={value}
                          >
                            {value === 'all'
                              ? 'Tất cả'
                              : runStatusLabels[value]}{' '}
                            (
                            {formatNumber(
                              value === 'all'
                                ? runs.length
                                : runs.filter((item) => item.status === value)
                                    .length,
                            )}
                            )
                          </option>
                        ),
                      )}
                    </Select>
                  </FilterField>
                </FilterMenu>
              </div>
              <div className='table-frame'>
                <table className='wf-table'>
                  <caption className='sr-only'>
                    Các lần chạy của mọi phiên bản, mới nhất trước
                  </caption>
                  <thead>
                    <tr>
                      <th scope='col'>Ngày bán</th>
                      <th scope='col'>Chạy lúc</th>
                      <th scope='col'>Phiên bản</th>
                      <th scope='col'>Kích hoạt</th>
                      <th scope='col'>Kết quả</th>
                      <th scope='col'>
                        <span className='sr-only'>Thao tác</span>
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {runs
                      .filter(
                        (item) =>
                          (runFilter === 'all' || item.status === runFilter) &&
                          matchesSearch(runQuery, [
                            formatDate(item.businessDate),
                            formatDateTime(item.startedAt),
                            `v${item.version}`,
                            triggerLabel(item.trigger),
                            runStatusLabels[item.status],
                          ]),
                      )
                      .map((item) => (
                        <tr key={item.id}>
                          <td>{formatDate(item.businessDate)}</td>
                          <td>{formatDateTime(item.startedAt)}</td>
                          <td>v{item.version}</td>
                          <td>{triggerLabel(item.trigger)}</td>
                          <td>
                            <Badge tone={runStatusTone[item.status]}>
                              {runStatusLabels[item.status]}
                            </Badge>
                          </td>
                          <td className='wf-table-actions'>
                            <Button
                              variant='outline'
                              aria-label={`Mở lần chạy ${formatDateTime(item.startedAt)}`}
                              onClick={() => chooseRun(item.id)}
                            >
                              Mở
                            </Button>
                          </td>
                        </tr>
                      ))}
                  </tbody>
                </table>
              </div>
            </>
          )}
        </TabsContent>
      </Tabs>
    </section>
  );
}
