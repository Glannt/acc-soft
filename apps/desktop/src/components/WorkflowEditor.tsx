import { zodResolver } from '@hookform/resolvers/zod';
import {
  ChevronsLeft,
  ChevronsRight,
  CircleHelp,
  Ellipsis,
  Pencil,
  Save,
  Trash2,
  Play,
  Redo2,
  Undo2,
  X,
} from 'lucide-react';
import {
  useCallback,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
} from 'react';
import type { KeyboardEvent } from 'react';
import { useForm } from 'react-hook-form';
import { z } from 'zod';

import {
  checkWorkflow,
  createWorkflow,
  discardVersionDraft,
  errorMessage,
  saveVersionDraft,
  overwriteWorkflowVersion,
} from '../api';
import { useLicense } from '../lib/useLicense';
import {
  paramValueText,
  portLabel,
  problemText,
  stepName,
} from '../lib/plainWorkflow';
import {
  addNode,
  compatibleTargets,
  connect,
  isValidId,
  moveNode,
  outputsOf,
  portType,
  removeEdge,
  removeNode,
  renameNode,
  repairWires,
  sameDefinition,
  setParam,
  specOf,
} from '../lib/workflowEditor';
import type { Definition, PortRef } from '../lib/workflowEditor';
import type {
  CatalogNode,
  CatalogParam,
  WorkflowCatalog,
  WorkflowProblem,
} from '../types';
import { SourceSchemaModal } from './SourceSchemaModal';
import { TableReconcileModal } from './TableReconcileModal';
import { CriteriaModal } from './CriteriaModal';
import { ClassifyModal } from './ClassifyModal';
import { LinkModal } from './LinkModal';
import { linkDraft } from '../lib/tableLink';
import { withClasses } from '../lib/classify';
import { rowGroupsOf, withRowGroups } from '../lib/rowGroups';
import { StepGuide } from './StepGuide';
import { CombinePanel } from './CombinePanel';
import { TableFilterPanel } from './TableFilterPanel';
import { TableGroupPanel } from './TableGroupPanel';
import { GROUP_KIND } from '../lib/tableGroup';
import { TOTALS_KIND, totalsOf } from '../lib/tableTotals';
import { TableTotalsModal, TableTotalsPanel } from './TableTotalsPanel';
import {
  CLASSIFY_KIND,
  LINK_KIND,
  EXCEL_KIND,
  FILTER_KIND,
  COMBINE_KIND,
  FILES_KIND,
  FOLDER_KIND,
  TABLE_PARAMS,
  readsWorkbook,
  tableSource,
} from '../lib/tableFilter';
import { FolderModeFields } from './FolderModeFields';
import { TablePickers } from './TablePickers';
import type { CheckSource } from './CriteriaModal';
import { TechnicalToggle } from './TechnicalToggle';
import { WorkflowCanvas } from './WorkflowCanvas';
import { ZoomControls } from './ZoomControls';
import type { Zoom } from '../lib/zoom';
import type { Selection } from './WorkflowCanvas';
import { Select } from './Select';
import { AccountButton } from './Sidebar';
import { Button } from './ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from './ui/dropdown-menu';
import { ConfirmDialog } from './ConfirmDialog';
import { Tooltip, TooltipContent, TooltipTrigger } from './ui/tooltip';
import { stepRefName, stepRefOf, stepRefsKey, useStepNames } from './StepBadge';
import { Popover, PopoverContent, PopoverTrigger } from './ui/popover';
import { ReadOnlyModal, DialogFrame } from './Modal';
import { CheckState } from './CheckState';
import { RunWorkflowModal } from './RunWorkflowModal';
import { NODE_WIDTH } from '../lib/workflow';
import { Input } from './ui/input';
import { Tabs, TabsList, TabsTrigger } from './ui/tabs';
import { Textarea } from './ui/textarea';
import { Field, FieldError, FieldGroup, FieldLabel } from './ui/field';
import { Alert, AlertDescription, AlertTitle } from './ui/alert';
import { useToast } from '../lib/toast';

/** The step whose columns the user declares in a modal (WF-073). */
/** Parameters set by that modal, shown only in the technical view. */
const SCHEMA_PARAMS = ['schema', 'schema_version'];
/** The reconcile step between two Excel files (WF-077) and its modal-set parameters. */
const TABLE_RECONCILE_KIND = 'reconcile.tables';
const SET_PARAMS = ['set', 'set_version'];

/** The schema key of the Excel file connected to an input port, through any "Lọc bảng" steps (CR-023). */
function inputSchema(
  definition: Definition,
  node: string,
  port: string,
): string | null {
  const schema = tableSource(definition, node, port)?.source.params.schema;
  return typeof schema === 'string' && schema ? schema : null;
}

const textParam = (value: unknown) =>
  typeof value === 'string' && value ? value : null;

/** The check step (WF-075) and its modal-set parameters. */
const CHECK_KIND = 'check.criteria';
const CRITERIA_PARAMS = [
  'criteria',
  'criteria_version',
  'group_column',
  'group_pass',
];

/** What a check step reads: one Excel file, or one reconcile step with its set and two files. */
function checkSource(definition: Definition, node: string): CheckSource | null {
  const fromPort = (port: string) => {
    const edge = definition.edges.find(
      (e) => e.to.node === node && e.to.port === port,
    );
    return edge
      ? definition.nodes.find((n) => n.id === edge.from.node)
      : undefined;
  };
  const file = fromPort('table');
  const reconcile = fromPort('reconcile');
  if (file && !reconcile) {
    const schemaKey = inputSchema(definition, node, 'table');
    const upstream = tableSource(definition, node, 'table');
    return schemaKey
      ? {
          kind: 'FILE',
          schemaKey,
          steps: upstream?.steps ?? [],
          tableKey: upstream?.tableKey,
        }
      : null;
  }
  // CR-034: after a "Tính tổng" step the check reads its one record.
  if (file?.type === TOTALS_KIND && !reconcile) {
    const side = (port: string) => {
      const schemaKey = inputSchema(definition, file.id, port);
      const upstream = tableSource(definition, file.id, port);
      return schemaKey
        ? {
            schemaKey,
            steps: upstream?.steps ?? [],
            tableKey: upstream?.tableKey,
          }
        : null;
    };
    const left = side('left');
    return left
      ? {
          kind: 'TOTALS',
          totals: totalsOf(file.params),
          left,
          right: side('right'),
        }
      : null;
  }
  if (reconcile && !file && reconcile.type === TABLE_RECONCILE_KIND) {
    const setKey = textParam(reconcile.params.set);
    const leftSchemaKey = inputSchema(definition, reconcile.id, 'left');
    const rightSchemaKey = inputSchema(definition, reconcile.id, 'right');
    return setKey && leftSchemaKey && rightSchemaKey
      ? {
          kind: 'RECONCILE',
          setKey,
          leftSchemaKey,
          rightSchemaKey,
          leftSteps: tableSource(definition, reconcile.id, 'left')?.steps ?? [],
          rightSteps:
            tableSource(definition, reconcile.id, 'right')?.steps ?? [],
          leftTable: tableSource(definition, reconcile.id, 'left')?.tableKey,
          rightTable: tableSource(definition, reconcile.id, 'right')?.tableKey,
        }
      : null;
  }
  return null;
}

interface WorkflowEditorProps {
  /** `null` for a new workflow: nothing is stored until the first save (WF-096). */
  workflowKey: string | null;
  catalog: WorkflowCatalog;
  /** What the editor opens with: the version, or its draft (CR-007). */
  initial: Definition;
  /** The stored definition of `baseVersion`; "Lưu" needs a change from it. */
  saved: Definition;
  baseVersion: number;
  /** When `initial` is the draft of `baseVersion`: when it was last saved (CR-007). */
  draftSavedAt: string | null;
  /** The "Kỹ thuật" view (WF-FR-007). */
  technical: { allowed: boolean; on: boolean; setOn: (on: boolean) => void };
  /** The saved version and the workflow's key (new for a first save). */
  onSaved: (version: number, key: string) => void;
  onCancel: () => void;
  /** CR-019: what is being edited, beside the workflow's name ("Sửa v5"). */
  context: string;
  /** "Sửa" from a step's read-only settings: the editor opens with that step's settings. */
  openStep?: string | null;
}

const HISTORY_LIMIT = 100;

const familyLabels: Record<string, string> = {
  trigger: 'Kích hoạt',
  source: 'Nguồn dữ liệu',
  import: 'Nhập tệp',
  reconcile: 'Đối soát',
  check: 'Kiểm tra',
  table: 'Bảng',
  rule: 'Quy tắc',
  flow: 'Luồng',
  output: 'Kết quả',
};

/**
 * Edits a workflow as a new draft (WF-040, WF-042). Only steps from the
 * closed catalog can be placed; every change is checked by the Rust
 * validator, and only a draft without problems can be saved. Saving never
 * changes what the Đối soát tab runs: the draft has to be activated
 * separately. Steps are named in words; codes show in the "Kỹ thuật" view.
 */
export function WorkflowEditor({
  workflowKey,
  catalog,
  initial,
  saved,
  baseVersion,
  draftSavedAt,
  technical,
  onSaved,
  onCancel,
  context,
  openStep = null,
}: WorkflowEditorProps) {
  const { can } = useLicense();
  const [definition, setDefinition] = useState<Definition>(() =>
    repairWires(initial, catalog),
  );
  const [past, setPast] = useState<Definition[]>([]);
  const [future, setFuture] = useState<Definition[]>([]);
  const [selection, setSelection] = useState<Selection>(null);
  const [problems, setProblems] = useState<WorkflowProblem[] | null>(null);
  const [checking, setChecking] = useState(false);
  const id = useId();
  const [saving, setSaving] = useState(false);
  // CR-007: the draft as last stored, to tell whether "Lưu nháp" has anything to save.
  const [draftAt, setDraftAt] = useState<string | null>(draftSavedAt);
  const [draftStored, setDraftStored] = useState<Definition>(initial);
  const [error, setError] = useState<string | null>(null);
  useToast(error, 'error', 'Chưa lưu được');
  const [idDraft, setIdDraft] = useState('');
  const [zoom, setZoom] = useState<Zoom>(1);
  const [helpOpen, setHelpOpen] = useState(false);
  // WF-048: the step whose configuration is open over the canvas.
  const openKind = initial.nodes.find((n) => n.id === openStep)?.type;
  const [schemaFor, setSchemaFor] = useState<string | null>(
    openKind && readsWorkbook(openKind) ? openStep : null,
  );
  const [reconcileFor, setReconcileFor] = useState<string | null>(
    openKind === TABLE_RECONCILE_KIND ? openStep : null,
  );
  const [criteriaFor, setCriteriaFor] = useState<string | null>(
    openKind === CHECK_KIND ? openStep : null,
  );
  const [classifyFor, setClassifyFor] = useState<string | null>(
    openKind === CLASSIFY_KIND ? openStep : null,
  );
  const [linkFor, setLinkFor] = useState<string | null>(
    openKind === LINK_KIND ? openStep : null,
  );
  // CR-019: side panels fold away; name and description in a dialog; check state on the bar.
  const [paletteOpen, setPaletteOpen] = useState(true);
  const [inspectorOpen, setInspectorOpen] = useState(true);
  const [naming, setNaming] = useState(false);
  const [problemsOpen, setProblemsOpen] = useState(false);
  const [trialOpen, setTrialOpen] = useState(false);
  // CR-046 §3.5: values the last trial found outside each "Tách thành cột" list.
  const [unlisted, setUnlisted] = useState<Record<string, string[]>>({});
  const centerRef = useRef<(() => { x: number; y: number }) | null>(null);
  const dropRef = useRef<
    ((clientX: number, clientY: number, kind: string) => boolean) | null
  >(null);
  /** A step being dragged from the list, and where the pointer is. */
  const [listDrag, setListDrag] = useState<{
    kind: string;
    label: string;
    x: number;
    y: number;
    moved: boolean;
  } | null>(null);
  const listDragRef = useRef(listDrag);
  listDragRef.current = listDrag;
  useEffect(() => {
    if (!listDrag) {
      return;
    }
    const move = (event: globalThis.PointerEvent) =>
      setListDrag(
        (d) =>
          d && {
            ...d,
            x: event.clientX,
            y: event.clientY,
            moved:
              d.moved ||
              Math.hypot(event.clientX - d.x, event.clientY - d.y) > 4,
          },
      );
    const up = (event: globalThis.PointerEvent) => {
      const d = listDragRef.current;
      if (d?.moved) {
        dropRef.current?.(event.clientX, event.clientY, d.kind);
      }
      setListDrag(null);
    };
    const cancel = (event: globalThis.KeyboardEvent) =>
      event.key === 'Escape' && setListDrag(null);
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
    window.addEventListener('keydown', cancel);
    // A dark cursor everywhere while a step is carried from the list.
    document.body.style.cursor = 'move';
    return () => {
      document.body.style.cursor = '';
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      window.removeEventListener('keydown', cancel);
    };
  }, [listDrag !== null]);
  // Names, not keys, of the saved definitions the steps use.
  const stepNames = useStepNames(
    stepRefsKey(
      definition.nodes.map((node) => ({
        kind: node.type,
        params: node.params,
      })),
    ),
  );
  const usedName = (node: Definition['nodes'][number]) => {
    const ref = stepRefOf(node, node.type);
    return ref ? stepRefName(ref, stepNames) : '';
  };
  // A saved definition closes its modal and says so for 3 seconds (CR-003, WF-FR-007).
  const [savedNotice, setSavedNotice] = useState<string | null>(null);
  useEffect(() => {
    if (!savedNotice) {
      return;
    }
    const timer = window.setTimeout(() => setSavedNotice(null), 3000);
    return () => window.clearTimeout(timer);
  }, [savedNotice]);

  /** Applies a change as one undo step. */
  const apply = useCallback((next: Definition) => {
    setDefinition((current) => {
      if (next === current) {
        return current;
      }
      setPast((items) => [...items.slice(-HISTORY_LIMIT + 1), current]);
      setFuture([]);
      return next;
    });
  }, []);

  const undo = () => {
    const previous = past[past.length - 1];
    if (!previous) {
      return;
    }
    setFuture((items) => [definition, ...items]);
    setPast((items) => items.slice(0, -1));
    setDefinition(previous);
  };

  const redo = () => {
    const next = future[0];
    if (!next) {
      return;
    }
    setPast((items) => [...items, definition]);
    setFuture((items) => items.slice(1));
    setDefinition(next);
  };

  // Live check by the Rust validator, shortly after each change.
  useEffect(() => {
    setChecking(true);
    let cancelled = false;
    const timer = window.setTimeout(() => {
      // The key only matters for the built-in workflow; a new one has none yet.
      checkWorkflow(definition)
        .then((next) => {
          if (!cancelled) {
            setProblems(next);
          }
        })
        .catch((cause) => {
          if (!cancelled) {
            setError(errorMessage(cause));
          }
        })
        .finally(() => {
          if (!cancelled) {
            setChecking(false);
          }
        });
    }, 250);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [definition, workflowKey]);

  // The canvas handlers read the latest state through a ref, so their identity never changes.
  const latest = useRef({
    definition,
    connectPorts: (_f: PortRef, _t: PortRef) => {},
    place: (_s: CatalogNode, _x?: number, _y?: number) => {},
    deleteSelection: () => {},
  });
  const canvasEvents = useMemo(
    () => ({
      onMoveStart: () => {
        setPast((items) => [
          ...items.slice(-HISTORY_LIMIT + 1),
          latest.current.definition,
        ]);
        setFuture([]);
      },
      onMove: (id: string, x: number, y: number) =>
        setDefinition((current) => moveNode(current, id, x, y)),
      onConnect: (from: PortRef, to: PortRef) =>
        latest.current.connectPorts(from, to),
      onDropKind: (kind: string, x: number, y: number) => {
        const spec = specOf(catalog, kind);
        if (spec && spec.status === 'AVAILABLE') {
          latest.current.place(spec, x, y);
        }
      },
      onDelete: () => latest.current.deleteSelection(),
    }),
    [catalog],
  );

  const problemNodes = useMemo(() => {
    // Each step with problems, and their messages (shown on the step and in its panel).
    const byNode = new Map<string, string[]>();
    for (const p of problems ?? []) {
      if (p.node) {
        byNode.set(p.node, [...(byNode.get(p.node) ?? []), p.message]);
      }
    }
    return byNode;
  }, [problems]);
  const problemEdges = useMemo(
    () =>
      new Set(
        (problems ?? []).flatMap((p) => (p.edge !== null ? [p.edge] : [])),
      ),
    [problems],
  );

  const selectedNode =
    selection?.kind === 'node'
      ? (definition.nodes.find((n) => n.id === selection.id) ?? null)
      : null;
  const selectedSpec = selectedNode
    ? specOf(catalog, selectedNode.type)
    : undefined;
  const selectedEdge =
    selection?.kind === 'edge'
      ? (definition.edges[selection.index] ?? null)
      : null;

  useEffect(() => {
    setIdDraft(selectedNode?.id ?? '');
  }, [selectedNode?.id]);

  // A new workflow (WF-096) can be saved as it is: nothing is stored yet.
  const unchanged = workflowKey !== null && sameDefinition(definition, saved);
  const canSave =
    !unchanged &&
    problems !== null &&
    problems.length === 0 &&
    !checking &&
    !saving;
  // A draft may still have problems: it is work in progress (CR-007).
  const draftDirty = !sameDefinition(definition, draftStored);
  // CR-019: why "Lưu" is off, in words.
  const saveBlocked = saving
    ? null
    : checking || problems === null
      ? 'Đang kiểm tra sơ đồ…'
      : problems.length > 0
        ? `Còn ${problems.length} lỗi; xem ở nút trạng thái. Lưu nháp để làm tiếp sau.`
        : unchanged
          ? `Sơ đồ chưa khác v${baseVersion}. Cột, cấu hình đối soát và bộ tiêu chí lưu trong hộp thoại của bước đã ghi đè ngay.`
          : null;
  const canSaveDraft =
    workflowKey !== null &&
    !saving &&
    (draftDirty || (draftAt === null && !sameDefinition(definition, saved)));

  const place = (spec: CatalogNode, x?: number, y?: number) => {
    let at = { x: x ?? 0, y: y ?? 0 };
    if (x === undefined || y === undefined) {
      // CR-019: "Thêm" puts the step in the middle of what is on screen, clear of steps already there.
      const center = centerRef.current?.() ?? { x: 0, y: 0 };
      at = { x: center.x - NODE_WIDTH / 2, y: center.y - 40 };
      const taken = (p: { x: number; y: number }) =>
        definition.nodes.some(
          (n) =>
            Math.abs((n.position?.x ?? 0) - p.x) < 40 &&
            Math.abs((n.position?.y ?? 0) - p.y) < 40,
        );
      for (let tries = 0; tries < 20 && taken(at); tries += 1) {
        at = { x: at.x + 40, y: at.y + 40 };
      }
    }
    const result = addNode(definition, spec, at);
    // CR-019 (owner 10/12/2026): the new step only appears on the canvas; its
    // panel and dialog open when the user picks it.
    apply(result.definition);
  };

  /** Connects two ports; completing a compare step's inputs opens its configuration. */
  const connectPorts = (from: PortRef, to: PortRef) => {
    const next = connect(definition, catalog, from, to);
    apply(next);
    // WF-077: connecting the second Excel file to a reconcile step without a set opens its configuration.
    const target = next.nodes.find((item) => item.id === to.node);
    if (
      next !== definition &&
      target?.type === TABLE_RECONCILE_KIND &&
      !textParam(target.params.set) &&
      inputSchema(next, target.id, 'left') &&
      inputSchema(next, target.id, 'right')
    ) {
      setSelection({ kind: 'node', id: target.id });
      setReconcileFor(target.id);
      return;
    }
    // WF-075: giving a check step its input without a criteria set opens its configuration.
    if (
      next !== definition &&
      target?.type === CHECK_KIND &&
      !textParam(target.params.criteria) &&
      checkSource(next, target.id)
    ) {
      setSelection({ kind: 'node', id: target.id });
      setCriteriaFor(target.id);
    }
    // CR-044 §5: the same for a classify step without classes.
    if (
      next !== definition &&
      target?.type === CLASSIFY_KIND &&
      !textParam(target.params.classification) &&
      inputSchema(next, target.id, 'table')
    ) {
      setSelection({ kind: 'node', id: target.id });
      setClassifyFor(target.id);
    }
    // CR-044 §4: and for a link step once both tables reach it.
    if (
      next !== definition &&
      target?.type === LINK_KIND &&
      !target.params.link &&
      inputSchema(next, target.id, 'left') &&
      inputSchema(next, target.id, 'right')
    ) {
      setSelection({ kind: 'node', id: target.id });
      setLinkFor(target.id);
    }
  };

  const deleteSelection = () => {
    if (selection?.kind === 'node') {
      apply(removeNode(definition, selection.id));
    } else if (selection?.kind === 'edge') {
      apply(removeEdge(definition, selection.index));
    }
    setSelection(null);
  };

  const commitId = () => {
    if (!selectedNode || idDraft === selectedNode.id) {
      return;
    }
    const next = renameNode(definition, selectedNode.id, idDraft.trim());
    if (!next) {
      setError(
        isValidId(idDraft.trim())
          ? `Mã bước “${idDraft.trim()}” đã có.`
          : 'Mã bước chỉ gồm a–z, 0–9, _ và -, tối đa 40 ký tự.',
      );
      setIdDraft(selectedNode.id);
      return;
    }
    setError(null);
    apply(next);
    setSelection({ kind: 'node', id: idDraft.trim() });
  };

  const save = async () => {
    if (!canSave) {
      return;
    }
    setSaving(true);
    setError(null);
    try {
      if (workflowKey) {
        // CR-023 §3.5: "Lưu" rewrites the version being edited; no new version.
        await overwriteWorkflowVersion(workflowKey, baseVersion, definition);
        onSaved(baseVersion, workflowKey);
      } else {
        onSaved(1, await createWorkflow(definition.name, definition));
      }
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setSaving(false);
    }
  };

  const saveDraft = async () => {
    if (!workflowKey || !canSaveDraft) {
      return;
    }
    setSaving(true);
    setError(null);
    try {
      await saveVersionDraft(workflowKey, baseVersion, definition);
      setDraftStored(definition);
      setDraftAt(new Date().toISOString());
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setSaving(false);
    }
  };

  const discardDraft = async () => {
    if (!workflowKey || draftAt === null || saving) {
      return;
    }
    setSaving(true);
    setError(null);
    try {
      await discardVersionDraft(workflowKey, baseVersion);
      setDraftAt(null);
      setDraftStored(saved);
      apply(saved);
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setSaving(false);
    }
  };

  // Owner 15/12/2026: Hủy with unsaved changes asks first (Lưu nháp keeps them).
  const [confirmCancel, setConfirmCancel] = useState(false);
  const requestCancel = () => {
    if (draftDirty) {
      setConfirmCancel(true);
    } else {
      onCancel();
    }
  };

  // Owner 14/12/2026: Ctrl+S = Lưu nháp, Ctrl+Shift+S = Lưu.
  // Owner 15/12/2026: Esc or Ctrl+W = Hủy. Not inside a step's dialog, a menu or a
  // list: those keep their own keys (Esc closes them first).
  const shortcuts = useRef({ save, saveDraft, canSave, canSaveDraft, requestCancel });
  shortcuts.current = { save, saveDraft, canSave, canSaveDraft, requestCancel };
  const mayEdit = can('workflow.edit');
  useEffect(() => {
    const onKey = (event: globalThis.KeyboardEvent) => {
      const cancelKey =
        event.key === 'Escape' ||
        ((event.ctrlKey || event.metaKey) && !event.altKey && event.code === 'KeyW');
      if (cancelKey) {
        if (
          event.defaultPrevented ||
          // A layer still fading out (data-state closed) no longer holds the keys.
          document.querySelector(
            ':is([role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"]):not([data-state="closed"])',
          )
        ) {
          return;
        }
        event.preventDefault();
        shortcuts.current.requestCancel();
        return;
      }
      if (
        !(event.ctrlKey || event.metaKey) ||
        event.altKey ||
        event.code !== 'KeyS' ||
        (event.target as HTMLElement | null)?.closest('[role="dialog"]')
      ) {
        return;
      }
      event.preventDefault();
      const now = shortcuts.current;
      if (!mayEdit) {
        return;
      }
      if (event.shiftKey) {
        if (now.canSave) {
          void now.save();
        }
      } else if (now.canSaveDraft) {
        void now.saveDraft();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [mayEdit]);

  const handleKeys = (event: KeyboardEvent<HTMLDivElement>) => {
    const target = event.target as HTMLElement;
    if (target.closest('input, select, textarea')) {
      return;
    }
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'z') {
      event.preventDefault();
      if (event.shiftKey) {
        redo();
      } else {
        undo();
      }
    } else if (
      (event.ctrlKey || event.metaKey) &&
      event.key.toLowerCase() === 'y'
    ) {
      event.preventDefault();
      redo();
    } else if (
      (event.key === 'Delete' || event.key === 'Backspace') &&
      selection?.kind === 'edge'
    ) {
      event.preventDefault();
      deleteSelection();
    }
  };

  const dataLabel = (type: string | null) =>
    type
      ? (catalog.dataTypes.find((item) => item.type === type)?.label ?? type)
      : 'Dữ liệu theo loại tệp';

  const families = useMemo(() => {
    const groups = new Map<string, CatalogNode[]>();
    // CR-023: legacy steps (Gộp / Lưu) still open in old versions but are not offered.
    for (const spec of catalog.nodes.filter((s) => s.status !== 'LEGACY')) {
      const family = spec.kind.split('.')[0] ?? '';
      groups.set(family, [...(groups.get(family) ?? []), spec]);
    }
    return [...groups.entries()];
  }, [catalog]);

  const nameOf = (id: string) => {
    const found = definition.nodes.find((n) => n.id === id);
    return found ? stepName(found, catalog) : id;
  };
  latest.current = { definition, connectPorts, place, deleteSelection };

  const portOf = (ref: PortRef) => {
    const found = definition.nodes.find((n) => n.id === ref.node);
    return found ? portLabel(found, ref.port, catalog) : ref.port;
  };
  const branchOf = (ref: PortRef) => {
    const from = definition.nodes.find((n) => n.id === ref.node);
    return from && outputsOf(catalog, from).find((p) => p.name === ref.port)?.label;
  };
  /** One end of a connection, in words or in codes. */
  const endText = (ref: PortRef) =>
    technical.on ? `${ref.node}.${ref.port}` : nameOf(ref.node);

  return (
    <div
      className='wf-editor'
      onKeyDown={(event) => {
        if (event.key === 'Escape' && helpOpen) {
          return;
        }
        handleKeys(event);
      }}
    >
      {savedNotice && (
        <Alert
          className='mt-4 border-in-line bg-in-wash text-in-text'
          role='status'
        >
          <AlertTitle>Đã lưu</AlertTitle>
          <AlertDescription>{savedNotice}</AlertDescription>
        </Alert>
      )}
      {/* WF-163 (CR-015 §5.4): one bar on top; palette, canvas, inspector below. */}
      <div
        className='wf-detail-bar wf-save'
        role='group'
        aria-label='Lưu sơ đồ'
      >
        {/* CR-019: the workflow's name on the bar; name and description in a dialog. */}
        <h2
          id='wf-edit-title'
          className='wf-editor-title'
          title={definition.name}
        >
          {definition.name || 'Chưa đặt tên'}
        </h2>
        <Button
          variant='outline'
          onClick={() => setNaming(true)}
          aria-label='Sửa tên và mô tả'
          title='Sửa tên và mô tả'
        >
          <Pencil
            size={16}
            aria-hidden
          />
        </Button>
        <span className='muted wf-editor-context'>{context}</span>
        <Popover
          open={problemsOpen}
          onOpenChange={setProblemsOpen}
        >
          <PopoverTrigger asChild>
            <Button
              variant='ghost'
              className='h-auto rounded-full p-0 hover:bg-transparent'
              aria-label='Kiểm tra sơ đồ'
              title='Xem kết quả kiểm tra sơ đồ'
            >
              {checking || problems === null ? (
                <span
                  className='check-state'
                  role='status'
                >
                  Đang kiểm tra…
                </span>
              ) : (
                <CheckState problems={problems.length} />
              )}
            </Button>
          </PopoverTrigger>
          <PopoverContent
            className='wf-popover wf-problems'
            align='start'
            aria-labelledby='wf-problems-title'
          >
            <h3 id='wf-problems-title'>Kiểm tra sơ đồ</h3>
            {problems && problems.length > 0 ? (
              <ul>
                {problems.map((problem, index) => {
                  const text = technical.on
                    ? problem.message
                    : problemText(problem, definition.nodes, catalog);
                  return (
                    <li key={`${problem.code}-${index}`}>
                      {technical.on && (
                        <>
                          <code>{problem.code}</code>{' '}
                        </>
                      )}
                      {problem.node || problem.edge !== null ? (
                        <button
                          type='button'
                          className='link-button'
                          onClick={() => {
                            setProblemsOpen(false);
                            setSelection(
                              problem.node
                                ? { kind: 'node', id: problem.node }
                                : { kind: 'edge', index: problem.edge ?? 0 },
                            );
                          }}
                        >
                          {text}
                        </button>
                      ) : (
                        text
                      )}
                    </li>
                  );
                })}
              </ul>
            ) : (
              <p className='muted'>
                Không có lỗi.{unchanged ? ' Chưa có thay đổi nào.' : ''}
              </p>
            )}
          </PopoverContent>
        </Popover>
        <Button
          variant='outline'
          onClick={undo}
          disabled={past.length === 0}
          aria-label='Hoàn tác'
          title='Hoàn tác (Ctrl+Z)'
        >
          <Undo2
            size={16}
            aria-hidden
          />
        </Button>
        <Button
          variant='outline'
          onClick={redo}
          disabled={future.length === 0}
          aria-label='Làm lại'
          title='Làm lại (Ctrl+Y)'
        >
          <Redo2
            size={16}
            aria-hidden
          />
        </Button>
        <Popover
          open={helpOpen}
          onOpenChange={setHelpOpen}
        >
          <PopoverTrigger asChild>
            <Button
              variant='outline'
              aria-label='Giải thích'
              title='Giải thích'
            >
              <CircleHelp
                size={16}
                aria-hidden
              />
            </Button>
          </PopoverTrigger>
          <PopoverContent
            className='wf-popover'
            align='end'
            aria-labelledby='wf-help-title'
          >
            <Button
              variant='ghost'
              size='icon-sm'
              className='absolute top-2 right-2'
              aria-label='Đóng giải thích'
              onClick={() => setHelpOpen(false)}
            >
              <X />
            </Button>
            <h3 id='wf-help-title'>Cách sửa sơ đồ</h3>
            <ul>
              <li>
                <strong>Thêm bước:</strong> kéo một bước từ “Danh mục bước” bên
                trái vào sơ đồ, hoặc bấm “Thêm” để đặt bước vào giữa màn hình.
              </li>
              <li>
                <strong>Di chuyển sơ đồ:</strong> kéo chỗ trống trên sơ đồ, hoặc
                cuộn bằng bàn di chuột.
              </li>
              <li>
                <strong>Nối hai bước:</strong> kéo từ chấm bên phải của một bước
                tới chấm bên trái của bước khác. Chỉ nối được khi cùng loại dữ
                liệu.
              </li>
              <li>
                <strong>Xem và sửa một bước:</strong> bấm vào bước; khung thuộc
                tính hiện bên phải.
              </li>
              <li>
                <strong>Bàn phím:</strong> Tab để tới từng bước, phím mũi tên để
                dời (giữ Shift để dời xa hơn), Delete để xóa, Ctrl+Z / Ctrl+Y để
                hoàn tác / làm lại.
              </li>
              <li>
                <strong>Nối bằng bàn phím:</strong> chọn bước, ở mục “Gửi dữ
                liệu” chọn bước nhận trong danh sách “Nối tới…” rồi bấm “Nối”.
              </li>
              <li>
                <strong>Chạy thử:</strong> chạy bản đang sửa trên tệp thật để
                xem kết quả; không lưu gì.
              </li>
              <li>
                <strong>Lưu:</strong> “Lưu nháp” giữ bản đang sửa (còn lỗi vẫn
                lưu được). “Lưu” ghi đè quy trình. Lần chạy cũ trong Lịch
                sử giữ bản riêng nên không đổi.
              </li>
            </ul>
          </PopoverContent>
        </Popover>
        <TechnicalToggle
          allowed={technical.allowed}
          on={technical.on}
          onChange={technical.setOn}
        />
        <span className='wf-tools-gap' />
        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              variant='outline'
              size='icon'
              aria-label='Chạy thử'
              disabled={checking || problems === null || !can('workflow.run')}
              onClick={() => setTrialOpen(true)}
            >
              <Play aria-hidden />
            </Button>
          </TooltipTrigger>
          <TooltipContent>
            Chạy thử: chạy bản đang sửa trên tệp thật; không lưu kết quả
          </TooltipContent>
        </Tooltip>
        {/* Owner 15/12/2026: Lưu and Hủy live in this menu only, with their keys. */}
        <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button
                variant='outline'
                size='icon'
                aria-label='Thao tác với bản đang sửa'
                title={saving ? 'Đang lưu…' : (saveBlocked ?? 'Lưu, lưu nháp, hủy')}
              >
                <Ellipsis />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent
              align='end'
              className='min-w-56'
            >
              <DropdownMenuItem
                disabled={!canSave || !can('workflow.edit')}
                aria-keyshortcuts='Control+Shift+S'
                onSelect={() => void save()}
              >
                <Save /> Lưu
                <DropdownMenuShortcut aria-hidden>
                  Ctrl+Shift+S
                </DropdownMenuShortcut>
              </DropdownMenuItem>
              {workflowKey !== null && (
                <>
              <DropdownMenuItem
                disabled={!canSaveDraft || !can('workflow.edit')}
                aria-keyshortcuts='Control+S'
                onSelect={() => void saveDraft()}
              >
                <Save /> Lưu nháp
                <DropdownMenuShortcut aria-hidden>Ctrl+S</DropdownMenuShortcut>
              </DropdownMenuItem>
              <DropdownMenuItem
                disabled={draftAt === null || saving}
                onSelect={() => void discardDraft()}
              >
                <Trash2 /> Bỏ bản nháp
              </DropdownMenuItem>
                </>
              )}
              <DropdownMenuSeparator />
              <DropdownMenuItem
                variant='destructive'
                aria-keyshortcuts='Escape Control+W'
                onSelect={requestCancel}
              >
                <X /> Hủy
                <DropdownMenuShortcut aria-hidden>Esc · Ctrl+W</DropdownMenuShortcut>
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        <ConfirmDialog
          open={confirmCancel}
          onOpenChange={setConfirmCancel}
          title='Hủy các thay đổi chưa lưu?'
          confirmLabel='Hủy'
          onConfirm={onCancel}
        >
          Sơ đồ có thay đổi chưa lưu. Hủy thì các thay đổi đó mất; muốn giữ
          để làm tiếp thì Đóng rồi chọn Lưu nháp (Ctrl+S).
        </ConfirmDialog>

        <AccountButton />
      </div>

      <div
        className={`wf-stage wf-editor-stage${paletteOpen ? '' : ' no-palette'}${inspectorOpen ? '' : ' no-inspector'}`}
      >
        {listDrag?.moved && (
          <div
            className='wf-palette-ghost'
            style={{ left: listDrag.x, top: listDrag.y }}
            aria-hidden='true'
          >
            {listDrag.label}
          </div>
        )}
        <aside
          id='wf-palette'
          className='wf-palette'
          aria-label='Danh mục bước'
          hidden={!paletteOpen}
        >
          <p className='wf-hint muted'>
            Kéo một bước vào sơ đồ, hoặc bấm “Thêm”.
          </p>
          {families.map(([family, specs]) => (
            <section key={family}>
              <h4>{familyLabels[family] ?? family}</h4>
              <ul>
                {specs.map((spec) => {
                  const available = spec.status === 'AVAILABLE';
                  return (
                    <li
                      key={spec.kind}
                      className={`wf-palette-item${available ? '' : ' is-reserved'}`}
                      onPointerDown={(event) => {
                        if (
                          !available ||
                          event.button !== 0 ||
                          (event.target as Element).closest('button')
                        ) {
                          return;
                        }
                        event.preventDefault();
                        setListDrag({
                          kind: spec.kind,
                          label: spec.label,
                          x: event.clientX,
                          y: event.clientY,
                          moved: false,
                        });
                      }}
                    >
                      <span className='wf-palette-name'>
                        {spec.label}
                        {!available && <small> · chưa dùng được</small>}
                        {technical.on && (
                          <code className='wf-palette-kind'>{spec.kind}</code>
                        )}
                      </span>
                      <StepGuide kind={spec.kind} />
                      <button
                        type='button'
                        className='link-button'
                        disabled={!available}
                        onClick={() => place(spec)}
                        aria-label={`Thêm bước ${spec.label}`}
                      >
                        Thêm
                      </button>
                    </li>
                  );
                })}
              </ul>
            </section>
          ))}
        </aside>

        <div className='wf-editor-canvas'>
          {/* CR-019: the step list's tab sits on the canvas's top-left edge, so it rides along the list when open. */}
          <button
            type='button'
            className='wf-palette-tab'
            onClick={() => setPaletteOpen((open) => !open)}
            aria-expanded={paletteOpen}
            aria-controls='wf-palette'
            aria-label={
              paletteOpen ? 'Thu gọn danh mục bước' : 'Mở danh mục bước'
            }
            title={paletteOpen ? 'Thu gọn danh mục bước' : 'Mở danh mục bước'}
          >
            {paletteOpen ? (
              <ChevronsLeft
                size={16}
                aria-hidden
              />
            ) : (
              <ChevronsRight
                size={16}
                aria-hidden
              />
            )}
          </button>
          <WorkflowCanvas
            definition={definition}
            catalog={catalog}
            selection={selection}
            problemNodes={problemNodes}
            problemEdges={problemEdges}
            technical={technical.on}
            onSelect={(next, open) => {
              setSelection(next);
              // Only a deliberate pick shows the properties; dragging a step or a wire does not.
              if (next && open) {
                setInspectorOpen(true);
              }
            }}
            // One undo entry per drag (or per arrow-key nudge), taken at its start.
            onMoveStart={canvasEvents.onMoveStart}
            onMove={canvasEvents.onMove}
            onConnect={canvasEvents.onConnect}
            onDropKind={canvasEvents.onDropKind}
            onDelete={canvasEvents.onDelete}
            zoom={zoom}
            onZoom={setZoom}
            centerRef={centerRef}
            dropRef={dropRef}
          />
          <ZoomControls
            zoom={zoom}
            onChange={setZoom}
          />
        </div>

        <aside
          id='wf-inspector'
          className='wf-inspector'
          aria-label='Thuộc tính'
          hidden={!inspectorOpen}
        >
          {selectedNode || selectedEdge ? (
            <div className='wf-inspector-part'>
              <button
                type='button'
                className='wf-close'
                aria-label='Đóng thuộc tính'
                onClick={() => {
                  setSelection(null);
                  setInspectorOpen(false);
                }}
              >
                <X
                  size={16}
                  aria-hidden
                />
              </button>
              {selectedNode ? (
                <>
                  <h3 className='step-title'>
                    {stepName(selectedNode, catalog)}
                    <StepGuide kind={selectedNode.type} />
                  </h3>
                  {technical.on && (
                    <p className='wf-node-kind'>
                      <code>{selectedNode.type}</code>
                    </p>
                  )}
                  {problemNodes.has(selectedNode.id) && (
                    <Alert
                      className='wf-node-problems mt-4'
                      variant='destructive'
                      role='status'
                    >
                      <AlertTitle>Bước này còn lỗi:</AlertTitle>
                      <AlertDescription>
                        <ul>
                          {problemNodes.get(selectedNode.id)!.map((message) => (
                            <li key={message}>{message}</li>
                          ))}
                        </ul>
                      </AlertDescription>
                    </Alert>
                  )}
                  {readsWorkbook(selectedNode.type) && (
                    <>
                      <Button
                        variant='outline'
                        className='mt-1 mb-2.5'
                        onClick={() => setSchemaFor(selectedNode.id)}
                      >
                        Khai báo cột…
                      </Button>
                      <p className='finding-sub'>
                        {typeof selectedNode.params.schema === 'string' &&
                        selectedNode.params.schema
                          ? `Dùng khai báo “${usedName(selectedNode)}”.`
                          : 'Chưa khai báo cột cho tệp này.'}
                      </p>
                      {/* CR-042 §4: keeps the declaration and every connection. */}
                      {selectedNode.type !== FILES_KIND && <Button
                        variant='outline'
                        className='mb-2.5'
                        onClick={() =>
                          apply({
                            ...definition,
                            // A file step has no "Kết quả" port.
                            edges: definition.edges.filter(
                              (e) =>
                                e.from.node !== selectedNode.id ||
                                e.from.port === 'table',
                            ),
                            nodes: definition.nodes.map((n) =>
                              n.id === selectedNode.id
                                ? {
                                    ...n,
                                    type:
                                      n.type === EXCEL_KIND
                                        ? FOLDER_KIND
                                        : EXCEL_KIND,
                                    // Only what both kinds take (CR-044: a folder has more).
                                    params: Object.fromEntries(
                                      Object.entries(n.params).filter(([name]) =>
                                        SCHEMA_PARAMS.includes(name),
                                      ),
                                    ),
                                  }
                                : n,
                            ),
                          })
                        }
                      >
                        {selectedNode.type === EXCEL_KIND
                          ? 'Đổi sang Thư mục Excel'
                          : 'Đổi sang Tệp Excel'}
                      </Button>}
                      {selectedNode.type === FOLDER_KIND && !technical.on && (
                        <FolderModeFields
                          key={selectedNode.id}
                          params={selectedNode.params}
                          onChange={(params) =>
                            apply({
                              ...definition,
                              nodes: definition.nodes.map((n) =>
                                n.id === selectedNode.id ? { ...n, params } : n,
                              ),
                            })
                          }
                        />
                      )}
                    </>
                  )}
                  {selectedNode.type === TABLE_RECONCILE_KIND && (
                    <>
                      <Button
                        variant='outline'
                        className='mt-1 mb-2.5'
                        onClick={() => setReconcileFor(selectedNode.id)}
                      >
                        Cấu hình đối soát…
                      </Button>
                      <p className='finding-sub'>
                        {!inputSchema(definition, selectedNode.id, 'left') ||
                        !inputSchema(definition, selectedNode.id, 'right')
                          ? 'Nối hai bước Tệp Excel đã khai báo cột vào bước này.'
                          : textParam(selectedNode.params.set)
                            ? `Dùng cấu hình “${usedName(selectedNode)}”.`
                            : 'Chưa có cấu hình đối soát.'}
                      </p>
                    </>
                  )}
                  {selectedNode.type === COMBINE_KIND && !technical.on && (
                    <CombinePanel
                      definition={definition}
                      nodeId={selectedNode.id}
                      onChange={(params) =>
                        apply({
                          ...definition,
                          nodes: definition.nodes.map((n) =>
                            n.id === selectedNode.id ? { ...n, params } : n,
                          ),
                        })
                      }
                    />
                  )}
                  {selectedNode.type === FILTER_KIND && !technical.on && (
                    <TableFilterPanel
                      definition={definition}
                      nodeId={selectedNode.id}
                      technical={technical.on}
                      onChange={(params) =>
                        apply({
                          ...definition,
                          nodes: definition.nodes.map((n) =>
                            n.id === selectedNode.id ? { ...n, params } : n,
                          ),
                        })
                      }
                    />
                  )}
                  {selectedNode.type === GROUP_KIND && !technical.on && (
                    <TableGroupPanel
                      definition={definition}
                      nodeId={selectedNode.id}
                      technical={technical.on}
                      unlisted={unlisted[selectedNode.id] ?? []}
                      onChange={(params) =>
                        apply({
                          ...definition,
                          nodes: definition.nodes.map((n) =>
                            n.id === selectedNode.id ? { ...n, params } : n,
                          ),
                        })
                      }
                    />
                  )}
                  {selectedNode.type === TOTALS_KIND && (
                    <TableTotalsPanel
                      definition={definition}
                      nodeId={selectedNode.id}
                      onChange={(params) =>
                        apply({
                          ...definition,
                          nodes: definition.nodes.map((n) =>
                            n.id === selectedNode.id ? { ...n, params } : n,
                          ),
                        })
                      }
                    />
                  )}
                  {selectedNode.type === CHECK_KIND && (
                    <>
                      <Button
                        variant='outline'
                        className='mt-1 mb-2.5'
                        onClick={() => setCriteriaFor(selectedNode.id)}
                      >
                        Bộ tiêu chí…
                      </Button>
                      <p className='finding-sub'>
                        {!checkSource(definition, selectedNode.id)
                          ? 'Nối đúng một: Tệp Excel đã khai báo cột, bước Tính tổng, hoặc bước Đối soát đã có cấu hình.'
                          : textParam(selectedNode.params.criteria)
                            ? `Dùng bộ tiêu chí “${usedName(selectedNode)}”.`
                            : 'Chưa có bộ tiêu chí.'}
                      </p>
                    </>
                  )}
                  {selectedNode.type === CLASSIFY_KIND && (
                    <>
                      <Button
                        variant='outline'
                        className='mt-1 mb-2.5'
                        onClick={() => setClassifyFor(selectedNode.id)}
                      >
                        Các loại…
                      </Button>
                      <p className='finding-sub'>
                        {!inputSchema(definition, selectedNode.id, 'table')
                          ? 'Nối một Tệp Excel đã khai báo cột (hoặc Lọc dòng, Gom dòng, Phân loại) vào bước này.'
                          : textParam(selectedNode.params.classification)
                            ? `Ghi loại vào cột “${usedName(selectedNode)}”.`
                            : 'Chưa có loại nào.'}
                      </p>
                    </>
                  )}
                  {selectedNode.type === LINK_KIND && (
                    <>
                      <Button
                        variant='outline'
                        className='mt-1 mb-2.5'
                        onClick={() => setLinkFor(selectedNode.id)}
                      >
                        Cách ghép…
                      </Button>
                      <p className='finding-sub'>
                        {!inputSchema(definition, selectedNode.id, 'left') ||
                        !inputSchema(definition, selectedNode.id, 'right')
                          ? 'Nối hai bảng đã khai báo cột vào cổng trái và cổng phải.'
                          : linkDraft(selectedNode.params)
                            ? `Ghép vào “${linkDraft(selectedNode.params)!.name}”.`
                            : 'Chưa có cách ghép.'}
                      </p>
                    </>
                  )}
                  {technical.on && (
                    <Field>
                      <FieldLabel htmlFor={`${id}-step-id`}>Mã bước</FieldLabel>
                      <Input
                        id={`${id}-step-id`}
                        type='text'
                        value={idDraft}
                        maxLength={40}
                        onChange={(event) => setIdDraft(event.target.value)}
                        onBlur={commitId}
                        onKeyDown={(event) => {
                          if (event.key === 'Enter') {
                            commitId();
                          }
                        }}
                      />
                    </Field>
                  )}
                  {selectedSpec?.params
                    .filter(
                      (param) =>
                        technical.on ||
                        (!(
                          (readsWorkbook(selectedNode.type) &&
                            SCHEMA_PARAMS.includes(param.name)) ||
                          (selectedNode.type === TABLE_RECONCILE_KIND &&
                            SET_PARAMS.includes(param.name)) ||
                          (selectedNode.type === CHECK_KIND &&
                            CRITERIA_PARAMS.includes(param.name)) ||
                          selectedNode.type === FOLDER_KIND ||
                          selectedNode.type === COMBINE_KIND ||
                          selectedNode.type === FILTER_KIND ||
                          selectedNode.type === GROUP_KIND ||
                          selectedNode.type === CLASSIFY_KIND ||
                          selectedNode.type === LINK_KIND
                        ) &&
                          // CR-034: set in the step's dialog only, technical view too.
                          selectedNode.type !== TOTALS_KIND &&
                          // CR-038: "Bảng" has its own picker below, technical view keeps the text.
                          !(
                            TABLE_PARAMS.includes(param.name) && !technical.on
                          )),
                    )
                    .map((param) => (
                      <ParamField
                        key={param.name}
                        param={param}
                        technical={technical.on}
                        value={selectedNode.params[param.name]}
                        onChange={(value) =>
                          apply(
                            setParam(
                              definition,
                              selectedNode.id,
                              param.name,
                              value,
                            ),
                          )
                        }
                      />
                    ))}

                  {selectedSpec && !technical.on && (
                    <TablePickers
                      // Read the schemas again per step: one may have been saved meanwhile.
                      key={selectedNode.id}
                      definition={definition}
                      nodeId={selectedNode.id}
                      ports={selectedSpec.params
                        .filter((param) => TABLE_PARAMS.includes(param.name))
                        .map((param) =>
                          param.name === 'left_table'
                            ? 'left'
                            : param.name === 'right_table'
                              ? 'right'
                              : 'table',
                        )}
                      onChange={(name, value) =>
                        apply(
                          setParam(definition, selectedNode.id, name, value),
                        )
                      }
                    />
                  )}

                  {selectedSpec && selectedSpec.inputs.length > 0 && (
                    <div className='wf-ports'>
                      <h4>Nhận dữ liệu</h4>
                      {selectedSpec.inputs.map((port) => {
                        const incoming = definition.edges
                          .map((edge, index) => ({ edge, index }))
                          .filter(
                            ({ edge }) =>
                              edge.to.node === selectedNode.id &&
                              edge.to.port === port.name,
                          );
                        return (
                          <div
                            key={port.name}
                            className='wf-port-row'
                          >
                            <span>
                              {technical.on && (
                                <>
                                  <code>{port.name}</code> ·{' '}
                                </>
                              )}
                              {portLabel(selectedNode, port.name, catalog)}
                              {port.required && ' · bắt buộc'}
                            </span>
                            {incoming.length === 0 ? (
                              <span className='muted'>chưa nối</span>
                            ) : (
                              incoming.map(({ edge, index }) => (
                                <span
                                  key={index}
                                  className='wf-link'
                                >
                                  từ {endText(edge.from)}{' '}
                                  <button
                                    type='button'
                                    className='link-button'
                                    onClick={() =>
                                      apply(removeEdge(definition, index))
                                    }
                                  >
                                    Gỡ
                                  </button>
                                </span>
                              ))
                            )}
                          </div>
                        );
                      })}
                    </div>
                  )}

                  {selectedNode && outputsOf(catalog, selectedNode).length > 0 && (
                    <div className='wf-ports'>
                      <h4>Gửi dữ liệu</h4>
                      {outputsOf(catalog, selectedNode).map((port) => (
                        <OutputRow
                          key={port.name}
                          label={
                            technical.on
                              ? `${port.name} · ${dataLabel(portType(port, selectedNode.params))}`
                              : portLabel(selectedNode, port.name, catalog)
                          }
                          targets={compatibleTargets(definition, catalog, {
                            node: selectedNode.id,
                            port: port.name,
                          }).map((target) => ({
                            ...target,
                            label: technical.on
                              ? `${target.node}.${target.port}`
                              : `${nameOf(target.node)} · ${portOf(target)}`,
                          }))}
                          connected={definition.edges
                            .filter(
                              (edge) =>
                                edge.from.node === selectedNode.id &&
                                edge.from.port === port.name,
                            )
                            .map((edge) => ({
                              key: `${edge.to.node}.${edge.to.port}`,
                              text: endText(edge.to),
                            }))}
                          onConnect={(to) =>
                            connectPorts(
                              { node: selectedNode.id, port: port.name },
                              to,
                            )
                          }
                        />
                      ))}
                    </div>
                  )}

                  <Button
                    variant='outline'
                    className='mt-3.5 text-out-text'
                    onClick={deleteSelection}
                  >
                    Xóa bước này
                  </Button>
                </>
              ) : selectedEdge ? (
                <>
                  <h3>Đường nối</h3>
                  <p>
                    Từ <strong>{nameOf(selectedEdge.from.node)}</strong> tới{' '}
                    <strong>{nameOf(selectedEdge.to.node)}</strong>, mang dữ
                    liệu “{portOf(selectedEdge.from)}”.
                  </p>
                  {technical.on && (
                    <p>
                      <code>
                        {selectedEdge.from.node}.{selectedEdge.from.port} →{' '}
                        {selectedEdge.to.node}.{selectedEdge.to.port}
                      </code>
                    </p>
                  )}
                  <Button
                    variant='outline'
                    className='mt-3.5 text-out-text'
                    onClick={deleteSelection}
                  >
                    Gỡ đường nối
                  </Button>
                </>
              ) : null}
            </div>
          ) : (
            <section
              className='wf-inspector-part'
              aria-labelledby='wf-workflow-props'
            >
              <button
                type='button'
                className='wf-close'
                aria-label='Đóng khung thuộc tính'
                onClick={() => setInspectorOpen(false)}
              >
                <X
                  size={16}
                  aria-hidden
                />
              </button>
              <h3 id='wf-workflow-props'>Thuộc tính</h3>
              <p className='muted'>
                Bấm một bước hoặc một đường nối để xem và sửa.
              </p>
              {saveBlocked && !checking && problems !== null && (
                <p className='finding-sub'>
                  <strong>Chưa lưu được:</strong> {saveBlocked}
                </p>
              )}
            </section>
          )}

          <p className='muted wf-hint wf-save-hint'>
            {workflowKey === null
              ? 'Quy trình mới: bấm Lưu để tạo v1; bấm Hủy thì không lưu gì.'
              : `Sửa v${baseVersion}. Lưu nháp: giữ bản đang sửa, chưa dùng khi chạy. Lưu: ghi đè v${baseVersion}.`}
            {draftAt !== null &&
              ` Bản nháp lưu lúc ${new Date(draftAt).toLocaleString('vi-VN')}${draftDirty ? ' · có thay đổi chưa lưu' : ''}.`}
          </p>
        </aside>

        {naming && (
          <NameDialog
            name={definition.name}
            description={definition.description ?? ''}
            onClose={() => setNaming(false)}
            onSave={(name, description) => {
              const { description: _old, ...rest } = definition;
              apply(
                description
                  ? { ...rest, name, description }
                  : { ...rest, name },
              );
              setNaming(false);
            }}
          />
        )}

        {trialOpen && (
          <RunWorkflowModal
            workflowKey={workflowKey ?? ''}
            version={baseVersion}
            draft={definition}
            nodes={definition.nodes.map((node) => ({
              id: node.id,
              kind: node.type,
              label: stepName(node, catalog),
              description: '',
              isRule: false,
              params: node.params,
              x: node.position?.x ?? null,
              y: node.position?.y ?? null,
            }))}
            edges={definition.edges.map((edge) => ({
              fromNode: edge.from.node,
              fromPort: edge.from.port,
              toNode: edge.to.node,
              toPort: edge.to.port,
              dataLabel: '',
              branch: branchOf(edge.from),
            }))}
            onClose={() => setTrialOpen(false)}
            onOpenRun={() => undefined}
            onTrial={(run) =>
              setUnlisted(
                Object.fromEntries(
                  (run.filters ?? []).filter((t) => (t.port ?? 'table') === 'table').map((t) => [t.nodeId, (t.issues ?? []).flatMap((i) => i.values ?? [])]),
                ),
              )
            }
          />
        )}

        {schemaFor &&
          definition.nodes.some((node) => node.id === schemaFor) && (
            <SourceSchemaModal
              stepTitle={nameOf(schemaFor)}
              schemaKey={(() => {
                const value = definition.nodes.find(
                  (node) => node.id === schemaFor,
                )?.params.schema;
                return typeof value === 'string' && value ? value : null;
              })()}
              onSaved={(saved) => {
                apply(setParam(definition, schemaFor, 'schema', saved.key));
                setSchemaFor(null);
                setSavedNotice(
                  `Đã lưu khai báo cột “${saved.definition.name}” v${saved.version}; dùng ngay cho lần chạy sau.`,
                );
              }}
              onClose={() => setSchemaFor(null)}
            />
          )}

        {reconcileFor &&
          definition.nodes.some((node) => node.id === reconcileFor) && (
            <TableReconcileModal
              stepTitle={nameOf(reconcileFor)}
              setKey={textParam(
                definition.nodes.find((node) => node.id === reconcileFor)
                  ?.params.set,
              )}
              leftSchemaKey={inputSchema(definition, reconcileFor, 'left')}
              rightSchemaKey={inputSchema(definition, reconcileFor, 'right')}
              leftSteps={
                tableSource(definition, reconcileFor, 'left')?.steps ?? []
              }
              rightSteps={
                tableSource(definition, reconcileFor, 'right')?.steps ?? []
              }
              onSaved={(saved) => {
                apply(setParam(definition, reconcileFor, 'set', saved.key));
                setReconcileFor(null);
                setSavedNotice(
                  `Đã lưu cấu hình đối soát v${saved.version}; dùng ngay cho lần chạy sau.`,
                );
              }}
              onOpenSchema={(schemaKey) => {
                const source = definition.nodes.find(
                  (node) =>
                    readsWorkbook(node.type) &&
                    node.params.schema === schemaKey,
                );
                if (source) {
                  setReconcileFor(null);
                  setSchemaFor(source.id);
                }
              }}
              onClose={() => setReconcileFor(null)}
            />
          )}

        {criteriaFor &&
          definition.nodes.some((node) => node.id === criteriaFor) && (
            <CriteriaModal
              stepTitle={nameOf(criteriaFor)}
              criteriaKey={textParam(
                definition.nodes.find((node) => node.id === criteriaFor)?.params
                  .criteria,
              )}
              groups={rowGroupsOf(
                definition.nodes.find((node) => node.id === criteriaFor)?.params,
              )}
              source={checkSource(definition, criteriaFor)}
              onSaved={(saved, groups) => {
                apply(
                  withRowGroups(
                    setParam(definition, criteriaFor, 'criteria', saved.key),
                    criteriaFor,
                    groups,
                  ),
                );
                setCriteriaFor(null);
                setSavedNotice(
                  `Đã lưu bộ tiêu chí v${saved.version}; dùng ngay cho lần chạy sau.`,
                );
              }}
              onClose={() => setCriteriaFor(null)}
            />
          )}

        {classifyFor &&
          definition.nodes.some((node) => node.id === classifyFor) && (
            <ClassifyModal
              definition={definition}
              nodeId={classifyFor}
              stepTitle={nameOf(classifyFor)}
              stepLabel={(node) => {
                const used = usedName(node);
                return used ? `${nameOf(node.id)} “${used}”` : nameOf(node.id);
              }}
              onSave={(params) => {
                apply(withClasses(definition, classifyFor, params));
                setClassifyFor(null);
              }}
              onClose={() => setClassifyFor(null)}
            />
          )}

        {linkFor && definition.nodes.some((node) => node.id === linkFor) && (
          <LinkModal
            definition={definition}
            nodeId={linkFor}
            stepTitle={nameOf(linkFor)}
            stepLabel={(step) => {
              const node = definition.nodes.find((n) => n.id === step);
              return (node && usedName(node)) || nameOf(step);
            }}
            onSave={(params) => {
              apply({
                ...definition,
                nodes: definition.nodes.map((n) =>
                  n.id === linkFor ? { ...n, params } : n,
                ),
              });
              setLinkFor(null);
            }}
            onClose={() => setLinkFor(null)}
          />
        )}
      </div>
    </div>
  );
}

function ParamField({
  param,
  value,
  technical,
  onChange,
}: {
  param: CatalogParam;
  value: unknown;
  technical: boolean;
  onChange: (value: unknown) => void;
}) {
  const label = `${param.label}${param.required ? ' *' : ''}`;
  const id = useId();
  if (param.kind.kind === 'color') {
    return (
      <Field orientation='horizontal'>
        <FieldLabel htmlFor={id}>{label}</FieldLabel>
        <Input
          id={id}
          type='color'
          className='w-16 cursor-pointer p-1'
          value={typeof value === 'string' ? value : param.kind.default}
          onChange={(event) => onChange(event.target.value)}
        />
      </Field>
    );
  }
  if (param.kind.kind === 'choice' && param.kind.options.includes('report')) {
    // CR-042 §5: "Xuất Excel" picks its kind of file on tabs.
    const mode = typeof value === 'string' ? value : param.kind.options[0];
    return (
      <Field>
        <FieldLabel>{label}</FieldLabel>
        <Tabs value={mode} onValueChange={onChange}>
          <TabsList aria-label={param.label}>
            {param.kind.options.map((option) => (
              <TabsTrigger key={option} value={option}>
                {paramValueText(param.name, option)}
              </TabsTrigger>
            ))}
          </TabsList>
        </Tabs>
        <p className='muted'>
          {mode === 'copy'
            ? 'Mỗi tệp đã nạp có một bản sao giữ nguyên vị trí ô, dòng có kết quả được tô màu. Tệp gốc không bị sửa.'
            : 'Một tệp gồm danh sách kết quả và dữ liệu đã nạp, thêm cột Mức độ và Ghi chú.'}
        </p>
      </Field>
    );
  }
  if (param.kind.kind === 'choice') {
    return (
      <Field>
        <FieldLabel htmlFor={id}>{label}</FieldLabel>
        <Select
          id={id}
          value={typeof value === 'string' ? value : ''}
          onChange={(event) => onChange(event.target.value || undefined)}
        >
          {!param.required && <option value=''>(mặc định)</option>}
          {param.kind.options.map((option) => (
            <option
              key={option}
              value={option}
            >
              {technical ? option : paramValueText(param.name, option)}
            </option>
          ))}
        </Select>
      </Field>
    );
  }
  if (param.kind.kind === 'list') {
    // Technical view only ("Lọc bảng" has its own panel): one item per line.
    const items = Array.isArray(value)
      ? value.filter((item): item is string => typeof item === 'string')
      : [];
    return (
      <Field>
        <FieldLabel htmlFor={id}>{label}</FieldLabel>
        <Textarea
          id={id}
          rows={3}
          defaultValue={items.join('\n')}
          onBlur={(event) => {
            const next = event.target.value
              .split('\n')
              .map((v) => v.trim())
              .filter(Boolean);
            onChange(next.length > 0 ? next : undefined);
          }}
        />
      </Field>
    );
  }
  if (param.kind.kind === 'version') {
    return (
      <Field>
        <FieldLabel htmlFor={id}>{label}</FieldLabel>
        <Input
          id={id}
          type='number'
          min={1}
          step={1}
          placeholder='Bản đang dùng'
          value={typeof value === 'number' ? value : ''}
          onChange={(event) => {
            const number = Number.parseInt(event.target.value, 10);
            onChange(
              Number.isFinite(number) && number >= 1 ? number : undefined,
            );
          }}
        />
      </Field>
    );
  }
  if (['totals', 'classes', 'link'].includes(param.kind.kind)) {
    return null; // CR-034, CR-044: set in the step's dialog.
  }
  return (
    <Field>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <Input
        id={id}
        type='text'
        maxLength={param.kind.kind === 'text' ? param.kind.max : undefined}
        value={typeof value === 'string' ? value : ''}
        onChange={(event) => onChange(event.target.value || undefined)}
      />
    </Field>
  );
}

function OutputRow({
  label,
  targets,
  connected,
  onConnect,
}: {
  label: string;
  targets: { node: string; port: string; label: string }[];
  connected: { key: string; text: string }[];
  onConnect: (to: PortRef) => void;
}) {
  const [choice, setChoice] = useState('');
  return (
    <div className='wf-port-row'>
      <span>{label}</span>
      {connected.map((item) => (
        <span
          key={item.key}
          className='wf-link'
        >
          tới {item.text}
        </span>
      ))}
      <span className='wf-connect'>
        <Select
          value={choice}
          onChange={(event) => setChoice(event.target.value)}
          aria-label={`Nối ${label} tới`}
        >
          <option value=''>Nối tới…</option>
          {targets.map((target) => (
            <option
              key={`${target.node}.${target.port}`}
              value={`${target.node}\u0000${target.port}`}
            >
              {target.label}
            </option>
          ))}
        </Select>
        <button
          type='button'
          className='link-button'
          disabled={!choice}
          onClick={() => {
            const [node, port] = choice.split('\u0000');
            if (node && port) {
              onConnect({ node, port });
              setChoice('');
            }
          }}
        >
          Nối
        </button>
      </span>
    </div>
  );
}

/** Form checks only (CR-032): the limits the inputs already had. */
const nameSchema = z.object({
  name: z.string().trim().min(1, 'Nhập tên quy trình.').max(120),
  description: z.string().trim().max(500),
});
type NameValues = z.infer<typeof nameSchema>;

/** CR-019: the workflow's name and description, from the pencil on the bar. */
function NameDialog({
  name,
  description,
  onSave,
  onClose,
}: {
  name: string;
  description: string;
  onSave: (name: string, description: string) => void;
  onClose: () => void;
}) {
  const id = useId();
  const form = useForm<NameValues>({
    resolver: zodResolver(nameSchema),
    defaultValues: { name, description },
  });
  const { errors } = form.formState;
  const ready = form.watch('name').trim() !== '';
  return (
    <DialogFrame
      eyebrow='Quy trình'
      title='Tên và mô tả'
      closeLabel='Đóng'
      onClose={onClose}
      className='max-w-[560px]'
      footer={
        <>
          <Button
            variant='outline'
            onClick={onClose}
          >
            Hủy
          </Button>
          <span className='finding-sub dialog-foot-note'>
            Lưu cùng sơ đồ khi bấm Lưu nháp hoặc Lưu.
          </span>
          <Button
            type='submit'
            form={`${id}-form`}
            variant='default'
            disabled={!ready}
          >
            Xong
          </Button>
        </>
      }
    >
      <form
        id={`${id}-form`}
        onSubmit={(event) =>
          void form.handleSubmit((values) =>
            onSave(values.name, values.description),
          )(event)
        }
        noValidate
      >
        <FieldGroup>
          <Field data-invalid={errors.name ? true : undefined}>
            <FieldLabel htmlFor={`${id}-name`}>Tên quy trình</FieldLabel>
            <Input
              id={`${id}-name`}
              type='text'
              maxLength={120}
              autoFocus
              aria-invalid={errors.name ? true : undefined}
              {...form.register('name')}
            />
            <FieldError errors={[errors.name]} />
          </Field>
          <Field data-invalid={errors.description ? true : undefined}>
            <FieldLabel htmlFor={`${id}-description`}>Mô tả</FieldLabel>
            <Textarea
              id={`${id}-description`}
              rows={3}
              maxLength={500}
              aria-invalid={errors.description ? true : undefined}
              {...form.register('description')}
            />
            <FieldError errors={[errors.description]} />
          </Field>
        </FieldGroup>
      </form>
    </DialogFrame>
  );
}

/** Steps whose settings open in a modal (and so can be viewed read-only). */
export const hasSettings = (kind: string) =>
  readsWorkbook(kind) ||
  [
    TABLE_RECONCILE_KIND,
    CHECK_KIND,
    TOTALS_KIND,
    CLASSIFY_KIND,
    LINK_KIND,
  ].includes(kind);

/**
 * View mode: a step's settings in the same modal as the editor, read-only
 * (every field locked by `ReadOnlyModal`); "Sửa" in its header calls `onEdit`.
 */
export function StepSettingsView({
  definition,
  nodeId,
  title,
  onEdit,
  onClose,
}: {
  definition: Definition;
  nodeId: string;
  title: string;
  onEdit: () => void;
  onClose: () => void;
}) {
  const node = definition.nodes.find((n) => n.id === nodeId);
  if (!node) {
    return null;
  }
  const none = () => undefined;
  return (
    <ReadOnlyModal.Provider value={{ onEdit }}>
      {readsWorkbook(node.type) && (
        <SourceSchemaModal
          stepTitle={title}
          schemaKey={textParam(node.params.schema)}
          onSaved={none}
          onClose={onClose}
        />
      )}
      {node.type === TABLE_RECONCILE_KIND && (
        <TableReconcileModal
          stepTitle={title}
          setKey={textParam(node.params.set)}
          leftSchemaKey={inputSchema(definition, nodeId, 'left')}
          rightSchemaKey={inputSchema(definition, nodeId, 'right')}
          leftSteps={tableSource(definition, nodeId, 'left')?.steps ?? []}
          rightSteps={tableSource(definition, nodeId, 'right')?.steps ?? []}
          onSaved={none}
          onOpenSchema={none}
          onClose={onClose}
        />
      )}
      {node.type === TOTALS_KIND && (
        <TableTotalsModal
          definition={definition}
          nodeId={nodeId}
          onSave={none}
          onClose={onClose}
        />
      )}
      {node.type === CLASSIFY_KIND && (
        <ClassifyModal
          definition={definition}
          nodeId={nodeId}
          stepTitle={title}
          stepLabel={(n) => n.id}
          onSave={none}
          onClose={onClose}
        />
      )}
      {node.type === LINK_KIND && (
        <LinkModal
          definition={definition}
          nodeId={nodeId}
          stepTitle={title}
          stepLabel={(step) => step}
          onSave={none}
          onClose={onClose}
        />
      )}
      {node.type === CHECK_KIND && (
        <CriteriaModal
          stepTitle={title}
          criteriaKey={textParam(node.params.criteria)}
          groups={rowGroupsOf(node.params)}
          source={checkSource(definition, nodeId)}
          onSaved={none}
          onClose={onClose}
        />
      )}
    </ReadOnlyModal.Provider>
  );
}
