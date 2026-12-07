import { cellText } from "./reconcileSet";
import type { SourceCell } from "../types";

/** Rows per page in the file detail (WF-097); Rust caps a page at 200. */
export const PAGE_SIZE = 50;

/** A cell of a picked file in words: the typed value, or the raw text of a cell that does not fit its type. */
export function sourceCellText(cell: SourceCell | undefined): string {
  if (!cell) {
    return "—";
  }
  if (cell.value.kind === "INVALID") {
    return `${cell.raw ?? ""} (không hợp lệ)`.trim();
  }
  return cellText(cell.value);
}

/** "Dòng 51–100 / 312" for a page; "Không có dòng" when empty. */
export function pageLabel(offset: number, count: number, total: number): string {
  if (total === 0 || count === 0) {
    return "Không có dòng";
  }
  return `Dòng ${offset + 1}–${offset + count} / ${total}`;
}
