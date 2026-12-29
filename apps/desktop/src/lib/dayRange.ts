import type { RangedDays, RunDays, WorkflowEdge, WorkflowNode } from "../types";
import { formatDate, formatNumber } from "./format";
import { FILTER_KIND, readsWorkbook } from "./tableFilter";

// CR-046 §3.3: a "Lọc dòng" step may keep a range of days, picked for each
// run. Which lines are in it is decided by the Rust core.

/** The date column the step filters by; "" when it keeps every day. */
export const rangeColumn = (kind: string, params: Record<string, unknown>): string =>
  kind === FILTER_KIND && typeof params.range_column === "string" ? params.range_column : "";

/**
 * A name for each step with a range that tells it from the others: its kind and
 * the files its lines come from ("Lọc dòng · Hóa đơn"), numbered when still alike.
 */
export function rangeTitles(nodes: WorkflowNode[], edges: WorkflowEdge[], fileName: (node: WorkflowNode) => string): Record<string, string> {
  const filesOf = (id: string, seen: Set<string>): string[] => {
    if (seen.has(id)) {
      return [];
    }
    seen.add(id);
    const node = nodes.find((n) => n.id === id);
    if (node && readsWorkbook(node.kind)) {
      return [fileName(node) || node.label];
    }
    return edges.filter((edge) => edge.toNode === id).flatMap((edge) => filesOf(edge.fromNode, seen));
  };
  const steps = nodes.filter((node) => rangeColumn(node.kind, node.params));
  const names = steps.map((node) => ["Lọc dòng", [...new Set(filesOf(node.id, new Set()))].join(" + ")].filter(Boolean).join(" · "));
  return Object.fromEntries(
    steps.map((node, at) => {
      const alike = names.filter((name) => name === names[at]).length > 1;
      return [node.id, alike ? `${names[at]} (${names.slice(0, at + 1).filter((name) => name === names[at]).length})` : names[at]!];
    }),
  );
}

/** Both days picked and in order. */
export const rangeReady = (days: Partial<RunDays> | undefined): days is RunDays => !!days?.from && !!days.to && days.from <= days.to;

/** What a step did with its range, in words. */
export function rangeText({ from, to, kept, outside, undated, first, last }: RangedDays): string[] {
  const beyond = [...(first && from < first ? [`từ ${formatDate(first)}`] : []), ...(last && to > last ? [`tới ${formatDate(last)}`] : [])];
  return [
    `${formatDate(from)} – ${formatDate(to)}`,
    // Nothing was looked at: never to be read as "nothing to check".
    ...(kept === 0 ? ["Không có dòng nào trong khoảng ngày này."] : []),
    ...(outside > 0 ? [`${formatNumber(outside)} dòng ngoài khoảng ngày.`] : []),
    ...(undated > 0 ? [`${formatNumber(undated)} dòng trống hoặc sai ngày, chưa được xét.`] : []),
    ...(beyond.length > 0 ? [`Khoảng ngày rộng hơn dữ liệu của tệp (${beyond.join(", ")}).`] : []),
  ];
}
