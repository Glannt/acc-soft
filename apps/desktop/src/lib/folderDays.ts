import type { FileSummary, ScannedFile } from "../types";

/**
 * "Kiểm tra tệp": the files with the day their lines give, whatever the name
 * says. A file with lines of several days keeps the day of its name, since a
 * delivery date is no sale date; one that cannot be read keeps it too.
 */
export function withDataDays(files: ScannedFile[], read: FileSummary[] | undefined): ScannedFile[] {
  return files.map((file, index) => {
    const { firstDay: first, lastDay: last, errorCode } = read?.[index] ?? {};
    if (!first || !last || errorCode) {
      return file;
    }
    return first === last ? { ...file, date: first, days: [first, last] } : { ...file, days: file.days ?? [first, last] };
  });
}

/** One business day and, per file step, the files whose name gives that day. */
export interface FolderDay {
  date: string;
  files: Record<string, ScannedFile[]>;
}

/** What the user picked for a day: which of several files, and whether to run it. */
export interface DayChoice {
  run?: boolean;
  picked?: Record<string, string>;
}

/** CR-042 §4: groups each step's folder by day; names without one clear day are listed apart. */
export function daysOf(folders: Record<string, ScannedFile[]>): { days: FolderDay[]; undated: string[] } {
  const days = new Map<string, FolderDay>();
  const undated = new Set<string>();
  for (const [step, files] of Object.entries(folders)) {
    for (const file of files) {
      if (!file.date) {
        undated.add(file.name);
        continue;
      }
      const day = days.get(file.date) ?? { date: file.date, files: {} };
      (day.files[step] ??= []).push(file);
      days.set(file.date, day);
    }
  }
  return {
    days: [...days.values()].sort((a, b) => a.date.localeCompare(b.date)),
    undated: [...undated],
  };
}

/** The files a day runs with, by step; a step with several files has none until one is picked. */
export function filesOfDay(day: FolderDay, choice: DayChoice | undefined): Record<string, string> {
  return Object.fromEntries(
    Object.entries(day.files).flatMap(([step, files]) => {
      const path = files.length === 1 ? files[0]!.path : choice?.picked?.[step];
      return path ? [[step, path]] : [];
    }),
  );
}

/** A file name without its day: "HD 1.12.2026.xlsx" and "HD 2.12.2026.xlsx" are alike. */
const kindOf = (name: string) => name.toLowerCase().replace(/\d{1,2}\.\d{1,2}\.\d{2,4}/g, "#");

/**
 * The user picked `path` for `step` on `date`: the same kind of file is picked
 * on the other days still waiting, when each has exactly one. Returns the
 * days that changed. For invoices and reports kept in one folder.
 */
export function pickAlike(
  days: FolderDay[],
  choices: Record<string, DayChoice>,
  date: string,
  step: string,
  path: string,
): Record<string, DayChoice> {
  const name = days.find((day) => day.date === date)?.files[step]?.find((file) => file.path === path)?.name;
  const changed: Record<string, DayChoice> = {};
  for (const day of days) {
    const choice = choices[day.date];
    let picked = day.date === date ? path : undefined;
    if (day.date !== date && name && (day.files[step]?.length ?? 0) > 1 && !choice?.picked?.[step]) {
      const alike = day.files[step]!.filter((file) => kindOf(file.name) === kindOf(name));
      picked = alike.length === 1 ? alike[0]!.path : undefined;
    }
    if (picked !== undefined) {
      changed[day.date] = { ...choice, picked: { ...choice?.picked, [step]: picked } };
    }
  }
  return changed;
}

export type DayState = "ready" | "missing" | "ambiguous";

/** `ambiguous`: a step has several files and none is picked yet, so the day cannot run. */
export function dayState(day: FolderDay, steps: string[], choice: DayChoice | undefined): DayState {
  const files = filesOfDay(day, choice);
  if (steps.some((step) => day.files[step] && !files[step])) {
    return "ambiguous";
  }
  return steps.every((step) => files[step]) ? "ready" : "missing";
}

/** Complete days run unless unticked; a day missing a file runs only when ticked. */
export function dayRuns(day: FolderDay, steps: string[], choice: DayChoice | undefined): boolean {
  const state = dayState(day, steps, choice);
  return state !== "ambiguous" && (choice?.run ?? state === "ready");
}
