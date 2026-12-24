// CR-027: the "Gom nhóm" step in the editor. The Rust core groups the table
// when the workflow runs (`user_steps::group_table`); these helpers only read
// and write the step's parameters and name the columns it gives.

import type { SchemaColumn, TableGroupParams } from '../types';
import { LINK_KIND, textList } from './tableFilter';

export const GROUP_KIND = 'table.group';
/** Limits of the step's parameters (`catalog.rs`). */
export const MAX_GROUP_BY = 3;

/** What the step does with one column of its input. */
export type GroupHow = 'by' | 'once' | 'sum' | 'join' | 'drop';

/** The step's parameters as stored on the node. */
export const groupOf = (params: Record<string, unknown>): TableGroupParams => ({
  group_by: textList(params.group_by),
  once: textList(params.once),
  sum: textList(params.sum),
  join: textList(params.join),
});

/**
 * The "Nhóm theo" columns of the last Gom nhóm step on the way to a step, when
 * they are all among `keys`: then every key is on one line only (unique on
 * those columns means unique on the keys too). Otherwise undefined.
 */
export function groupedOnKeys(steps: { type: string; params: Record<string, unknown> }[], keys: string[]): string[] | undefined {
  // A "Ghép bảng" step gives a line per match: no longer one per group.
  const last = steps.filter((step) => step.type === GROUP_KIND || step.type === LINK_KIND).at(-1);
  const by = last?.type === GROUP_KIND ? groupOf(last.params).group_by : [];
  return by.length > 0 && by.every((column) => keys.includes(column)) ? by : undefined;
}

/** How a column is used, from the step's parameters. */
export function howOf(group: TableGroupParams, key: string): GroupHow {
  if (group.group_by.includes(key)) return 'by';
  if (group.once?.includes(key)) return 'once';
  if (group.sum?.includes(key)) return 'sum';
  if (group.join?.includes(key)) return 'join';
  return 'drop';
}

/** The ways a column of `type` can be taken (Rust refuses the others). */
export function hows(type: SchemaColumn['type']): GroupHow[] {
  const all: GroupHow[] = ['drop', 'by', 'once'];
  if (type === 'MONEY' || type === 'QUANTITY') all.push('sum');
  if (type === 'TEXT' || type === 'CODE') all.push('join');
  return all;
}

/** Parameters from a choice per column; empty lists are left out (the validator wants 1..n items). */
export function groupParams(
  choice: Record<string, GroupHow>,
  order: string[],
): Record<string, unknown> {
  const of = (how: GroupHow) => order.filter((key) => choice[key] === how);
  const params: Record<string, unknown> = { group_by: of('by') };
  for (const how of ['once', 'sum', 'join'] as const) {
    if (of(how).length > 0) params[how] = of(how);
  }
  return params;
}

/** The grouped table's columns, as Rust gives them: the chosen ones in input order; a joined column is text. */
export const groupedColumns = (
  columns: SchemaColumn[],
  group: TableGroupParams,
): SchemaColumn[] =>
  columns
    .filter((c) => howOf(group, c.key) !== 'drop')
    .map((c) =>
      group.join?.includes(c.key) ? { ...c, type: 'TEXT' as const } : c,
    );

/** What still blocks the step, in plain words (Rust checks again when it runs). */
export function groupProblems(group: TableGroupParams): string[] {
  const problems: string[] = [];
  if (group.group_by.length === 0 || group.group_by.length > MAX_GROUP_BY) {
    problems.push(`Chọn 1–${MAX_GROUP_BY} cột “Nhóm theo”.`);
  }
  if (
    (group.once?.length ?? 0) +
      (group.sum?.length ?? 0) +
      (group.join?.length ?? 0) ===
    0
  ) {
    problems.push('Chọn ít nhất một cột để lấy.');
  }
  return problems;
}
