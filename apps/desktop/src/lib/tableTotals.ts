// CR-034: the "Tính tổng" step in the editor. The Rust core sums the columns
// when the workflow runs (`user_steps::totals_table`); these helpers only read
// and write the step's parameters, check a draft and name the columns it gives.

import type { SchemaColumn } from '../types';

export const TOTALS_KIND = 'table.totals';
/** Limits of the step's parameters (`catalog.rs`). */
export const MAX_TOTALS = 50;
export const MAX_TOTAL_COLUMNS = 20;

export type TotalSide = 'left' | 'right';
export interface TotalColumn {
  side: TotalSide;
  column: string;
}
export interface TotalDraft {
  id: string;
  name: string;
  columns: TotalColumn[];
}

/** A column a total can sum: Tiền or Số lượng. */
export const summable = (c: SchemaColumn) => c.type === 'MONEY' || c.type === 'QUANTITY';

/** The step's totals as stored on the node; anything malformed is left out. */
export function totalsOf(params: Record<string, unknown>): TotalDraft[] {
  const list = Array.isArray(params.totals) ? params.totals : [];
  return list.flatMap((item) => {
    if (!item || typeof item !== 'object') return [];
    const { id, name, columns } = item as Record<string, unknown>;
    if (typeof id !== 'string' || typeof name !== 'string') return [];
    const cols = (Array.isArray(columns) ? columns : []).flatMap((c) => {
      const { side, column } = (c ?? {}) as Record<string, unknown>;
      return (side === 'left' || side === 'right') && typeof column === 'string' ? [{ side, column } as TotalColumn] : [];
    });
    return [{ id, name, columns: cols }];
  });
}

/** A new total's id: `t1`, `t2`… not already used. */
export function nextTotalId(totals: TotalDraft[]): string {
  const used = new Set(totals.map((t) => t.id));
  let n = totals.length + 1;
  while (used.has(`t${n}`)) n += 1;
  return `t${n}`;
}

/** What stops the draft from being saved, in words (the core checks again when it runs). */
export function totalsProblems(totals: TotalDraft[], left: SchemaColumn[], right: SchemaColumn[] | null): string[] {
  const problems: string[] = [];
  if (totals.length === 0) problems.push('Thêm ít nhất một tổng.');
  if (totals.length > MAX_TOTALS) problems.push(`Tối đa ${MAX_TOTALS} tổng.`);
  const names = new Set<string>();
  totals.forEach((t, index) => {
    const label = t.name.trim() || `Tổng ${index + 1}`;
    if (!t.name.trim()) problems.push(`${label}: chưa đặt tên.`);
    else if (names.has(t.name.trim().toLowerCase())) problems.push(`${label}: trùng tên với tổng khác.`);
    names.add(t.name.trim().toLowerCase());
    if (t.columns.length === 0) problems.push(`${label}: chưa chọn cột.`);
    if (t.columns.length > MAX_TOTAL_COLUMNS) problems.push(`${label}: tối đa ${MAX_TOTAL_COLUMNS} cột.`);
    const types = new Set<string>();
    for (const c of t.columns) {
      const side = c.side === 'left' ? left : right;
      const spec = side?.find((s) => s.key === c.column);
      if (!side) problems.push(`${label}: chưa nối bảng phải.`);
      else if (!c.column) problems.push(`${label}: còn ô chọn cột trống.`);
      else if (!spec || !summable(spec)) problems.push(`${label}: cột “${c.column}” không phải Tiền hay Số lượng.`);
      else types.add(spec.type);
    }
    if (types.size > 1) problems.push(`${label}: không cộng cột Tiền với cột Số lượng.`);
  });
  return [...new Set(problems)];
}

/** The columns the step gives a following check: one per total (key = id, label = name). */
export function totalsColumns(totals: TotalDraft[], left: SchemaColumn[], right: SchemaColumn[] | null): SchemaColumn[] {
  return totals.map((t) => {
    const first = t.columns[0];
    const side = first?.side === 'right' ? right : left;
    const type = side?.find((s) => s.key === first?.column)?.type === 'QUANTITY' ? 'QUANTITY' : 'MONEY';
    return { key: t.id, label: t.name, type, required: false };
  });
}
