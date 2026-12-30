// WF-093 (CR-004 §4.6, D-4, P-5): the result table shown in the Đối soát /
// Kiểm tra previews and in a stored run. Pure helpers: every value comes from
// the Rust core as given; nothing here computes money or decides a match.

import type { Tone } from "./format";
import type { CheckRow, CriteriaSetDefinition, MatchOutcome, ReconcileRow, Severity, SourceRow, Truth } from "../types";
import { rowsLabel } from "./sourceRows";

/** A key's or record's outcome as the core gives it. */
export const OUTCOME: Record<MatchOutcome, { label: string; tone: Tone }> = {
  FULL_MATCH: { label: "Khớp hết", tone: "ok" },
  PARTIAL_MATCH: { label: "Khớp một phần", tone: "warn" },
  NO_MATCH: { label: "Không khớp", tone: "error" },
  INSUFFICIENT_DATA: { label: "Không đủ dữ liệu", tone: "muted" },
};

/** How a cell shows a truth: colour (tone) and always a symbol and words too. */
export interface Mark {
  symbol: "✓" | "✗" | "?";
  tone: Tone;
  label: string;
}

const MARKS: Record<Truth, Mark> = {
  TRUE: { symbol: "✓", tone: "ok", label: "Khớp" },
  FALSE: { symbol: "✗", tone: "error", label: "Lệch" },
  UNKNOWN: { symbol: "?", tone: "muted", label: "Chưa đủ dữ liệu" },
};

/** A comparison's truth as a cell: ✓ khớp, ✗ lệch, ? chưa đủ dữ liệu. */
export const truthMark = (truth: Truth): Mark => MARKS[truth];

/** A rule of a check: its expression true means the record fails it (WF-091). */
export function ruleMark(truth: Truth): Mark {
  if (truth === "TRUE") {
    return { symbol: "✗", tone: "error", label: "Không đạt" };
  }
  return truth === "FALSE" ? { symbol: "✓", tone: "ok", label: "Đạt" } : MARKS.UNKNOWN;
}

/**
 * A checked record as a whole: ? when data was missing, ✗ when it made a
 * finding (a severity), ✓ otherwise.
 */
export function checkMark(outcome: MatchOutcome | null, severity: Severity | null): Mark {
  if (outcome === "INSUFFICIENT_DATA") {
    return MARKS.UNKNOWN;
  }
  return severity ? { symbol: "✗", tone: "error", label: "Cần kiểm tra" } : { symbol: "✓", tone: "ok", label: "Đạt" };
}

export interface ReconcileFilter {
  /** Only keys with a ✗ (in the chosen comparison, if any). */
  mismatchOnly: boolean;
  /** One comparison id, or `null` for all. */
  comparison: string | null;
  /** Only keys found in one file. */
  oneSided: boolean;
  /** Only keys repeated on a side. */
  duplicates: boolean;
  /** CR-029: one group's comparisons and result, or `null` for all. */
  group?: { id: string; comparisons: string[] } | null;
}

export const NO_FILTER: ReconcileFilter = { mismatchOnly: false, comparison: null, oneSided: false, duplicates: false };

/** The comparisons a row shows under the filter. */
export const shownComparisons = (row: ReconcileRow, filter: ReconcileFilter) =>
  row.comparisons.filter(
    (c) =>
      (filter.comparison === null || c.id === filter.comparison) &&
      (!filter.group || filter.group.comparisons.includes(c.id)),
  );

/** A key with at least one comparison the core found false (✗), among those the filter shows. */
export const isMismatch = (row: ReconcileRow, comparison: string | null = null, group: ReconcileFilter["group"] = null) =>
  row.comparisons.some(
    (c) =>
      c.truth === "FALSE" &&
      (comparison === null || c.id === comparison) &&
      (!group || group.comparisons.includes(c.id)),
  );

export const isDuplicate = (row: ReconcileRow) => row.left_duplicate || row.right_duplicate;

/** On one side only, as far as the files read tell for sure. */
export const isOneSided = (row: ReconcileRow) => row.presence !== "BOTH" && !row.other_side_unread;

/** Rows kept by every filter that is on (they combine with "and"). */
export function filterRows(rows: ReconcileRow[], filter: ReconcileFilter): ReconcileRow[] {
  return rows.filter(
    (row) =>
      (!filter.mismatchOnly || isMismatch(row, filter.comparison, filter.group)) &&
      (!filter.oneSided || isOneSided(row)) &&
      (!filter.duplicates || isDuplicate(row)),
  );
}

/** Where a row is: "Cả hai", "Chỉ HDCT" or "Chỉ BC"; not "chỉ" while files of the other side were not read. */
export function presenceLabel(row: ReconcileRow, leftCode: string, rightCode: string): string {
  if (row.other_side_unread) {
    return `Không thấy trong các tệp ${row.presence === "LEFT_ONLY" ? rightCode : leftCode} đã đọc`;
  }
  return row.presence === "BOTH" ? "Cả hai" : row.presence === "LEFT_ONLY" ? `Chỉ ${leftCode}` : `Chỉ ${rightCode}`;
}

/** File, sheet and source rows of a record (WF-089 provenance). */
export interface SourceRef {
  fileName: string;
  sheet: string;
  rows: number[];
}

/** "a.xlsx · trang Sheet1 · dòng 2, 3"; "không có dòng" when the key is absent there. */
export function sourceLine(source: Omit<SourceRef, "rows"> & { rows: SourceRow[]; files?: string[] }): string {
  const rows = source.rows.length > 0 ? `dòng ${rowsLabel(source.rows, source.files)}` : "không có dòng";
  return `${source.fileName} · trang ${source.sheet} · ${rows}`;
}

/** One failing rule (or the set's message for a set without rules). */
export interface FailedRule {
  name: string;
  message: string;
}

/** A criterion or rule result shown in its own column (preview only). */
export interface CheckTruth {
  name: string;
  text: string;
  /** Rules only: a rule true means the record fails it. */
  mark: Mark | null;
}

/** One checked record, from a preview row or a stored finding. */
export interface CheckItem {
  label: string;
  /** The rows blamed, as the core words them; absent in a preview. */
  rowsText?: string;
  outcome: MatchOutcome | null;
  severity: Severity | null;
  failed: FailedRule[];
  sources: SourceRef[];
  truths?: CheckTruth[];
}

const TRUTH_WORDS: Record<Truth, string> = { TRUE: "Đúng", FALSE: "Sai", UNKNOWN: "Chưa biết" };

/**
 * A preview row as a check item: each failing rule with its own message
 * (WF-091), or the set's message when a set without rules flags the record.
 */
export function checkItemFromPreview(
  row: CheckRow,
  definition: CriteriaSetDefinition,
  /** WF-125: a criterion id in words (a "Nếu – thì" set names criteria by label). */
  nameOf: (id: string) => string = (id) => id,
): CheckItem {
  const rules = definition.combination.kind === "RULES" ? definition.combination.rules : [];
  const ruleTruths = row.rules ?? [];
  const failed = ruleTruths
    .filter(([, truth]) => truth === "TRUE")
    .map(([id]) => {
      const rule = rules.find((r) => r.id === id);
      return { name: rule?.name ?? id, message: rule?.message ?? "" };
    });
  return {
    label: row.label,
    outcome: row.outcome,
    severity: row.severity,
    failed: failed.length === 0 && row.severity ? [{ name: "", message: definition.message }] : failed,
    sources: row.sources ?? [],
    truths: [
      ...row.criteria.map(([id, truth]) => ({ name: nameOf(id), text: TRUTH_WORDS[truth], mark: null })),
      ...ruleTruths.map(([id, truth]) => ({ name: `Luật ${id}`, text: ruleMark(truth).label, mark: ruleMark(truth) })),
    ],
  };
}

const SEVERITY_ORDER: Record<Severity, number> = { ERROR: 3, WARNING: 2, INFO: 1 };

/**
 * One row per order: records with the same label (two checks on one order)
 * become one, with every failing rule and every source row, the most severe
 * severity, and "?" if any part lacked data. Order of first appearance.
 */
export function groupChecks(items: CheckItem[]): CheckItem[] {
  const groups = new Map<string, CheckItem>();
  for (const item of items) {
    const seen = groups.get(item.label);
    if (!seen) {
      groups.set(item.label, { ...item, failed: [...item.failed], sources: item.sources.map((s) => ({ ...s })) });
      continue;
    }
    // Two checks of one order blame different rows: all of them, unless one blames the whole order.
    if (item.rowsText && item.rowsText !== seen.rowsText) {
      const both = [seen.rowsText, item.rowsText].filter(Boolean).join(", ").split(", ");
      seen.rowsText = both.includes("Tất cả") ? "Tất cả" : [...new Set(both)].sort((a, b) => Number(a) - Number(b)).join(", ");
    }
    seen.failed.push(...item.failed.filter((f) => !seen.failed.some((g) => g.name === f.name && g.message === f.message)));
    for (const source of item.sources) {
      const same = seen.sources.find((s) => s.fileName === source.fileName && s.sheet === source.sheet);
      if (same) {
        same.rows = [...new Set([...same.rows, ...source.rows])].sort((a, b) => a - b);
      } else {
        seen.sources.push({ ...source });
      }
    }
    if (item.severity && (!seen.severity || SEVERITY_ORDER[item.severity] > SEVERITY_ORDER[seen.severity])) {
      seen.severity = item.severity;
    }
    if (item.outcome === "INSUFFICIENT_DATA") {
      seen.outcome = "INSUFFICIENT_DATA";
    }
  }
  return [...groups.values()];
}

export interface CodeChoice {
  value: string;
  label: string;
}

/**
 * Owner 11/12/2026: the codes of a reconciliation table's own columns, in
 * Vietnamese, so a criterion picks "Chỉ có ở HDCT" instead of typing
 * LEFT_ONLY. The stored value stays the code. Null for any other column.
 */
export function codeChoices(key: string, leftCode: string, rightCode: string): CodeChoice[] | null {
  if (key === "presence") {
    return [
      { value: "BOTH", label: "Có ở cả hai tệp" },
      { value: "LEFT_ONLY", label: `Chỉ có ở ${leftCode}` },
      { value: "RIGHT_ONLY", label: `Chỉ có ở ${rightCode}` },
    ];
  }
  if (key === "outcome" || key.endsWith("_outcome")) {
    return (Object.keys(OUTCOME) as MatchOutcome[]).map((value) => ({ value, label: OUTCOME[value].label }));
  }
  if (key.endsWith("_result")) {
    return (["TRUE", "FALSE", "UNKNOWN"] as Truth[]).map((value) => ({ value, label: MARKS[value].label }));
  }
  return null;
}
