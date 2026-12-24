import type { ScannedFile } from "../types";
import { matchesSearch } from "./search";

/** What the user picked for a folder read as one table (CR-044 §3). */
export interface RangeChoice {
  from?: string;
  to?: string;
  /** Only files whose name contains this: for a folder holding two kinds of file. */
  name?: string;
  /** Paths unticked in the list. */
  off?: string[];
}

export interface RangeFiles {
  /** The range in use: the picked one, else every day found. */
  from: string | null;
  to: string | null;
  /** Files with a day in the range, in order; `read` are those still ticked. */
  listed: ScannedFile[];
  read: ScannedFile[];
  /** Days of the range no read file covers. */
  missing: string[];
  /** Files read that share a day with the one before. */
  overlaps: [ScannedFile, ScannedFile][];
  /** Files read that also hold days outside the range. */
  beyond: ScannedFile[];
  /** Files whose name gives no clear day: never read. */
  undated: ScannedFile[];
}

/** The next day, `YYYY-MM-DD`; UTC only counts, no time zone is involved. */
function nextDay(day: string): string {
  return new Date(Date.parse(`${day}T00:00:00Z`) + 86_400_000).toISOString().slice(0, 10);
}

/**
 * The files of a folder a run reads into one table. A name only picks files:
 * the day of an order is read from its own column, so every line is kept.
 */
export function filesInRange(files: ScannedFile[], choice: RangeChoice = {}): RangeFiles {
  const named = files.filter((file) => matchesSearch(choice.name ?? "", [file.name]));
  const dated = named
    .flatMap((file) => (file.days ? [{ file, first: file.days[0], last: file.days[1] }] : []))
    .sort((a, b) => a.first.localeCompare(b.first) || a.last.localeCompare(b.last) || a.file.name.localeCompare(b.file.name));
  const from = choice.from ?? dated[0]?.first ?? null;
  const to = choice.to ?? dated.map((d) => d.last).sort().at(-1) ?? null;
  const inRange = from && to && from <= to ? dated.filter((d) => d.first <= to && d.last >= from) : [];
  const read = inRange.filter((d) => !choice.off?.includes(d.file.path));
  const missing: string[] = [];
  const overlaps: RangeFiles["overlaps"] = [];
  let covered: (typeof read)[number] | undefined;
  let day = from;
  for (const next of read) {
    if (covered && next.first <= covered.last) {
      overlaps.push([covered.file, next.file]);
    }
    for (; day && day < next.first; day = nextDay(day)) {
      missing.push(day);
    }
    if (!covered || next.last > covered.last) {
      covered = next;
    }
    if (day && day <= covered.last) {
      day = nextDay(covered.last);
    }
  }
  for (; read.length > 0 && day && to && day <= to; day = nextDay(day)) {
    missing.push(day);
  }
  return {
    from,
    to,
    listed: inRange.map((d) => d.file),
    read: read.map((d) => d.file),
    missing,
    overlaps,
    beyond: read.filter((d) => d.first < from! || d.last > to!).map((d) => d.file),
    undated: named.filter((file) => !file.days),
  };
}
