// Display and editing helpers for the mapping settings (WF-003). The Rust
// core validates and stores; these only label and pre-fill.

import type { ComparisonPair, MappingCatalog } from "../types";
import type { CommandError } from "./errors";

const labelOf = (fields: MappingCatalog["reportFields"], key: string) =>
  fields.find((field) => field.key === key)?.label ?? key;

/** "Doanh thu + Thu khác = Khách cần trả" */
export function pairFormula(pair: ComparisonPair, catalog: MappingCatalog): string {
  const report = pair.report
    .map((term, index) => {
      const label = labelOf(catalog.reportFields, term.field);
      if (term.negate) {
        return `${index === 0 ? "" : " "}− ${label}`;
      }
      return index === 0 ? label : ` + ${label}`;
    })
    .join("");
  return `${report} = ${labelOf(catalog.detailFields, pair.detail)}`;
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
