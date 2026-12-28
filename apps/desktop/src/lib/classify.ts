// CR-044 §5: the "Phân loại" step in the editor. Which class a row belongs to
// is decided by the Rust core; these helpers read and write the step's
// parameters and find the later steps a change touches. The names of the
// classes live in the step, their conditions in a saved classification.

import { MAX_CONDITIONS, criterionItem, nextId, toCriterionDefinition } from "./conditionalDraft";
import type { ConditionItem, CriterionItem } from "./conditionalDraft";
import { cellProblem } from "./cells";
import type { OpOption } from "./cells";
import { tableSource, textList, LINK_KIND, everyStep } from "./tableFilter";
import { linkDraft } from "./tableLink";
import { keyFromLabel } from "./sourceSchema";
import { formatNumber } from "./format";
import { CLASS_PORT } from "./workflowEditor";
import type { DefNode, Definition } from "./workflowEditor";
import type { ClassificationDefinition, CriterionDefinition, RunBranch, SchemaColumn } from "../types";

/** Limits of the step (`catalog.rs`, `classification.rs`). */
export const MAX_CLASSES = 12;
export const MAX_CLASS_NAME = 80;
/** The step's fixed outputs: a class cannot take their names (`validate.rs`). */
const FIXED_NAMES = ["chưa phân loại", "chưa đủ dữ liệu", "tất cả"];

export interface ClassItem {
  id: string;
  name: string;
  when: ConditionItem[];
}

export interface ClassifyDraft {
  /** The result column's name. */
  name: string;
  criteria: CriterionItem[];
  classes: ClassItem[];
}

const same = (text: string) => text.trim().toLocaleLowerCase("vi");

/** The classes a step names, in order. */
export function classesOf(params: Record<string, unknown>): { id: string; name: string }[] {
  return (Array.isArray(params.classes) ? params.classes : []).flatMap((item: { id?: unknown; name?: unknown } | null) =>
    typeof item?.id === "string" && typeof item.name === "string" ? [{ id: item.id, name: item.name }] : [],
  );
}

/** What the dialog edits: the step's names with the conditions of its saved classification. */
export function classifyDraft(params: Record<string, unknown>, saved: ClassificationDefinition | null): ClassifyDraft {
  return {
    name: typeof params.column_name === "string" ? params.column_name : "",
    criteria: (saved?.criteria ?? []).map(criterionItem),
    classes: classesOf(params).map((c) => ({
      ...c,
      when: (saved?.classes.find((x) => x.id === c.id)?.when ?? []).map((w) => ({
        criterion: w.criterion,
        holds: w.holds,
        or: w.or ?? false,
      })),
    })),
  };
}

/** A new class; `had` are the ids the step had, so that a wire of a deleted class never becomes this one's. */
export const newClass = (draft: ClassifyDraft, had: string[]): ClassItem => ({
  id: nextId("l", [...new Set([...had, ...draft.classes.map((c) => c.id)])]),
  name: "",
  when: [],
});

/** The stored conditions: no class name, and only the criteria a class uses. */
export function toClassification(draft: ClassifyDraft): ClassificationDefinition {
  const used = new Set(draft.classes.flatMap((c) => c.when.map((w) => w.criterion)));
  return {
    name: draft.name.trim(),
    criteria: draft.criteria
      .filter((c) => used.has(c.id))
      .map((c) => ({ ...toCriterionDefinition(c), ...(c.lib ? { lib: c.lib } : {}) })),
    classes: draft.classes.map((c) => ({
      id: c.id,
      when: c.when.map((w, i) => ({ criterion: w.criterion, holds: w.holds, ...(w.or && i > 0 ? { or: true } : {}) })),
    })),
  };
}

/** What still blocks saving, in plain words (the full check runs in Rust). */
export function classifyProblems(draft: ClassifyDraft, columns: SchemaColumn[], options: OpOption[]): string[] {
  const problems: string[] = [];
  const name = same(draft.name);
  if (!name) {
    problems.push("Đặt tên cột kết quả.");
  } else if (columns.some((c) => same(c.label || c.key) === name)) {
    problems.push(`Bảng vào đã có cột “${draft.name.trim()}”; đặt tên cột kết quả khác.`);
  }
  if (draft.classes.length === 0 || draft.classes.length > MAX_CLASSES) {
    problems.push(`Cần 1–${MAX_CLASSES} loại.`);
  }
  draft.classes.forEach((c, index) => {
    const where = c.name.trim() || `Loại ${index + 1}`;
    if (!c.name.trim()) {
      problems.push(`Loại ${index + 1}: đặt tên.`);
    } else if (FIXED_NAMES.includes(same(c.name))) {
      problems.push(`${where}: trùng tên nhánh có sẵn.`);
    } else if (draft.classes.findIndex((x) => same(x.name) === same(c.name)) !== index) {
      problems.push(`${where}: trùng tên loại khác.`);
    }
    if (c.when.length === 0) {
      problems.push(`${where}: thêm điều kiện.`);
    } else if (c.when.length > MAX_CONDITIONS) {
      problems.push(`${where}: tối đa ${MAX_CONDITIONS} điều kiện.`);
    }
    if (c.when.some((w) => !draft.criteria.some((x) => x.id === w.criterion))) {
      problems.push(`${where}: chọn tiêu chí cho mọi điều kiện.`);
    }
  });
  const used = new Set(draft.classes.flatMap((c) => c.when.map((w) => w.criterion)));
  for (const c of draft.criteria.filter((x) => used.has(x.id))) {
    const column = columns.find((x) => x.key === c.column);
    const title = c.label.trim() || c.id;
    const problem = !c.label.trim() ? "đặt tên tiêu chí." : column ? cellProblem(c, column.type, columns, options) : "chọn cột.";
    if (problem) {
      problems.push(`${title}: ${problem}`);
    }
  }
  return problems;
}

/**
 * The step's parameters. The key of the result column is made once and kept
 * when the user renames the column, so later steps keep reading it.
 */
export function classifyParams(
  params: Record<string, unknown>,
  draft: ClassifyDraft,
  classification: string,
  columns: SchemaColumn[],
): Record<string, unknown> {
  // Every save makes a new classification, so there is no version to pin.
  const { classification_version: _pinned, ...rest } = params;
  const taken = new Set(columns.map((c) => c.key));
  const kept = typeof params.column === "string" && params.column && !taken.has(params.column) ? params.column : null;
  return {
    ...rest,
    classification,
    classes: draft.classes.map((c) => ({ id: c.id, name: c.name.trim() })),
    column: kept ?? keyFromLabel(draft.name, taken),
    column_name: draft.name.trim(),
  };
}

/** The steps a class is wired to. */
export function classTargets(definition: Definition, node: string, classId: string): DefNode[] {
  const ids = new Set(
    definition.edges.filter((e) => e.from.node === node && e.from.port === CLASS_PORT + classId).map((e) => e.to.node),
  );
  return definition.nodes.filter((n) => ids.has(n.id));
}

/** The step with new parameters, without the wires of the classes it no longer has. */
export function withClasses(definition: Definition, node: string, params: Record<string, unknown>): Definition {
  const ports = new Set(classesOf(params).map((c) => CLASS_PORT + c.id));
  return {
    ...definition,
    nodes: definition.nodes.map((n) => (n.id === node ? { ...n, params } : n)),
    edges: definition.edges.filter(
      (e) => e.from.node !== node || !e.from.port.startsWith(CLASS_PORT) || ports.has(e.from.port),
    ),
  };
}

const textsIn = (value: unknown): string[] =>
  typeof value === "string"
    ? [value]
    : value && typeof value === "object"
      ? Object.entries(value).flatMap(([key, item]) => (key === "op" || key === "cmp" || key === "column" ? [] : textsIn(item)))
      : [];

/**
 * Later steps that compare the step's result column with the class `name`: a
 * "Lọc bảng" keeping its rows, or a criterion on that column (`criteriaOf`
 * gives a step's criteria). They stop matching when the class is renamed.
 * shortcut: a "Đối soát" step comparing two class columns is not looked into.
 */
export function stepsNaming(
  definition: Definition,
  node: string,
  name: string,
  criteriaOf: (node: DefNode) => CriterionDefinition[],
): DefNode[] {
  const wanted = same(name);
  const column = definition.nodes.find((n) => n.id === node)?.params.column;
  if (!wanted || typeof column !== "string") {
    return [];
  }
  // A "Ghép bảng" step may give the column another key, one after another.
  const keys = new Set([column]);
  const taken = definition.nodes.flatMap((n) => (n.type === LINK_KIND ? (linkDraft(n.params)?.columns ?? []) : []));
  for (let before = 0; before < keys.size; ) {
    before = keys.size;
    taken.filter((c) => keys.has(c.column)).forEach((c) => keys.add(c.key));
  }
  return definition.nodes.filter((n) => {
    if (!everyStep(tableSource(definition, n.id, "table")).some((s) => s.id === node)) {
      return false;
    }
    if (keys.has(String(n.params.row_column)) && textList(n.params.row_values).some((v) => same(v) === wanted)) {
      return true;
    }
    return criteriaOf(n).some((c) => keys.has(c.column) && textsIn(c.test).some((t) => same(t) && wanted.includes(same(t))));
  });
}

/** The output of rows that could not be decided (`catalog.rs`). */
export const INSUFFICIENT_PORT = 'insufficient';

/** The counts are of groups a "Kiểm tra" step judged (CR-044 §5.2), not of a "Phân loại" step's rows. */
export const countsGroups = (branches: RunBranch[]) => branches.some(({ port }) => port === 'pass');

/** The keys an "Đối soát" step could not compare (`UNDECIDED_KEYS` in `workflow.rs`). */
export const UNDECIDED_KEYS_PORT = 'undecided_keys';

/** What a step's counts are of. */
type Unit = 'dòng' | 'nhóm' | 'mã';

export const unitOf = (branches: RunBranch[]): Unit =>
  branches.some(({ port }) => port === UNDECIDED_KEYS_PORT) ? 'mã' : countsGroups(branches) ? 'nhóm' : 'dòng';

/** The steps of a run with undecided rows, groups or keys: such a run is never a clean result. */
export const undecidedSteps = (
  nodes: { nodeId: string; branches?: RunBranch[] }[],
): { nodeId: string; records: number; unit: Unit }[] =>
  nodes.flatMap(({ nodeId, branches = [] }) =>
    branches
      .filter(({ port, records }) => (port === INSUFFICIENT_PORT || port === UNDECIDED_KEYS_PORT) && records > 0)
      .map(({ records }) => ({ nodeId, records, unit: unitOf(branches) })),
  );

/** "3 dòng, 1 nhóm và 5 mã": what a run could not decide; "" when nothing. */
export function undecidedText(nodes: { nodeId: string; branches?: RunBranch[] }[]): string {
  const steps = undecidedSteps(nodes);
  const parts = (['dòng', 'nhóm', 'mã'] as const).flatMap((unit) => {
    const count = steps.filter((s) => s.unit === unit).reduce((sum, { records }) => sum + records, 0);
    return count > 0 ? `${formatNumber(count)} ${unit}` : [];
  });
  return parts.length > 1 ? `${parts.slice(0, -1).join(', ')} và ${parts.at(-1)}` : (parts[0] ?? '');
}
