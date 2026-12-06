import { useCallback, useEffect, useMemo, useState } from "react";
import type { KeyboardEvent } from "react";

import { checkWorkflow, errorMessage, saveWorkflowDraft } from "../api";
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
import { PALETTE_MIME, WorkflowCanvas } from "./WorkflowCanvas";
import type { Selection } from "./WorkflowCanvas";

interface WorkflowEditorProps {
  workflowKey: string;
  catalog: WorkflowCatalog;
  /** The version the draft starts from. */
  initial: Definition;
  baseVersion: number;
  onSaved: (version: number) => void;
  onCancel: () => void;
}

const HISTORY_LIMIT = 100;

const familyLabels: Record<string, string> = {
  trigger: "Kích hoạt",
  source: "Nguồn dữ liệu",
  import: "Nhập tệp",
  rule: "Quy tắc",
  flow: "Luồng",
  output: "Kết quả",
};

/**
 * Edits a workflow as a new draft (WF-040). Only steps from the closed
 * catalog can be placed; every change is checked by the Rust validator, and
 * only a draft without problems can be saved. Saving never changes what the
 * Đối soát tab runs: the draft has to be activated separately.
 */
export function WorkflowEditor({
  workflowKey,
  catalog,
  initial,
  baseVersion,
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
  const [error, setError] = useState<string | null>(null);
  const [idDraft, setIdDraft] = useState("");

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
      checkWorkflow(workflowKey, definition)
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

  const unchanged = sameDefinition(definition, initial);
  const canSave = !unchanged && problems !== null && problems.length === 0 && !checking && !saving;

  const place = (spec: CatalogNode, x?: number, y?: number) => {
    const right = Math.max(0, ...definition.nodes.map((n) => (n.position?.x ?? 0) + 240));
    const result = addNode(definition, spec, { x: x ?? right, y: y ?? 40 });
    apply(result.definition);
    setSelection({ kind: "node", id: result.id });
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
      const version = await saveWorkflowDraft(workflowKey, definition, note.trim() || null);
      onSaved(version);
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

  const families = useMemo(() => {
    const groups = new Map<string, CatalogNode[]>();
    for (const spec of catalog.nodes) {
      const family = spec.kind.split(".")[0] ?? "";
      groups.set(family, [...(groups.get(family) ?? []), spec]);
    }
    return [...groups.entries()];
  }, [catalog]);

  const dataLabel = (type: string | null) =>
    type ? (catalog.dataTypes.find((item) => item.type === type)?.label ?? type) : "theo loại tệp";

  return (
    <div className="wf-editor" onKeyDown={handleKeys}>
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
        <div className="wf-actions">
          <button type="button" className="button button-secondary" onClick={undo} disabled={past.length === 0}>
            Hoàn tác
          </button>
          <button type="button" className="button button-secondary" onClick={redo} disabled={future.length === 0}>
            Làm lại
          </button>
        </div>
      </div>

      <div className="wf-editor-grid">
        <aside className="wf-palette" aria-label="Danh mục bước">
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

        <div className="wf-main">
          <WorkflowCanvas
            definition={definition}
            catalog={catalog}
            selection={selection}
            problemNodes={problemNodes}
            problemEdges={problemEdges}
            onSelect={setSelection}
            // One undo entry per drag (or per arrow-key nudge), taken at its start.
            onMoveStart={() => {
              setPast((items) => [...items.slice(-HISTORY_LIMIT + 1), definition]);
              setFuture([]);
            }}
            onMove={(id, x, y) => setDefinition((current) => moveNode(current, id, x, y))}
            onConnect={(from: PortRef, to: PortRef) => apply(connect(definition, catalog, from, to))}
            onDropKind={(kind, x, y) => {
              const spec = specOf(catalog, kind);
              if (spec && spec.status === "AVAILABLE") {
                place(spec, x, y);
              }
            }}
            onDelete={deleteSelection}
          />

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
                {problems.map((problem, index) => (
                  <li key={`${problem.code}-${index}`}>
                    <code>{problem.code}</code>{" "}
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
                        {problem.message}
                      </button>
                    ) : (
                      problem.message
                    )}
                  </li>
                ))}
              </ul>
            ) : (
              problems && <p className="muted">Không có vấn đề. {unchanged ? "Chưa có thay đổi nào." : "Có thể lưu thành bản nháp."}</p>
            )}
          </section>

          <div className="wf-save">
            <label className="audit-field wf-grow">
              <span className="aside-label">Ghi chú cho bản nháp</span>
              <input
                type="text"
                value={note}
                maxLength={300}
                placeholder="Ví dụ: bỏ bước 4 trong lúc chờ quy định trả hàng"
                onChange={(event) => setNote(event.target.value)}
              />
            </label>
            <button type="button" className="button button-primary" disabled={!canSave} onClick={() => void save()}>
              {saving ? "Đang lưu…" : "Lưu bản nháp"}
            </button>
            <button type="button" className="button button-secondary" onClick={onCancel}>
              Bỏ, không lưu
            </button>
          </div>
          <p className="muted wf-hint">
            Bắt đầu từ v{baseVersion}. Bản nháp không chạy; tab Đối soát chỉ đổi sau khi bạn bấm “Dùng bản này”.
          </p>
          {error && (
            <div className="notice notice-error" role="alert">
              <span className="notice-kicker">Chưa lưu được</span>
              <span className="notice-body">{error}</span>
            </div>
          )}
        </div>

        <aside className="wf-side" aria-label="Thuộc tính">
          <section className="wf-card">
            {selectedNode ? (
              <>
                <h3>{selectedSpec?.label ?? selectedNode.type}</h3>
                <p className="wf-node-kind">
                  <code>{selectedNode.type}</code>
                </p>
                {selectedSpec?.description && <p>{selectedSpec.description}</p>}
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
                {selectedSpec?.params.map((param) => (
                  <ParamField
                    key={param.name}
                    param={param}
                    value={selectedNode.params[param.name]}
                    onChange={(value) => apply(setParam(definition, selectedNode.id, param.name, value))}
                  />
                ))}

                {selectedSpec && selectedSpec.inputs.length > 0 && (
                  <div className="wf-ports">
                    <h4>Cổng vào</h4>
                    {selectedSpec.inputs.map((port) => {
                      const incoming = definition.edges
                        .map((edge, index) => ({ edge, index }))
                        .filter(({ edge }) => edge.to.node === selectedNode.id && edge.to.port === port.name);
                      return (
                        <div key={port.name} className="wf-port-row">
                          <span>
                            <code>{port.name}</code> · {dataLabel(portType(port, selectedNode.params))}
                            {port.required && " · bắt buộc"}
                          </span>
                          {incoming.length === 0 ? (
                            <span className="muted">chưa nối</span>
                          ) : (
                            incoming.map(({ edge, index }) => (
                              <span key={index} className="wf-link">
                                từ {edge.from.node}.{edge.from.port}{" "}
                                <button type="button" className="link-button" onClick={() => apply(removeEdge(definition, index))}>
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
                    <h4>Cổng ra</h4>
                    {selectedSpec.outputs.map((port) => (
                      <OutputRow
                        key={port.name}
                        label={`${port.name} · ${dataLabel(portType(port, selectedNode.params))}`}
                        targets={compatibleTargets(definition, catalog, { node: selectedNode.id, port: port.name })}
                        connected={definition.edges.filter(
                          (edge) => edge.from.node === selectedNode.id && edge.from.port === port.name,
                        )}
                        onConnect={(to) => apply(connect(definition, catalog, { node: selectedNode.id, port: port.name }, to))}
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
                  <code>
                    {selectedEdge.from.node}.{selectedEdge.from.port}
                  </code>{" "}
                  →{" "}
                  <code>
                    {selectedEdge.to.node}.{selectedEdge.to.port}
                  </code>
                </p>
                <button type="button" className="button button-secondary wf-danger" onClick={deleteSelection}>
                  Gỡ đường nối
                </button>
              </>
            ) : (
              <>
                <h3>Thuộc tính</h3>
                <p className="muted">
                  Chọn một bước hoặc một đường nối. Bàn phím: Tab tới bước, mũi tên để dời (Shift: xa hơn),
                  Delete để xóa, Ctrl+Z / Ctrl+Y để hoàn tác / làm lại. Nối bằng bàn phím ở mục “Cổng ra”.
                </p>
              </>
            )}
          </section>
        </aside>
      </div>
    </div>
  );
}

function ParamField({
  param,
  value,
  onChange,
}: {
  param: CatalogParam;
  value: unknown;
  onChange: (value: unknown) => void;
}) {
  const label = `${param.label}${param.required ? " *" : ""}`;
  if (param.kind.kind === "choice") {
    return (
      <label className="audit-field">
        <span className="aside-label">{label}</span>
        <select value={typeof value === "string" ? value : ""} onChange={(event) => onChange(event.target.value || undefined)}>
          {!param.required && <option value="">(mặc định)</option>}
          {param.kind.options.map((option) => (
            <option key={option} value={option}>
              {option}
            </option>
          ))}
        </select>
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
  connected: { to: PortRef }[];
  onConnect: (to: PortRef) => void;
}) {
  const [choice, setChoice] = useState("");
  return (
    <div className="wf-port-row">
      <span>
        <code>{label}</code>
      </span>
      {connected.map(({ to }) => (
        <span key={`${to.node}.${to.port}`} className="wf-link">
          tới {to.node}.{to.port}
        </span>
      ))}
      <span className="wf-connect">
        <select value={choice} onChange={(event) => setChoice(event.target.value)} aria-label={`Nối ${label} tới`}>
          <option value="">Nối tới…</option>
          {targets.map((target) => (
            <option key={`${target.node}.${target.port}`} value={`${target.node}\u0000${target.port}`}>
              {target.label}
            </option>
          ))}
        </select>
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
