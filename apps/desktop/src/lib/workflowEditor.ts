// Editing a workflow definition in the UI (WF-040, WF-041). Pure functions
// over the stored JSON shape; every change is checked by the Rust validator
// (`check_workflow`) before it can be saved. The port-type matching here
// only narrows the choices offered; it never decides validity.

import type {
  CatalogNode,
  CatalogPort,
  WorkflowCatalog,
  WorkflowDataType,
  WorkflowDefinition,
  WorkflowGraph,
} from "../types";

export type Definition = WorkflowDefinition;
export type DefNode = Definition["nodes"][number];
export type DefEdge = Definition["edges"][number];
export interface PortRef {
  node: string;
  port: string;
}

/** Positions snap to this grid. */
export const GRID = 10;

export const snap = (value: number) => Math.round(value / GRID) * GRID;

/** The stored definition of a version shown as a diagram. */
export function definitionFromGraph(graph: WorkflowGraph, schemaVersion: number): Definition {
  return {
    schema_version: schemaVersion,
    name: graph.name,
    ...(graph.description ? { description: graph.description } : {}),
    nodes: graph.nodes.map((node) => ({
      id: node.id,
      type: node.kind,
      params: { ...node.params },
      ...(node.x !== null && node.y !== null ? { position: { x: node.x, y: node.y } } : {}),
    })),
    edges: graph.edges.map((edge) => ({
      from: { node: edge.fromNode, port: edge.fromPort },
      to: { node: edge.toNode, port: edge.toPort },
    })),
  };
}

export function specOf(catalog: WorkflowCatalog, kind: string): CatalogNode | undefined {
  return catalog.nodes.find((spec) => spec.kind === kind);
}

const ID_PATTERN = /^[a-z0-9_-]{1,40}$/;

export function isValidId(id: string): boolean {
  return ID_PATTERN.test(id);
}

/** A free id derived from the type, e.g. `bc_reconcile_2`. */
export function freeId(definition: Definition, kind: string): string {
  const base = (kind.split(".").pop() ?? "step").replace(/[^a-z0-9_-]/g, "_").slice(0, 34) || "step";
  const taken = new Set(definition.nodes.map((node) => node.id));
  if (!taken.has(base)) {
    return base;
  }
  for (let n = 2; ; n += 1) {
    const id = `${base}_${n}`;
    if (!taken.has(id)) {
      return id;
    }
  }
}

/** Parameters a new step starts with: the first option of a required choice. */
function initialParams(spec: CatalogNode): Record<string, unknown> {
  const params: Record<string, unknown> = {};
  for (const param of spec.params) {
    if (param.required && param.kind.kind === "choice") {
      params[param.name] = param.kind.options[0];
    }
  }
  return params;
}

export function addNode(
  definition: Definition,
  spec: CatalogNode,
  position: { x: number; y: number },
): { definition: Definition; id: string } {
  const id = freeId(definition, spec.kind);
  return {
    id,
    definition: {
      ...definition,
      nodes: [
        ...definition.nodes,
        { id, type: spec.kind, params: initialParams(spec), position: { x: snap(position.x), y: snap(position.y) } },
      ],
    },
  };
}

export function moveNode(definition: Definition, id: string, x: number, y: number): Definition {
  return {
    ...definition,
    nodes: definition.nodes.map((node) =>
      node.id === id ? { ...node, position: { x: snap(x), y: snap(y) } } : node,
    ),
  };
}

export function removeNode(definition: Definition, id: string): Definition {
  return {
    ...definition,
    nodes: definition.nodes.filter((node) => node.id !== id),
    edges: definition.edges.filter((edge) => edge.from.node !== id && edge.to.node !== id),
  };
}

/** Renames a step and its connections. Returns null when the id is taken or invalid. */
export function renameNode(definition: Definition, from: string, to: string): Definition | null {
  if (from === to) {
    return definition;
  }
  if (!isValidId(to) || definition.nodes.some((node) => node.id === to)) {
    return null;
  }
  const swap = (ref: PortRef) => (ref.node === from ? { ...ref, node: to } : ref);
  return {
    ...definition,
    nodes: definition.nodes.map((node) => (node.id === from ? { ...node, id: to } : node)),
    edges: definition.edges.map((edge) => ({ from: swap(edge.from), to: swap(edge.to) })),
  };
}

/** Sets (or, with `undefined`, removes) one parameter. */
export function setParam(definition: Definition, id: string, name: string, value: unknown): Definition {
  return {
    ...definition,
    nodes: definition.nodes.map((node) => {
      if (node.id !== id) {
        return node;
      }
      const params = { ...node.params };
      if (value === undefined || value === "") {
        delete params[name];
      } else {
        params[name] = value;
      }
      return { ...node, params };
    }),
  };
}

const samePort = (a: PortRef, b: PortRef) => a.node === b.node && a.port === b.port;

/**
 * Connects an output to an input. An input that takes one connection keeps
 * only the new one; the same connection is never added twice.
 */
export function connect(
  definition: Definition,
  catalog: WorkflowCatalog,
  from: PortRef,
  to: PortRef,
): Definition {
  if (definition.edges.some((edge) => samePort(edge.from, from) && samePort(edge.to, to))) {
    return definition;
  }
  const target = definition.nodes.find((node) => node.id === to.node);
  const port = target ? specOf(catalog, target.type)?.inputs.find((p) => p.name === to.port) : undefined;
  const edges = port?.many
    ? definition.edges
    : definition.edges.filter((edge) => !samePort(edge.to, to));
  return { ...definition, edges: [...edges, { from, to }] };
}

export function removeEdge(definition: Definition, index: number): Definition {
  return { ...definition, edges: definition.edges.filter((_, i) => i !== index) };
}

const fileTypes: Record<string, WorkflowDataType> = {
  daily_report: "DAILY_REPORT",
  invoice_detail: "INVOICE_DETAIL",
  return_detail: "RETURN_DETAIL",
};

/** A port's data type with the step's parameters; null when not decided yet. */
export function portType(port: CatalogPort, params: Record<string, unknown>): WorkflowDataType | null {
  if (port.data.kind === "fixed") {
    return port.data.type;
  }
  return typeof params.file === "string" ? (fileTypes[params.file] ?? null) : null;
}

export interface Target extends PortRef {
  label: string;
}

/** Inputs an output could be connected to (same data type, not itself). */
export function compatibleTargets(
  definition: Definition,
  catalog: WorkflowCatalog,
  from: PortRef,
): Target[] {
  const source = definition.nodes.find((node) => node.id === from.node);
  const sourceSpec = source ? specOf(catalog, source.type) : undefined;
  const out = sourceSpec?.outputs.find((port) => port.name === from.port);
  if (!source || !out) {
    return [];
  }
  const type = portType(out, source.params);
  const targets: Target[] = [];
  for (const node of definition.nodes) {
    if (node.id === source.id) {
      continue;
    }
    const spec = specOf(catalog, node.type);
    for (const input of spec?.inputs ?? []) {
      const inputType = portType(input, node.params);
      if (type && inputType && type !== inputType) {
        continue;
      }
      targets.push({ node: node.id, port: input.name, label: `${spec?.label ?? node.type} (${node.id}) · ${input.name}` });
    }
  }
  return targets;
}

// --- Comparing two versions (WF-041) --------------------------------------

export interface NodeChange {
  id: string;
  /** What differs: "type", "params", "position". */
  fields: string[];
}

export interface DefinitionDiff {
  nameChanged: boolean;
  descriptionChanged: boolean;
  added: string[];
  removed: string[];
  changed: NodeChange[];
  edgesAdded: DefEdge[];
  edgesRemoved: DefEdge[];
}

const edgeKey = (edge: DefEdge) => `${edge.from.node}.${edge.from.port}→${edge.to.node}.${edge.to.port}`;

/** Stable JSON for comparing parameter objects regardless of key order. */
function canonical(value: unknown): string {
  if (Array.isArray(value)) {
    return `[${value.map(canonical).join(",")}]`;
  }
  if (value && typeof value === "object") {
    const entries = Object.entries(value as Record<string, unknown>).sort(([a], [b]) => a.localeCompare(b));
    return `{${entries.map(([k, v]) => `${JSON.stringify(k)}:${canonical(v)}`).join(",")}}`;
  }
  return JSON.stringify(value);
}

/** What changed from `before` to `after`, by step id and connection. */
export function diffDefinitions(before: Definition, after: Definition): DefinitionDiff {
  const old = new Map(before.nodes.map((node) => [node.id, node]));
  const now = new Map(after.nodes.map((node) => [node.id, node]));
  const changed: NodeChange[] = [];
  for (const node of after.nodes) {
    const previous = old.get(node.id);
    if (!previous) {
      continue;
    }
    const fields: string[] = [];
    if (previous.type !== node.type) {
      fields.push("type");
    }
    if (canonical(previous.params) !== canonical(node.params)) {
      fields.push("params");
    }
    if (canonical(previous.position ?? null) !== canonical(node.position ?? null)) {
      fields.push("position");
    }
    if (fields.length > 0) {
      changed.push({ id: node.id, fields });
    }
  }
  const oldEdges = new Set(before.edges.map(edgeKey));
  const newEdges = new Set(after.edges.map(edgeKey));
  return {
    nameChanged: before.name !== after.name,
    descriptionChanged: (before.description ?? "") !== (after.description ?? ""),
    added: after.nodes.filter((node) => !old.has(node.id)).map((node) => node.id),
    removed: before.nodes.filter((node) => !now.has(node.id)).map((node) => node.id),
    changed,
    edgesAdded: after.edges.filter((edge) => !oldEdges.has(edgeKey(edge))),
    edgesRemoved: before.edges.filter((edge) => !newEdges.has(edgeKey(edge))),
  };
}

export function isEmptyDiff(diff: DefinitionDiff): boolean {
  return (
    !diff.nameChanged &&
    !diff.descriptionChanged &&
    diff.added.length + diff.removed.length + diff.changed.length === 0 &&
    diff.edgesAdded.length + diff.edgesRemoved.length === 0
  );
}

export function sameDefinition(a: Definition, b: Definition): boolean {
  return canonical(a) === canonical(b);
}

/** Steps that compare two files and have a reconcile configuration. */
export const COMPARE_KINDS = ["rule.bc_reconcile", "rule.return_reconcile"];

/** Steps whose file columns are configured in the mapping settings. */
export const COLUMN_FILES: Record<string, string> = {
  "source.daily_report": "daily_report",
  "source.invoice_detail": "invoice_detail",
  "source.return_detail": "return_detail",
};

/** The file a step reads, when its columns can be configured; else null. */
export function columnFileOf(node: { type: string; params: Record<string, unknown> }): string | null {
  if (COLUMN_FILES[node.type]) {
    return COLUMN_FILES[node.type];
  }
  if (node.type === "import.map_columns" && typeof node.params.file === "string") {
    return node.params.file;
  }
  return null;
}

function inputsComplete(definition: Definition, catalog: WorkflowCatalog, id: string): boolean {
  const node = definition.nodes.find((item) => item.id === id);
  const spec = node ? specOf(catalog, node.type) : undefined;
  if (!spec || spec.inputs.length === 0) {
    return false;
  }
  return spec.inputs.every((port) => definition.edges.some((edge) => edge.to.node === id && edge.to.port === port.name));
}

/**
 * The compare step whose inputs a change has just completed (every input
 * connected now, not before), so the editor can open its configuration.
 */
export function completedCompare(before: Definition, after: Definition, catalog: WorkflowCatalog): string | null {
  const found = after.nodes.find(
    (node) =>
      COMPARE_KINDS.includes(node.type) &&
      inputsComplete(after, catalog, node.id) &&
      !inputsComplete(before, catalog, node.id),
  );
  return found?.id ?? null;
}
