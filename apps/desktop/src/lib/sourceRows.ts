import { formatNumber } from "./format";
import { cellText } from "./reconcileSet";
import type { SourceCell, SourceRow } from "../types";

/** Rows per page in the file detail (WF-097); Rust caps a page at 200. */
export const PAGE_SIZE = 50;

/** A cell of a picked file in words: the typed value, or the raw text of a cell that does not fit its type. */
export function sourceCellText(cell: SourceCell | undefined): string {
  if (!cell) {
    return "—";
  }
  if (cell.value.kind === "INVALID" && cell.value.value === "COLUMN_ABSENT") {
    return "tệp không có cột này";
  }
  if (cell.value.kind === "INVALID") {
    return `${cell.raw ?? ""} (không hợp lệ)`.trim();
  }
  return cellText(cell.value);
}

/**
 * Rows in words: "2, 3", or by file when the table was read from several:
 * "HD 1.12.xlsx: 2, 3; HD 2.12.xlsx: 5" (CR-044 §3).
 */
export function rowsLabel(rows: SourceRow[], files: string[] = []): string {
  if (files.length < 2 && rows.every((row) => typeof row === "number")) {
    return rows.join(", ");
  }
  const byFile = new Map<number, number[]>();
  for (const row of rows) {
    const [file, number] = typeof row === "number" ? [0, row] : row;
    byFile.set(file, [...(byFile.get(file) ?? []), number]);
  }
  return [...byFile].map(([file, numbers]) => `${files[file] ?? `tệp ${file + 1}`}: ${numbers.join(", ")}`).join("; ");
}

const ROWS_SHOWN = 20;
const numbers = (rows: number[]) => {
  const more = rows.length - ROWS_SHOWN;
  return `${rows.slice(0, ROWS_SHOWN).join(", ")}${more > 0 ? ` và ${formatNumber(more)} dòng nữa` : ""}`;
};
/** The files a result is about, each with its rows; a file compared with itself is named once. */
export const sourcesText = (sources: { fileName: string; rows: number[] }[]) =>
  [...new Set(sources.map((s) => `${s.fileName}${s.rows.length > 0 ? ` · dòng ${numbers(s.rows)}` : ""}`))].join(" · ") || "—";

/** "Dòng 51–100 / 312" for a page; "Không có dòng" when empty. */
export function pageLabel(offset: number, count: number, total: number): string {
  if (total === 0 || count === 0) {
    return "Không có dòng";
  }
  return `Dòng ${offset + 1}–${offset + count} / ${total}`;
}
