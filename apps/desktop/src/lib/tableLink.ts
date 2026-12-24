// CR-044 §4, §6: the "Ghép bảng" step and its "Thẻ đơn". The Rust core joins the
// tables when the workflow runs (`audit_core::link`); these helpers only read
// and write the step's parameters, name the columns it gives and lay out a card.

import type { SchemaColumn, SourceRecord, SourceRow } from "../types";
import { LINK_KIND } from "./tableFilter";
import { GROUP_KIND, groupOf } from "./tableGroup";
import type { Definition } from "./workflowEditor";

/** Limits of the step's parameters (`catalog.rs`). */
export const MAX_LINK_KEYS = 5;
export const MAX_LINK_CONDITIONS = 5;
export const MAX_LINK_COLUMNS = 100;
export const MAX_LINK_MINUTES = 527_040;
const MAX_CHARS = 80;

export type LinkSide = "left" | "right";
export type LinkOp = "EQ" | "NE" | "GT" | "LT";
export const LINK_OPS: { op: LinkOp; label: string }[] = [
  { op: "EQ", label: "bằng" },
  { op: "NE", label: "khác" },
  { op: "GT", label: "lớn hơn" },
  { op: "LT", label: "nhỏ hơn" },
];

export interface LinkPair {
  left: string;
  right: string;
}
export interface LinkColumn {
  side: LinkSide;
  column: string;
  /** Its key and name in the step's output. */
  key: string;
  name: string;
}
export interface LinkDraft {
  id: string;
  name: string;
  keys: LinkPair[];
  conditions: (LinkPair & { op: LinkOp })[];
  /** Minutes as typed; blank = no limit. */
  time: (LinkPair & { before: string; after: string }) | null;
  columns: LinkColumn[];
}

/** The step's parameters as stored on the node; `null` before it is set up. */
export function linkDraft(params: Record<string, unknown>): LinkDraft | null {
  const link = params.link as
    | (Omit<LinkDraft, "time" | "conditions"> & {
        conditions?: LinkDraft["conditions"];
        time?: LinkPair & { before_minutes?: number; after_minutes?: number };
      })
    | undefined;
  if (!link || !Array.isArray(link.keys) || !Array.isArray(link.columns)) {
    return null;
  }
  const { id, name, keys, columns, time } = link;
  return {
    id,
    name,
    keys,
    conditions: link.conditions ?? [],
    time: time
      ? { left: time.left, right: time.right, before: String(time.before_minutes ?? ""), after: String(time.after_minutes ?? "") }
      : null,
    columns,
  };
}

const minutes = (text: string) => (text.trim() === "" ? undefined : Number(text.trim()));

/** The step's parameters for a draft without problems. */
export function linkParams(params: Record<string, unknown>, draft: LinkDraft): Record<string, unknown> {
  const link: Record<string, unknown> = {
    id: draft.id,
    name: draft.name.trim(),
    keys: draft.keys,
    columns: draft.columns.map((c) => ({ ...c, name: c.name.trim() })),
  };
  if (draft.conditions.length > 0) {
    link.conditions = draft.conditions;
  }
  if (draft.time) {
    const { left, right } = draft.time;
    const before = minutes(draft.time.before);
    const after = minutes(draft.time.after);
    link.time = {
      left,
      right,
      ...(before === undefined ? {} : { before_minutes: before }),
      ...(after === undefined ? {} : { after_minutes: after }),
    };
  }
  return { ...params, link };
}

const nameOf = (c: SchemaColumn) => c.label ?? c.key;

/** The draft with a column taken or left out; the left ones come first, in the order of their table. */
export function toggleColumn(draft: LinkDraft, side: LinkSide, column: SchemaColumn, on: boolean): LinkDraft {
  const rest = draft.columns.filter((c) => c.side !== side || c.column !== column.key);
  if (!on) {
    return { ...draft, columns: rest };
  }
  const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
  const name = nameOf(column).slice(0, MAX_CHARS);
  const suffix = side === "left" ? " (bảng trái)" : " (bảng phải)";
  const taken: LinkColumn = {
    side,
    column: column.key,
    key: rest.some((c) => c.key === column.key) ? `${draft.id}_${column.key}`.slice(0, MAX_CHARS) : column.key,
    name: rest.some((c) => same(c.name, name)) ? name.slice(0, MAX_CHARS - suffix.length) + suffix : name,
  };
  const all = [...rest, taken];
  return { ...draft, columns: [...all.filter((c) => c.side === "left"), ...all.filter((c) => c.side === "right")] };
}

/** A new step: every column of both tables, one empty key pair. */
export function newLink(definition: Definition, left: SchemaColumn[], right: SchemaColumn[]): LinkDraft {
  const used = new Set(definition.nodes.map((n) => (n.type === LINK_KIND ? linkDraft(n.params)?.id : undefined)));
  let n = 1;
  while (used.has(`g${n}`)) n += 1;
  const empty: LinkDraft = { id: `g${n}`, name: "", keys: [{ left: "", right: "" }], conditions: [], time: null, columns: [] };
  const withLeft = left.reduce((draft, c) => toggleColumn(draft, "left", c, true), empty);
  return right.reduce((draft, c) => toggleColumn(draft, "right", c, true), withLeft);
}

/** Text with text, money with money, number with number, date with date (as the core). */
const family = (c: SchemaColumn) =>
  c.type === "CODE" || c.type === "TEXT" ? "TEXT" : c.type === "QUANTITY" || c.type === "PERCENT" ? "NUMBER" : c.type;
export const comparable = (a: SchemaColumn, b: SchemaColumn, op: LinkOp = "EQ") =>
  family(a) === family(b) && (op === "EQ" || op === "NE" || family(a) !== "TEXT");

/** What stops the draft from being saved, in words (the core checks again when it runs). */
export function linkProblems(draft: LinkDraft, left: SchemaColumn[], right: SchemaColumn[]): string[] {
  const problems: string[] = [];
  const find = (side: LinkSide, key: string) => {
    const found = (side === "left" ? left : right).find((c) => c.key === key);
    if (!key) problems.push("Còn ô chọn cột trống.");
    else if (!found) problems.push(`Bảng ${side === "left" ? "trái" : "phải"} không còn cột “${key}”: chọn cột khác hoặc bỏ đi.`);
    return found;
  };
  if (!draft.name.trim()) problems.push("Đặt tên cho bảng được ghép vào.");
  if (draft.keys.length === 0) problems.push("Chọn ít nhất một cặp cột phải bằng nhau.");
  for (const pair of [...draft.keys, ...draft.conditions]) {
    const [l, r] = [find("left", pair.left), find("right", pair.right)];
    if (l && r && !comparable(l, r, "op" in pair ? (pair.op as LinkOp) : "EQ")) {
      problems.push(`“${nameOf(l)}” và “${nameOf(r)}” không so được với nhau.`);
    }
  }
  if (draft.time) {
    const [l, r] = [find("left", draft.time.left), find("right", draft.time.right)];
    if ([l, r].some((c) => c && c.type !== "DATE_TIME")) problems.push("Lệch giờ cần hai cột Ngày giờ.");
    if ([draft.time.before, draft.time.after].some((t) => !/^\d*$/.test(t.trim()) || Number(t) > MAX_LINK_MINUTES)) {
      problems.push(`Số phút phải là số nguyên từ 0 đến ${MAX_LINK_MINUTES.toLocaleString("vi-VN")}.`);
    }
  }
  if (draft.columns.length === 0) problems.push("Chọn ít nhất một cột lấy ra.");
  if (draft.columns.length > MAX_LINK_COLUMNS) problems.push(`Lấy ra tối đa ${MAX_LINK_COLUMNS} cột.`);
  const names = new Set(addedColumns(draft).map((c) => nameOf(c).toLowerCase()));
  for (const c of draft.columns) {
    find(c.side, c.column);
    const name = c.name.trim();
    if (!name) problems.push("Còn cột lấy ra chưa có tên.");
    else if (names.has(name.toLowerCase())) problems.push(`Hai cột lấy ra cùng tên “${name}”.`);
    names.add(name.toLowerCase());
  }
  return [...new Set(problems)];
}

/** The columns the step adds (`TableLink::added`). */
const addedColumns = ({ id, name }: Pick<LinkDraft, "id" | "name">): SchemaColumn[] => [
  { key: `${id}_result`, label: `${name} · Kết quả ghép`, type: "TEXT", required: false },
  { key: `${id}_matches`, label: `${name} · Số dòng khớp`, type: "QUANTITY", required: false },
  { key: `${id}_uses`, label: `${name} · Số lần dùng`, type: "QUANTITY", required: false },
];

/** The columns of the step's output; none until it is set up. */
export function linkedColumns(params: Record<string, unknown>, left: SchemaColumn[], right: SchemaColumn[]): SchemaColumn[] {
  const draft = linkDraft(params);
  if (!draft) {
    return [];
  }
  const taken = draft.columns.flatMap((c) => {
    const from = (c.side === "left" ? left : right).find((s) => s.key === c.column);
    return from ? [{ ...from, key: c.key, label: c.name, letter: undefined }] : [];
  });
  return [...taken, ...addedColumns(draft)];
}

// --- Thẻ đơn (§6) -------------------------------------------------------------

export interface CardPart {
  name: string;
  /** The source rows of each order of this table on the card. */
  orders: SourceRow[][];
}

const key = (rows: SourceRow[]) => JSON.stringify(rows);
/** The rows of part `index` of a joined record. */
const partRows = (record: SourceRecord, index: number): SourceRow[] => {
  const parts = record.parts ?? [];
  const start = parts.slice(0, index).reduce((sum, n) => sum + n, 0);
  return (record.group_rows ?? []).slice(start, start + (parts[index] ?? 0));
};

/** The records of the same left record: one for each of its matches. */
export const sameLeft = (rows: SourceRecord[], record: SourceRecord) =>
  rows.filter((r) => key(partRows(r, 0)) === key(partRows(record, 0)));

/** The orders of each joined table on the card of `records`, each once. */
export const cardParts = (records: SourceRecord[], names: string[]): CardPart[] =>
  names.map((name, index) => {
    const orders = new Map(records.map((r) => partRows(r, index)).filter((r) => r.length > 0).map((r) => [key(r), r]));
    return { name, orders: [...orders.values()] };
  });

/** Columns that say something about a whole order: what the user's "Gom nhóm" steps group by or take once. */
export const headColumns = (nodes: { kind: string; params: Record<string, unknown> }[]): Set<string> =>
  new Set(nodes.filter((n) => n.kind === GROUP_KIND).flatMap(({ params }) => [...groupOf(params).group_by, ...(groupOf(params).once ?? [])]));

/** A card's columns without those the user hid: once at the top, and per line. */
export const cardOf = (columns: SchemaColumn[], head: Set<string>, hidden: string[]) => {
  const shown = columns.filter((c) => !hidden.includes(c.key));
  return { head: shown.filter((c) => head.has(c.key)), line: shown.filter((c) => !head.has(c.key)) };
};
