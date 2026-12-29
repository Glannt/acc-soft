import type { CombineChoice, CombineConflict, CombineSubject, CombineSummary } from "../types";
import { formatDate, formatNumber } from "./format";

// CMB-003: what the core says about "Gộp các tệp", in words. Nothing is
// decided here: which copies are the same and which differ comes from the core.

/** "HD900012", or "Báo cáo ngày 03/12/2026 · Chi nhánh Quận 1". */
export function subjectName(subject: CombineSubject, key: string[]): string {
  if (subject === "ORDER") {
    return key.join(" · ");
  }
  const [branch, day] = key;
  return `Báo cáo ngày ${day ? formatDate(day) : "?"}${branch ? ` · Chi nhánh ${branch}` : ""}`;
}

/** Two steps may each have an order of the same code, with other files. */
export type StepConflict = CombineConflict & { step: string };

export const stepConflicts = (conflicts: Record<string, CombineConflict[]>): StepConflict[] =>
  Object.entries(conflicts).flatMap(([step, list]) => list.map((conflict) => ({ ...conflict, step })));

export const idOf = ({ step, subject, key }: Pick<StepConflict, "step" | "subject" | "key">) => JSON.stringify([step, subject, key]);

/** Every choice by the order it is for. */
export type Picks = Record<string, string>;

/**
 * The core names only what still has no file: the orders picked before stay
 * listed with their choice, unless the choice is not one of the files any more.
 */
export function withEarlier(before: StepConflict[], now: StepConflict[], picks: Picks): { conflicts: StepConflict[]; picks: Picks } {
  const ids = new Set(now.map(idOf));
  const conflicts = [...before.filter((c) => picks[idOf(c)] && !ids.has(idOf(c))), ...now];
  const kept = conflicts.filter((c) => c.files.some((file) => file.sha256 === picks[idOf(c)]));
  return { conflicts, picks: Object.fromEntries(kept.map((c) => [idOf(c), picks[idOf(c)]!])) };
}

/** "Dùng tệp này cho các đơn còn lại": orders the file has and with no choice yet. */
export function pickForRest(conflicts: StepConflict[], picks: Picks, sha256: string): Picks {
  const rest = conflicts.filter((c) => !picks[idOf(c)] && c.files.some((file) => file.sha256 === sha256));
  return { ...picks, ...Object.fromEntries(rest.map((c) => [idOf(c), sha256])) };
}

/** What the run is told, by step. */
export function choicesOf(conflicts: StepConflict[], picks: Picks): Record<string, CombineChoice[]> {
  const byStep: Record<string, CombineChoice[]> = {};
  for (const { step, subject, key } of conflicts) {
    const sha256 = picks[idOf({ step, subject, key })];
    if (sha256) {
      (byStep[step] ??= []).push({ subject, key, sha256 });
    }
  }
  return byStep;
}

/** The lines under a "Gộp các tệp" step: always the three numbers, then what needs saying. */
export function combineText(summary: CombineSummary): string[] {
  const { files, left_out: leftOut, identical, chosen, keyless, undated, extra } = summary;
  return [
    // No order is ever left waiting: the run stops for it.
    `Đọc ${formatNumber(files)}${leftOut > 0 ? `/${formatNumber(files + leftOut)}` : ""} tệp · Bỏ ${formatNumber(identical)} đơn trùng · 0 đơn trùng chưa xử lý`,
    ...chosen.map((c) => `${subjectName(c.subject, c.key)}: bạn chọn ${c.file_name}`),
    ...(keyless > 0 ? [`${formatNumber(keyless)} dòng trống mã đơn, chưa xét trùng được.`] : []),
    ...(undated > 0 ? [`${formatNumber(undated)} dòng trống hoặc sai ngày.`] : []),
    ...(extra.length > 0 ? [`Thêm cột: ${extra.map((c) => `${c.label} (có ở ${c.files.join(", ")})`).join("; ")}.`] : []),
  ];
}
