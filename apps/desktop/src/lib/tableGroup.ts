// CR-027: the "Gom nhóm" step in the editor. The Rust core groups the table
// when the workflow runs (`user_steps::group_table`); these helpers only read
// and write the step's parameters and name the columns it gives.

import type { SchemaColumn, TableGroupParams } from '../types';
import { LINK_KIND, textList } from './tableFilter';

export const GROUP_KIND = 'table.group';
/** Limits of the step's parameters (`catalog.rs`). */
export const MAX_GROUP_BY = 5;

/** What the step does with one column of its input. */
export type GroupHow = 'by' | 'once' | 'sum' | 'join' | 'drop';

/** The step's parameters as stored on the node. */
export const groupOf = (params: Record<string, unknown>): TableGroupParams => ({
  group_by: textList(params.group_by),
  once: textList(params.once),
  sum: textList(params.sum),
  join: textList(params.join),
  min: textList(params.min),
  max: textList(params.max),
  by_day: textList(params.by_day),
  by_month: textList(params.by_month),
  ...(params.count === 'lines' ? { count: 'lines' as const } : {}),
});

/** How a date column is grouped: by the exact time in the file, by day or by month. */
export type DateUnit = 'time' | 'day' | 'month';

/** What the dialog holds of one column. */
export interface ColumnChoice {
  how: GroupHow;
  min: boolean;
  max: boolean;
  unit: DateUnit;
}

export const choiceOf = (group: TableGroupParams, key: string): ColumnChoice => ({
  how: howOf(group, key),
  min: group.min?.includes(key) ?? false,
  max: group.max?.includes(key) ?? false,
  unit: group.by_day?.includes(key) ? 'day' : group.by_month?.includes(key) ? 'month' : 'time',
});

/** Whether a column of `type` has a smallest and a largest value (Rust refuses the others). */
export const hasExtremes = (type: SchemaColumn['type']) =>
  type === 'MONEY' || type === 'QUANTITY' || type === 'DATE_TIME';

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
  choice: Record<string, ColumnChoice>,
  order: string[],
  count = false,
): Record<string, unknown> {
  const of = (test: (c: ColumnChoice) => boolean) =>
    order.filter((key) => choice[key] && test(choice[key]));
  const lists = {
    once: of((c) => c.how === 'once'),
    sum: of((c) => c.how === 'sum'),
    join: of((c) => c.how === 'join'),
    // A grouping column has one value per group.
    min: of((c) => c.min && c.how !== 'by'),
    max: of((c) => c.max && c.how !== 'by'),
    by_day: of((c) => c.how === 'by' && c.unit === 'day'),
    by_month: of((c) => c.how === 'by' && c.unit === 'month'),
  };
  return {
    group_by: of((c) => c.how === 'by'),
    ...Object.fromEntries(Object.entries(lists).filter(([, keys]) => keys.length > 0)),
    ...(count ? { count: 'lines' } : {}),
  };
}

/**
 * The grouped table's columns, as Rust gives them (`TableGroup::columns`): the
 * chosen ones in input order, a joined column or a month as text, each
 * followed by its smallest and largest; then the number of lines.
 */
export function groupedColumns(columns: SchemaColumn[], group: TableGroupParams): SchemaColumn[] {
  const made = (key: string, label: string, type: SchemaColumn['type']): SchemaColumn => ({
    key,
    label,
    type,
    required: false,
  });
  const out = columns.flatMap((c) => {
    const name = c.label ?? c.letter ?? c.key;
    const text = group.join?.includes(c.key) || group.by_month?.includes(c.key);
    return [
      ...(howOf(group, c.key) === 'drop' ? [] : [text ? { ...c, type: 'TEXT' as const } : c]),
      ...(group.min?.includes(c.key) ? [made(`${c.key}_min`, `${name} (nhỏ nhất)`, c.type)] : []),
      ...(group.max?.includes(c.key) ? [made(`${c.key}_max`, `${name} (lớn nhất)`, c.type)] : []),
    ];
  });
  return group.count ? [...out, made('row_count', 'Số dòng', 'QUANTITY')] : out;
}

/** What still blocks the step, in plain words (Rust checks again when it runs). */
export function groupProblems(group: TableGroupParams): string[] {
  const problems: string[] = [];
  if (group.group_by.length === 0 || group.group_by.length > MAX_GROUP_BY) {
    problems.push(`Chọn 1–${MAX_GROUP_BY} cột “Nhóm theo”.`);
  }
  if (!group.count && [group.once, group.sum, group.join, group.min, group.max].every((keys) => !keys?.length)) {
    problems.push('Chọn ít nhất một cột để lấy, hoặc đếm số dòng.');
  }
  return problems;
}
