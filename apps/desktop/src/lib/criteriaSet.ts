// Criterion targets shared by the criteria editor (WF-075, WF-090, WF-125):
// a column or a column group, and its tests. Rust validates when saving.

import { groupNameKey } from "./sourceSchema";
import operatorsSeed from "../seeds/operators.json";
import { opOptions, optionsFor } from "./cells";
import type { CellOp, OpOption } from "./cells";
import type { ColumnGroupDefinition, OperatorInfo, SchemaColumn } from "../types";

// shortcut: tests run without the IPC, so they use the catalog copy that
// operators_test.rs keeps equal to the Rust enums; the editor passes the one
// `list_operators` returned.
export const SEED_OPTIONS: OpOption[] = opOptions(operatorsSeed as OperatorInfo[]);
/** WF-090: the only tests a column group takes. */
export const GROUP_TESTS = [
  { op: "HAS_VALUE", label: "có giá trị" },
  { op: "IS_EMPTY", label: "để trống" },
] as const;

/** Picker value of a group, so groups and columns share one list. */
const GROUP_TARGET = "group:";

/** Groups of the file schema whose columns are all in the table read (CR-004 §4.5). */
export const usableGroups = (groups: ColumnGroupDefinition[], columns: SchemaColumn[]) =>
  groups.filter((g) => g.columns.every((k) => columns.some((c) => c.key === k)));

const findGroup = (groups: ColumnGroupDefinition[], name: string) =>
  groups.find((g) => groupNameKey(g.name) === groupNameKey(name));

/** A group of whole-group columns is read once per group, without "ít nhất 1 dòng / mọi dòng". */
const wholeGroup = (group: ColumnGroupDefinition, columns: SchemaColumn[]) =>
  group.columns.every((k) => columns.find((c) => c.key === k)?.group_value);

/** The picker value of a criterion: its column key, or its group. */
export const targetOf = (c: { column: string; group: string }) => (c.group ? GROUP_TARGET + c.group : c.column);

/** The draft fields for a picked column or group; the test is kept when it still applies. */
export function pickTarget(
  value: string,
  op: CellOp,
  columns: SchemaColumn[],
  options: OpOption[] = SEED_OPTIONS,
): { column: string; group: string; op: CellOp } {
  if (value.startsWith(GROUP_TARGET)) {
    return { column: "", group: value.slice(GROUP_TARGET.length), op: op === "IS_EMPTY" ? op : "HAS_VALUE" };
  }
  const allowed = optionsFor(columns.find((c) => c.key === value)?.type, options, op);
  return { column: value, group: "", op: allowed.some((t) => t.op === op) ? op : (allowed[0]?.op ?? "HAS_VALUE") };
}

/** Whether a criterion needs "ít nhất 1 dòng / mọi dòng" when read per group. */
export function needsQuantifier(
  c: { column: string; group: string },
  columns: SchemaColumn[],
  groups: ColumnGroupDefinition[],
): boolean {
  if (c.group) {
    const group = findGroup(groups, c.group);
    return !!group && !wholeGroup(group, columns);
  }
  return !columns.find((col) => col.key === c.column)?.group_value;
}
