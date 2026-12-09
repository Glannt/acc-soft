import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent } from "react";

import {
  checkWorkflow,
  createWorkflow,
  discardVersionDraft,
  errorMessage,
  saveVersionDraft,
  saveWorkflowDraft,
} from "../api";
import { paramValueText, portLabel, problemText, stepName } from "../lib/plainWorkflow";
import {
  addNode,
  compatibleTargets,
  connect,
  isValidId,
  moveNode,
  portType,
  removeEdge,
  removeNode,
  renameNode,
  sameDefinition,
  setParam,
  specOf,
} from "../lib/workflowEditor";
import type { Definition, PortRef } from "../lib/workflowEditor";
import type { CatalogNode, CatalogParam, WorkflowCatalog, WorkflowProblem } from "../types";
import { SourceSchemaModal } from "./SourceSchemaModal";
import { TableReconcileModal } from "./TableReconcileModal";
import { CriteriaModal } from "./CriteriaModal";
import type { CheckSource } from "./CriteriaModal";
import { MenuIcon, TechnicalToggle } from "./TechnicalToggle";
import { PALETTE_MIME, WorkflowCanvas } from "./WorkflowCanvas";
import type { Selection } from "./WorkflowCanvas";
import { Select } from "./Select";

/** The step whose columns the user declares in a modal (WF-073). */
const EXCEL_KIND = "source.excel";
/** Parameters set by that modal, shown only in the technical view. */
const SCHEMA_PARAMS = ["schema", "schema_version"];
/** The reconcile step between two Excel files (WF-077) and its modal-set parameters. */
const TABLE_RECONCILE_KIND = "reconcile.tables";
const SET_PARAMS = ["set", "set_version"];

/** The schema key of the Excel file connected to an input port, if any. */
function inputSchema(definition: Definition, node: string, port: string): string | null {
  const edge = definition.edges.find((e) => e.to.node === node && e.to.port === port);
  const from = edge ? definition.nodes.find((n) => n.id === edge.from.node) : undefined;
  const schema = from?.type === EXCEL_KIND ? from.params.schema : undefined;
  return typeof schema === "string" && schema ? schema : null;
}

const textParam = (value: unknown) => (typeof value === "string" && value ? value : null);

/** The check step (WF-075) and its modal-set parameters. */
const CHECK_KIND = "check.criteria";
const CRITERIA_PARAMS = ["criteria", "criteria_version"];

/** What a check step reads: one Excel file, or one reconcile step with its set and two files. */
function checkSource(definition: Definition, node: string): CheckSource | null {
  const fromPort = (port: string) => {
    const edge = definition.edges.find((e) => e.to.node === node && e.to.port === port);
    return edge ? definition.nodes.find((n) => n.id === edge.from.node) : undefined;
  };
  const file = fromPort("table");
  const reconcile = fromPort("reconcile");
  if (file && !reconcile) {
    const schemaKey = inputSchema(definition, node, "table");
    return schemaKey ? { kind: "FILE", schemaKey } : null;
  }
  if (reconcile && !file && reconcile.type === TABLE_RECONCILE_KIND) {
    const setKey = textParam(reconcile.params.set);
    const leftSchemaKey = inputSchema(definition, reconcile.id, "left");
    const rightSchemaKey = inputSchema(definition, reconcile.id, "right");
    return setKey && leftSchemaKey && rightSchemaKey
      ? { kind: "RECONCILE", setKey, leftSchemaKey, rightSchemaKey }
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
  /** The stored definition of `baseVersion`; "Lưu thành phiên bản" needs a change from it. */
  saved: Definition;
  baseVersion: number;
  /** When `initial` is the draft of `baseVersion`: when it was last saved (CR-007). */
  draftSavedAt: string | null;
  /** "Tạo phiên bản mới": a copy may be saved as it is (an older version made newest again). */
  allowUnchanged?: boolean;
  /** The "Kỹ thuật" view (WF-FR-007). */
  technical: { allowed: boolean; on: boolean; setOn: (on: boolean) => void };
  /** The saved version and the workflow's key (new for a first save). */
  onSaved: (version: number, key: string) => void;
  onCancel: () => void;
}

const HISTORY_LIMIT = 100;

const familyLabels: Record<string, string> = {
  trigger: "Kích hoạt",
  source: "Nguồn dữ liệu",
  import: "Nhập tệp",
  reconcile: "Đối soát",
  check: "Kiểm tra",
  rule: "Quy tắc",
  flow: "Luồng",
  output: "Kết quả",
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
  allowUnchanged = false,
  technical,
  onSaved,
  onCancel,
}: WorkflowEditorProps) {
  const [definition, setDefinition] = useState<Definition>(initial);
  const [past, setPast] = useState<Definition[]>([]);
  const [future, setFuture] = useState<Definition[]>([]);
  const [selection, setSelection] = useState<Selection>(null);
  const [problems, setProblems] = useState<WorkflowProblem[] | null>(null);
  const [checking, setChecking] = useState(false);
  const [note, setNote] = useState("");
  const [saving, setSaving] = useState(false);
  // CR-007: the draft as last stored, to tell whether "Lưu nháp" has anything to save.
  const [draftAt, setDraftAt] = useState<string | null>(draftSavedAt);
  const [draftStored, setDraftStored] = useState<Definition>(initial);
  const [error, setError] = useState<string | null>(null);
  const [idDraft, setIdDraft] = useState("");
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [helpOpen, setHelpOpen] = useState(false);
  // WF-048: the step whose configuration is open over the canvas.
  const [schemaFor, setSchemaFor] = useState<string | null>(null);
  const [reconcileFor, setReconcileFor] = useState<string | null>(null);
  const [criteriaFor, setCriteriaFor] = useState<string | null>(null);
  // A saved definition closes its modal and says so for 3 seconds (CR-003, WF-FR-007).
  const [savedNotice, setSavedNotice] = useState<string | null>(null);
  useEffect(() => {
    if (!savedNotice) {
      return;
    }
    const timer = window.setTimeout(() => setSavedNotice(null), 3000);
    return () => window.clearTimeout(timer);
  }, [savedNotice]);
  const helpButton = useRef<HTMLButtonElement>(null);
  const helpClose = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (helpOpen) {
      helpClose.current?.focus();
    }
  }, [helpOpen]);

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

  const problemNodes = useMemo(
    () => new Set((problems ?? []).flatMap((p) => (p.node ? [p.node] : []))),
    [problems],
  );
  const problemEdges = useMemo(
    () => new Set((problems ?? []).flatMap((p) => (p.edge !== null ? [p.edge] : []))),
    [problems],
  );

  const selectedNode =
    selection?.kind === "node" ? definition.nodes.find((n) => n.id === selection.id) ?? null : null;
  const selectedSpec = selectedNode ? specOf(catalog, selectedNode.type) : undefined;
  const selectedEdge = selection?.kind === "edge" ? definition.edges[selection.index] ?? null : null;

  useEffect(() => {
    setIdDraft(selectedNode?.id ?? "");
  }, [selectedNode?.id]);

  // A new workflow (WF-096) can be saved as it is: nothing is stored yet.
  const unchanged = workflowKey !== null && !allowUnchanged && sameDefinition(definition, saved);
  const canSave = !unchanged && problems !== null && problems.length === 0 && !checking && !saving;
  // A draft may still have problems: it is work in progress (CR-007).
  const draftDirty = !sameDefinition(definition, draftStored);
  const canSaveDraft = workflowKey !== null && !saving && (draftDirty || (draftAt === null && !sameDefinition(definition, saved)));

  const place = (spec: CatalogNode, x?: number, y?: number) => {
    const right = Math.max(0, ...definition.nodes.map((n) => (n.position?.x ?? 0) + 240));
    const result = addNode(definition, spec, { x: x ?? right, y: y ?? 40 });
    apply(result.definition);
    setSelection({ kind: "node", id: result.id });
    if (spec.kind === EXCEL_KIND) {
      setSchemaFor(result.id);
    }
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
      inputSchema(next, target.id, "left") &&
      inputSchema(next, target.id, "right")
    ) {
      setSelection({ kind: "node", id: target.id });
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
      setSelection({ kind: "node", id: target.id });
      setCriteriaFor(target.id);
    }
  };

  const deleteSelection = () => {
    if (selection?.kind === "node") {
      apply(removeNode(definition, selection.id));
    } else if (selection?.kind === "edge") {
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
          : "Mã bước chỉ gồm a–z, 0–9, _ và -, tối đa 40 ký tự.",
      );
      setIdDraft(selectedNode.id);
      return;
    }
    setError(null);
    apply(next);
    setSelection({ kind: "node", id: idDraft.trim() });
  };

  const save = async () => {
    if (!canSave) {
      return;
    }
    setSaving(true);
    setError(null);
    try {
      if (workflowKey) {
        onSaved(await saveWorkflowDraft(workflowKey, definition, note.trim() || null, baseVersion), workflowKey);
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

  const handleKeys = (event: KeyboardEvent<HTMLDivElement>) => {
    const target = event.target as HTMLElement;
    if (target.closest("input, select, textarea")) {
      return;
    }
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "z") {
      event.preventDefault();
      if (event.shiftKey) {
        redo();
      } else {
        undo();
      }
    } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "y") {
      event.preventDefault();
      redo();
    } else if ((event.key === "Delete" || event.key === "Backspace") && selection?.kind === "edge") {
      event.preventDefault();
      deleteSelection();
    }
  };

  const dataLabel = (type: string | null) =>
    type ? (catalog.dataTypes.find((item) => item.type === type)?.label ?? type) : "Dữ liệu theo loại tệp";

  const families = useMemo(() => {
    const groups = new Map<string, CatalogNode[]>();
    for (const spec of catalog.nodes) {
      const family = spec.kind.split(".")[0] ?? "";
      groups.set(family, [...(groups.get(family) ?? []), spec]);
    }
    return [...groups.entries()];
  }, [catalog]);

  const nameOf = (id: string) => {
    const found = definition.nodes.find((n) => n.id === id);
    return found ? stepName(found, catalog) : id;
  };
  const portOf = (ref: PortRef) => {
    const found = definition.nodes.find((n) => n.id === ref.node);
    return found ? portLabel(found, ref.port, catalog) : ref.port;
  };
  /** One end of a connection, in words or in codes. */
  const endText = (ref: PortRef) => (technical.on ? `${ref.node}.${ref.port}` : nameOf(ref.node));

  const closeHelp = () => {
    setHelpOpen(false);
    helpButton.current?.focus();
  };

  return (
    <div
      className="wf-editor"
      onKeyDown={(event) => {
        if (event.key === "Escape" && helpOpen) {
          event.preventDefault();
          closeHelp();
          return;
        }
        handleKeys(event);
      }}
    >
      {savedNotice && (
        <div className="notice notice-success" role="status">
          <span className="notice-kicker">Đã lưu</span>
          <span className="notice-body">{savedNotice}</span>
        </div>
      )}
      <div className="wf-save wf-save-sticky" role="group" aria-label="Lưu sơ đồ">
        <label className="audit-field wf-grow">
          <span className="aside-label">Ghi chú cho phiên bản</span>
          <input
            type="text"
            value={note}
            maxLength={300}
            placeholder="Ví dụ: đổi cách đối soát theo quy định mới"
            onChange={(event) => setNote(event.target.value)}
          />
        </label>
        {workflowKey !== null && (
          <button type="button" className="button button-secondary" disabled={!canSaveDraft} onClick={() => void saveDraft()}>
            Lưu nháp
          </button>
        )}
        <button
          type="button"
          className="button button-primary"
          disabled={!canSave}
          title={problems && problems.length > 0 ? "Còn vấn đề ở phần Kiểm tra; Lưu nháp để làm tiếp sau." : undefined}
          onClick={() => void save()}
        >
          {saving ? "Đang lưu…" : workflowKey === null ? "Lưu" : "Lưu thành phiên bản"}
        </button>
        {draftAt !== null && (
          <button type="button" className="button button-secondary" disabled={saving} onClick={() => void discardDraft()}>
            Bỏ bản nháp
          </button>
        )}
        <button type="button" className="button button-secondary" onClick={onCancel}>
          Hủy
        </button>
        <p className="muted wf-hint wf-save-hint">
          {workflowKey === null
            ? "Quy trình mới: bấm Lưu để tạo v1; bấm Hủy thì không lưu gì."
            : `Sửa từ v${baseVersion}. Lưu nháp: giữ bản đang sửa của v${baseVersion}, chưa tạo phiên bản, chưa dùng khi chạy. Lưu thành phiên bản: tạo phiên bản mới; các lần chạy cũ giữ nguyên.`}
          {draftAt !== null && ` Bản nháp lưu lúc ${new Date(draftAt).toLocaleString("vi-VN")}${draftDirty ? " · có thay đổi chưa lưu" : ""}.`}
        </p>
      </div>
      {error && (
        <div className="notice notice-error" role="alert">
          <span className="notice-kicker">Chưa lưu được</span>
          <span className="notice-body">{error}</span>
        </div>
      )}
      <div className="wf-editor-bar">
        <label className="audit-field wf-grow">
          <span className="aside-label">Tên quy trình</span>
          <input
            type="text"
            value={definition.name}
            maxLength={120}
            onChange={(event) => apply({ ...definition, name: event.target.value })}
          />
        </label>
        <label className="audit-field wf-grow">
          <span className="aside-label">Mô tả</span>
          <input
            type="text"
            value={definition.description ?? ""}
            maxLength={500}
            onChange={(event) => {
              const { description: _old, ...rest } = definition;
              apply(event.target.value ? { ...rest, description: event.target.value } : rest);
            }}
          />
        </label>
      </div>

      <div className="wf-editor-tools" role="toolbar" aria-label="Công cụ sơ đồ">
        <button
          type="button"
          className={`button button-secondary wf-menu-button${paletteOpen ? " is-open" : ""}`}
          aria-expanded={paletteOpen}
          aria-controls="wf-palette"
          onClick={() => setPaletteOpen((open) => !open)}
        >
          <MenuIcon open={paletteOpen} />
          {paletteOpen ? "Đóng danh mục bước" : "Danh mục bước"}
        </button>
        <span className="wf-tools-gap" />
        <button type="button" className="button button-secondary" onClick={undo} disabled={past.length === 0}>
          Hoàn tác
        </button>
        <button type="button" className="button button-secondary" onClick={redo} disabled={future.length === 0}>
          Làm lại
        </button>
        <button
          ref={helpButton}
          type="button"
          className="button button-secondary"
          aria-expanded={helpOpen}
          aria-controls="wf-help"
          onClick={() => (helpOpen ? closeHelp() : setHelpOpen(true))}
        >
          Giải thích
        </button>
        <TechnicalToggle allowed={technical.allowed} on={technical.on} onChange={technical.setOn} />
      </div>

      <div className="wf-stage">
        {paletteOpen && (
          <aside id="wf-palette" className="wf-drawer wf-drawer-left wf-palette" aria-label="Danh mục bước">
            <p className="wf-hint muted">Kéo một bước vào sơ đồ, hoặc bấm “Thêm”.</p>
            {families.map(([family, specs]) => (
              <section key={family}>
                <h4>{familyLabels[family] ?? family}</h4>
                <ul>
                  {specs.map((spec) => {
                    const available = spec.status === "AVAILABLE";
                    return (
                      <li
                        key={spec.kind}
                        className={`wf-palette-item${available ? "" : " is-reserved"}`}
                        draggable={available}
                        onDragStart={(event) => {
                          event.dataTransfer.setData(PALETTE_MIME, spec.kind);
                          event.dataTransfer.effectAllowed = "copy";
                        }}
                        title={spec.description}
                      >
                        <span>
                          {spec.label}
                          {!available && <small> · chưa dùng được</small>}
                          {technical.on && <code className="wf-palette-kind">{spec.kind}</code>}
                        </span>
                        <button
                          type="button"
                          className="link-button"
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
        )}

        <WorkflowCanvas
          definition={definition}
          catalog={catalog}
          selection={selection}
          problemNodes={problemNodes}
          problemEdges={problemEdges}
          technical={technical.on}
          onSelect={setSelection}
          // One undo entry per drag (or per arrow-key nudge), taken at its start.
          onMoveStart={() => {
            setPast((items) => [...items.slice(-HISTORY_LIMIT + 1), definition]);
            setFuture([]);
          }}
          onMove={(id, x, y) => setDefinition((current) => moveNode(current, id, x, y))}
          onConnect={connectPorts}
          onDropKind={(kind, x, y) => {
            const spec = specOf(catalog, kind);
            if (spec && spec.status === "AVAILABLE") {
              place(spec, x, y);
            }
          }}
          onDelete={deleteSelection}
        />

        {(selectedNode || selectedEdge) && (
          <aside className="wf-drawer wf-drawer-right" aria-label="Thuộc tính">
            <button
              type="button"
              className="wf-close"
              aria-label="Đóng thuộc tính"
              onClick={() => setSelection(null)}
            >
              ×
            </button>
            {selectedNode ? (
              <>
                <h3>{stepName(selectedNode, catalog)}</h3>
                {technical.on && (
                  <p className="wf-node-kind">
                    <code>{selectedNode.type}</code>
                  </p>
                )}
                {selectedSpec?.description && <p>{selectedSpec.description}</p>}
                {selectedNode.type === EXCEL_KIND && (
                  <>
                    <button
                      type="button"
                      className="button button-secondary wf-config-button"
                      onClick={() => setSchemaFor(selectedNode.id)}
                    >
                      Khai báo cột…
                    </button>
                    <p className="finding-sub">
                      {typeof selectedNode.params.schema === "string" && selectedNode.params.schema
                        ? `Dùng khai báo “${selectedNode.params.schema}”.`
                        : "Chưa khai báo cột cho tệp này."}
                    </p>
                  </>
                )}
                {selectedNode.type === TABLE_RECONCILE_KIND && (
                  <>
                    <button
                      type="button"
                      className="button button-secondary wf-config-button"
                      onClick={() => setReconcileFor(selectedNode.id)}
                    >
                      Cấu hình đối soát…
                    </button>
                    <p className="finding-sub">
                      {!inputSchema(definition, selectedNode.id, "left") ||
                      !inputSchema(definition, selectedNode.id, "right")
                        ? "Nối hai bước Tệp Excel đã khai báo cột vào bước này."
                        : textParam(selectedNode.params.set)
                          ? `Dùng cấu hình “${textParam(selectedNode.params.set)}”.`
                          : "Chưa có cấu hình đối soát."}
                    </p>
                  </>
                )}
                {selectedNode.type === CHECK_KIND && (
                  <>
                    <button
                      type="button"
                      className="button button-secondary wf-config-button"
                      onClick={() => setCriteriaFor(selectedNode.id)}
                    >
                      Bộ tiêu chí…
                    </button>
                    <p className="finding-sub">
                      {!checkSource(definition, selectedNode.id)
                        ? "Nối đúng một: Tệp Excel đã khai báo cột, hoặc bước Đối soát đã có cấu hình."
                        : textParam(selectedNode.params.criteria)
                          ? `Dùng bộ tiêu chí “${textParam(selectedNode.params.criteria)}”.`
                          : "Chưa có bộ tiêu chí."}
                    </p>
                  </>
                )}
                {technical.on && (
                  <label className="audit-field">
                    <span className="aside-label">Mã bước</span>
                    <input
                      type="text"
                      value={idDraft}
                      maxLength={40}
                      onChange={(event) => setIdDraft(event.target.value)}
                      onBlur={commitId}
                      onKeyDown={(event) => {
                        if (event.key === "Enter") {
                          commitId();
                        }
                      }}
                    />
                  </label>
                )}
                {selectedSpec?.params
                  .filter(
                    (param) =>
                      technical.on ||
                      !(
                        (selectedNode.type === EXCEL_KIND && SCHEMA_PARAMS.includes(param.name)) ||
                        (selectedNode.type === TABLE_RECONCILE_KIND && SET_PARAMS.includes(param.name)) ||
                        (selectedNode.type === CHECK_KIND && CRITERIA_PARAMS.includes(param.name))
                      ),
                  )
                  .map((param) => (
                  <ParamField
                    key={param.name}
                    param={param}
                    technical={technical.on}
                    value={selectedNode.params[param.name]}
                    onChange={(value) => apply(setParam(definition, selectedNode.id, param.name, value))}
                  />
                ))}

                {selectedSpec && selectedSpec.inputs.length > 0 && (
                  <div className="wf-ports">
                    <h4>Nhận dữ liệu</h4>
                    {selectedSpec.inputs.map((port) => {
                      const incoming = definition.edges
                        .map((edge, index) => ({ edge, index }))
                        .filter(({ edge }) => edge.to.node === selectedNode.id && edge.to.port === port.name);
                      return (
                        <div key={port.name} className="wf-port-row">
                          <span>
                            {technical.on && (
                              <>
                                <code>{port.name}</code> ·{" "}
                              </>
                            )}
                            {portLabel(selectedNode, port.name, catalog)}
                            {port.required && " · bắt buộc"}
                          </span>
                          {incoming.length === 0 ? (
                            <span className="muted">chưa nối</span>
                          ) : (
                            incoming.map(({ edge, index }) => (
                              <span key={index} className="wf-link">
                                từ {endText(edge.from)}{" "}
                                <button
                                  type="button"
                                  className="link-button"
                                  onClick={() => apply(removeEdge(definition, index))}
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

                {selectedSpec && selectedSpec.outputs.length > 0 && (
                  <div className="wf-ports">
                    <h4>Gửi dữ liệu</h4>
                    {selectedSpec.outputs.map((port) => (
                      <OutputRow
                        key={port.name}
                        label={
                          technical.on
                            ? `${port.name} · ${dataLabel(portType(port, selectedNode.params))}`
                            : dataLabel(portType(port, selectedNode.params))
                        }
                        targets={compatibleTargets(definition, catalog, { node: selectedNode.id, port: port.name }).map(
                          (target) => ({
                            ...target,
                            label: technical.on
                              ? `${target.node}.${target.port}`
                              : `${nameOf(target.node)} · ${portOf(target)}`,
                          }),
                        )}
                        connected={definition.edges
                          .filter((edge) => edge.from.node === selectedNode.id && edge.from.port === port.name)
                          .map((edge) => ({ key: `${edge.to.node}.${edge.to.port}`, text: endText(edge.to) }))}
                        onConnect={(to) => connectPorts({ node: selectedNode.id, port: port.name }, to)}
                      />
                    ))}
                  </div>
                )}

                <button type="button" className="button button-secondary wf-danger" onClick={deleteSelection}>
                  Xóa bước này
                </button>
              </>
            ) : selectedEdge ? (
              <>
                <h3>Đường nối</h3>
                <p>
                  Từ <strong>{nameOf(selectedEdge.from.node)}</strong> tới{" "}
                  <strong>{nameOf(selectedEdge.to.node)}</strong>, mang dữ liệu “{portOf(selectedEdge.from)}”.
                </p>
                {technical.on && (
                  <p>
                    <code>
                      {selectedEdge.from.node}.{selectedEdge.from.port} → {selectedEdge.to.node}.
                      {selectedEdge.to.port}
                    </code>
                  </p>
                )}
                <button type="button" className="button button-secondary wf-danger" onClick={deleteSelection}>
                  Gỡ đường nối
                </button>
              </>
            ) : null}
          </aside>
        )}

        {schemaFor && definition.nodes.some((node) => node.id === schemaFor) && (
          <SourceSchemaModal
            stepTitle={nameOf(schemaFor)}
            schemaKey={(() => {
              const value = definition.nodes.find((node) => node.id === schemaFor)?.params.schema;
              return typeof value === "string" && value ? value : null;
            })()}
            onSaved={(saved) => {
              apply(setParam(definition, schemaFor, "schema", saved.key));
              setSchemaFor(null);
              setSavedNotice(`Đã lưu khai báo cột “${saved.definition.name}” v${saved.version}.`);
            }}
            onClose={() => setSchemaFor(null)}
          />
        )}

        {reconcileFor && definition.nodes.some((node) => node.id === reconcileFor) && (
          <TableReconcileModal
            stepTitle={nameOf(reconcileFor)}
            setKey={textParam(definition.nodes.find((node) => node.id === reconcileFor)?.params.set)}
            leftSchemaKey={inputSchema(definition, reconcileFor, "left")}
            rightSchemaKey={inputSchema(definition, reconcileFor, "right")}
            onSaved={(saved) => {
              apply(setParam(definition, reconcileFor, "set", saved.key));
              setReconcileFor(null);
              setSavedNotice(`Đã lưu cấu hình đối soát v${saved.version}.`);
            }}
            onOpenSchema={(schemaKey) => {
              const source = definition.nodes.find(
                (node) => node.type === "source.excel" && node.params.schema === schemaKey,
              );
              if (source) {
                setReconcileFor(null);
                setSchemaFor(source.id);
              }
            }}
            onClose={() => setReconcileFor(null)}
          />
        )}

        {criteriaFor && definition.nodes.some((node) => node.id === criteriaFor) && (
          <CriteriaModal
            stepTitle={nameOf(criteriaFor)}
            criteriaKey={textParam(definition.nodes.find((node) => node.id === criteriaFor)?.params.criteria)}
            source={checkSource(definition, criteriaFor)}
            onSaved={(saved) => {
              apply(setParam(definition, criteriaFor, "criteria", saved.key));
              setCriteriaFor(null);
              setSavedNotice(`Đã lưu bộ tiêu chí v${saved.version}.`);
            }}
            onClose={() => setCriteriaFor(null)}
          />
        )}

        {helpOpen && (
          <div id="wf-help" className="wf-popover" role="dialog" aria-modal="false" aria-labelledby="wf-help-title">
            <button ref={helpClose} type="button" className="wf-close" aria-label="Đóng giải thích" onClick={closeHelp}>
              ×
            </button>
            <h3 id="wf-help-title">Cách sửa sơ đồ</h3>
            <ul>
              <li>
                <strong>Thêm bước:</strong> mở “Danh mục bước”, kéo một bước vào sơ đồ hoặc bấm “Thêm”.
              </li>
              <li>
                <strong>Nối hai bước:</strong> kéo từ chấm bên phải của một bước tới chấm bên trái của bước
                khác. Chỉ nối được khi cùng loại dữ liệu.
              </li>
              <li>
                <strong>Xem và sửa một bước:</strong> bấm vào bước; khung thuộc tính hiện bên phải.
              </li>
              <li>
                <strong>Bàn phím:</strong> Tab để tới từng bước, phím mũi tên để dời (giữ Shift để dời xa
                hơn), Delete để xóa, Ctrl+Z / Ctrl+Y để hoàn tác / làm lại.
              </li>
              <li>
                <strong>Nối bằng bàn phím:</strong> chọn bước, ở mục “Gửi dữ liệu” chọn bước nhận trong danh
                sách “Nối tới…” rồi bấm “Nối”.
              </li>
              <li>
                <strong>Lưu:</strong> “Lưu nháp” giữ bản đang sửa (còn vấn đề vẫn lưu được), không tạo phiên bản.
                “Lưu thành phiên bản” chỉ được khi phần “Kiểm tra” không còn vấn đề; bấm Chạy… để chạy phiên bản đã lưu.
              </li>
            </ul>
          </div>
        )}
      </div>

      <section className="wf-card wf-problems" aria-live="polite" aria-labelledby="wf-problems-title">
        <h3 id="wf-problems-title">
          Kiểm tra{" "}
          {checking || problems === null
            ? "…"
            : problems.length === 0
              ? "· hợp lệ"
              : `· ${problems.length} vấn đề`}
        </h3>
        {problems && problems.length > 0 ? (
          <ul>
            {problems.map((problem, index) => {
              const text = technical.on ? problem.message : problemText(problem, definition.nodes, catalog);
              return (
                <li key={`${problem.code}-${index}`}>
                  {technical.on && (
                    <>
                      <code>{problem.code}</code>{" "}
                    </>
                  )}
                  {problem.node || problem.edge !== null ? (
                    <button
                      type="button"
                      className="link-button"
                      onClick={() =>
                        setSelection(
                          problem.node
                            ? { kind: "node", id: problem.node }
                            : { kind: "edge", index: problem.edge ?? 0 },
                        )
                      }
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
          problems && (
            <p className="muted">
              Không có vấn đề. {unchanged ? "Chưa có thay đổi nào." : "Có thể lưu."}
            </p>
          )
        )}
      </section>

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
  const label = `${param.label}${param.required ? " *" : ""}`;
  if (param.kind.kind === "choice") {
    return (
      <label className="audit-field">
        <span className="aside-label">{label}</span>
        <Select value={typeof value === "string" ? value : ""} onChange={(event) => onChange(event.target.value || undefined)}>
          {!param.required && <option value="">(mặc định)</option>}
          {param.kind.options.map((option) => (
            <option key={option} value={option}>
              {technical ? option : paramValueText(param.name, option)}
            </option>
          ))}
        </Select>
      </label>
    );
  }
  if (param.kind.kind === "version") {
    return (
      <label className="audit-field">
        <span className="aside-label">{label}</span>
        <input
          type="number"
          min={1}
          step={1}
          placeholder="Bản đang dùng"
          value={typeof value === "number" ? value : ""}
          onChange={(event) => {
            const number = Number.parseInt(event.target.value, 10);
            onChange(Number.isFinite(number) && number >= 1 ? number : undefined);
          }}
        />
      </label>
    );
  }
  return (
    <label className="audit-field">
      <span className="aside-label">{label}</span>
      <input
        type="text"
        maxLength={param.kind.max}
        value={typeof value === "string" ? value : ""}
        onChange={(event) => onChange(event.target.value || undefined)}
      />
    </label>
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
  const [choice, setChoice] = useState("");
  return (
    <div className="wf-port-row">
      <span>{label}</span>
      {connected.map((item) => (
        <span key={item.key} className="wf-link">
          tới {item.text}
        </span>
      ))}
      <span className="wf-connect">
        <Select value={choice} onChange={(event) => setChoice(event.target.value)} aria-label={`Nối ${label} tới`}>
          <option value="">Nối tới…</option>
          {targets.map((target) => (
            <option key={`${target.node}.${target.port}`} value={`${target.node}\u0000${target.port}`}>
              {target.label}
            </option>
          ))}
        </Select>
        <button
          type="button"
          className="link-button"
          disabled={!choice}
          onClick={() => {
            const [node, port] = choice.split("\u0000");
            if (node && port) {
              onConnect({ node, port });
              setChoice("");
            }
          }}
        >
          Nối
        </button>
      </span>
    </div>
  );
}
