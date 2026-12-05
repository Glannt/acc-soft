/**
 * Short codes of the source files (owner, 05/12/2026): BC = báo cáo cuối
 * ngày, HDCT = hóa đơn chi tiết, HDTH = hóa đơn trả hàng. The user may change
 * them in the mapping settings. Step labels and descriptions of the core
 * catalog carry `{BC}`, `{HDCT}`, `{HDTH}` marks that are filled here, so a
 * changed code shows everywhere without touching a stored workflow.
 */
import type { WorkflowCatalog, WorkflowGraph } from "../types";

/** Mark → kind of source file. */
export const CODE_MARKS: Record<string, string> = {
  BC: "DAILY_SUMMARY",
  HDCT: "INVOICE_DETAIL",
  HDTH: "RETURN_DETAIL",
};

export const DEFAULT_CODES: Record<string, string> = {
  DAILY_SUMMARY: "BC",
  INVOICE_DETAIL: "HDCT",
  RETURN_DETAIL: "HDTH",
};

/** Fills the `{BC}` / `{HDCT}` / `{HDTH}` marks of a text. */
export function withCodes(text: string, codes: Record<string, string>): string {
  return text.replace(/\{(BC|HDCT|HDTH)\}/g, (_, mark: string) => {
    const kind = CODE_MARKS[mark];
    return codes[kind] || DEFAULT_CODES[kind];
  });
}

/** The catalog with every label and description filled. */
export function catalogWithCodes(catalog: WorkflowCatalog): WorkflowCatalog {
  const codes = catalog.sourceCodes;
  return {
    ...catalog,
    nodes: catalog.nodes.map((node) => ({
      ...node,
      label: withCodes(node.label, codes),
      description: withCodes(node.description, codes),
      params: node.params.map((param) => ({ ...param, label: withCodes(param.label, codes) })),
    })),
  };
}

/** A diagram with its step labels and descriptions filled. */
export function graphWithCodes(graph: WorkflowGraph, codes: Record<string, string>): WorkflowGraph {
  return {
    ...graph,
    nodes: graph.nodes.map((node) => ({
      ...node,
      label: withCodes(node.label, codes),
      description: withCodes(node.description, codes),
    })),
  };
}

/** A code as the user types it: capitals, no spaces, at most 10 characters. */
export function cleanCode(text: string): string {
  return text
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/đ/gi, "D")
    .toUpperCase()
    .replace(/[^A-Z0-9]/g, "")
    .slice(0, 10);
}
