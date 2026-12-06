// Display and editing helpers for the mapping settings (WF-003). The Rust
// core validates and stores; these only label and pre-fill.

import type { ComparisonPair, MappingCatalog, ReportTerm, ReturnPairing } from "../types";
import type { CommandError } from "./errors";

const labelOf = (fields: MappingCatalog["reportFields"], key: string) =>
  fields.find((field) => field.key === key)?.label ?? key;

/** Plain-language meaning of a field, or "". */
export function fieldDescription(fields: MappingCatalog["reportFields"], key: string): string {
  return fields.find((field) => field.key === key)?.description ?? "";
}

/** "Tổng tiền hàng + Thu khác − Giảm giá" */
export function termsText(terms: ReportTerm[], catalog: MappingCatalog): string {
  return terms
    .map((term, index) => {
      const label = labelOf(catalog.reportFields, term.field);
      if (index === 0) {
        return term.negate && terms.length > 1 ? `− ${label}` : label;
      }
      return `${term.negate ? "−" : "+"} ${label}`;
    })
    .join(" ");
}

/** A sum of several columns gets brackets; one negated column says "đổi dấu". */
function termsPhrase(terms: ReportTerm[], catalog: MappingCatalog): string {
  if (terms.length === 1) {
    const label = labelOf(catalog.reportFields, terms[0].field);
    return terms[0].negate ? `${label} (đổi dấu)` : label;
  }
  return `(${termsText(terms, catalog)})`;
}

/** "Với mỗi hóa đơn: … trong báo cáo cuối ngày phải bằng … trong chi tiết hóa đơn." */
export function pairFormula(pair: ComparisonPair, catalog: MappingCatalog): string {
  return `Với mỗi hóa đơn: ${termsPhrase(pair.report, catalog)} trong báo cáo cuối ngày phải bằng ${labelOf(
    catalog.detailFields,
    pair.detail,
  )} trong chi tiết hóa đơn.`;
}

/** RT01 in one sentence. */
export function pairingSentence(pairing: ReturnPairing, catalog: MappingCatalog): string {
  const keys = [
    pairing.match_customer ? "cùng khách hàng" : null,
    pairing.match_staff ? "cùng nhân viên" : null,
  ].filter(Boolean);
  const same = keys.length > 0 ? ` ${keys.join(" và ")}` : "";
  return `Mỗi đơn trả phải có một đơn bán${same}, sao cho ${termsPhrase(
    pairing.sale,
    catalog,
  )} của đơn bán cộng ${termsPhrase(pairing.return, catalog)} của đơn trả bằng 0.`;
}

/** A new enabled pair with the next free `U01`, `U02`… code. */
export function newPair(pairs: ComparisonPair[], catalog: MappingCatalog): ComparisonPair {
  const taken = new Set(pairs.map((pair) => pair.code));
  let n = 1;
  let code = "U01";
  while (taken.has(code)) {
    n += 1;
    code = `U${String(n).padStart(2, "0")}`;
  }
  return {
    code,
    label: "Cặp mới",
    enabled: true,
    report: [{ field: catalog.reportFields[0]?.key ?? "gross", negate: false }],
    detail: catalog.detailFields[0]?.key ?? "gross",
  };
}

const MAX_COLUMN = 16_383;

/** `A` … `XFD`, case-insensitive. */
export function isColumnLetter(value: string): boolean {
  const letters = value.trim().toUpperCase();
  if (!/^[A-Z]{1,3}$/.test(letters)) {
    return false;
  }
  let index = 0;
  for (const letter of letters) {
    index = index * 26 + (letter.charCodeAt(0) - 64);
  }
  return index - 1 <= MAX_COLUMN;
}

export function sameDefinition(a: unknown, b: unknown): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

/** A command error with several reasons (one per line) as a list. */
export function messageLines(error: unknown): string[] {
  if (typeof error === "object" && error !== null && "code" in error && "message" in error) {
    const { code, message } = error as CommandError;
    return [...message.split("\n").filter(Boolean), `Mã lỗi ${code}`];
  }
  if (typeof error === "string") {
    return [error];
  }
  return [error instanceof Error ? error.message : "Đã xảy ra lỗi không xác định."];
}

export function versionLabel(version: number): string {
  return version === 1 ? "v1 · mặc định" : `v${version}`;
}

// ---------------------------------------------------------------------------
// Mapping from the header row of a real file (owner, 05/12/2026)
// ---------------------------------------------------------------------------

/** Header text compared loosely: same letters, any case or spacing. */
export function normalizeHeader(text: string): string {
  return text.normalize("NFC").trim().replace(/\s+/g, " ").toLocaleLowerCase("vi");
}

/**
 * Assigns each field the file's column of the same name. A field whose
 * column is already in the file keeps it (spelled as in the file); a field
 * the file has no column for keeps its value, so nothing is lost silently.
 * Returns the new fields and the keys that changed.
 */
export function autoMatch(
  fields: { key: string; label: string }[],
  current: Record<string, string>,
  headers: string[],
): { fields: Record<string, string>; changed: string[] } {
  const byName = new Map(headers.map((header) => [normalizeHeader(header), header]));
  const next = { ...current };
  const changed: string[] = [];
  for (const field of fields) {
    const value = current[field.key] ?? "";
    const found =
      (value.trim() && byName.get(normalizeHeader(value))) || byName.get(normalizeHeader(field.label));
    if (found && found !== value) {
      next[field.key] = found;
      changed.push(field.key);
    }
  }
  return { fields: next, changed };
}

/** Columns of the file that no field reads, in file order. */
export function unusedColumns<C extends { label: string }>(columns: C[], fields: Record<string, string>): C[] {
  const used = new Set(
    Object.values(fields)
      .filter((value) => value.trim())
      .map(normalizeHeader),
  );
  return columns.filter((column) => !used.has(normalizeHeader(column.label)));
}

/** Whether a mapped header is one of the file's columns. */
export function inFile(value: string, headers: string[]): boolean {
  const wanted = normalizeHeader(value);
  return headers.some((header) => normalizeHeader(header) === wanted);
}
