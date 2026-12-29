import { useEffect, useState } from "react";

import { listClassifications, listCriteriaSets, listReconcileSets, listSourceSchemas } from "../api";
import { useRunDefinitions, withRunDefinitions } from "../lib/runDefinitions";
import { CLASSIFY_KIND, EXCEL_KIND, FILTER_KIND, readsWorkbook } from "../lib/tableFilter";
import { rangeColumn } from "../lib/dayRange";
import { NODE_WIDTH } from "../lib/workflow";

/** Height a badge adds below a step's title. */
export const BADGE_HEIGHT = 24;

/** Steps that use a saved definition, the param holding its key, and the text when none is set. */
const BADGED: Record<string, { param: string; label: string; empty: string }> = {
  "source.excel": { param: "schema", label: "Khai báo cột", empty: "Chưa khai báo cột" },
  "reconcile.tables": { param: "set", label: "Cấu hình đối soát", empty: "Chưa chọn cấu hình đối soát" },
  "check.criteria": { param: "criteria", label: "Bộ tiêu chí", empty: "Chưa chọn bộ tiêu chí" },
  [FILTER_KIND]: { param: "range_column", label: "Từ ngày, Đến ngày chọn khi chạy", empty: "" },
  [CLASSIFY_KIND]: { param: "classification", label: "Cột kết quả", empty: "Chưa có loại nào" },
};

export interface StepRef {
  kind: string;
  key: string;
}

/** The saved definition a step uses ("" when not chosen yet), or null when the step has no badge. */
export function stepRefOf(node: { params: Record<string, unknown> }, kind: string): StepRef | null {
  if (kind === FILTER_KIND) {
    return rangeColumn(kind, node.params) ? { kind, key: "Theo khoảng ngày" } : null;
  }
  // The folder steps use the same column declarations as "Tệp Excel".
  const of = readsWorkbook(kind) ? EXCEL_KIND : kind;
  const badge = BADGED[of];
  if (!badge) return null;
  const key = node.params[badge.param];
  return { kind: of, key: typeof key === "string" ? key : "" };
}

/** A string that changes when any badged step's definition or pinned version changes. */
export function stepRefsKey(steps: { kind: string; params: Record<string, unknown> }[]): string {
  return steps
    .filter((step) => stepRefOf(step, step.kind) !== null)
    .map((step) => `${step.kind}:${JSON.stringify(step.params)}`)
    .join("|");
}

/**
 * Saved definition names by `kind:key`. Reloads when `refs` changes, so a
 * definition saved from the editor shows its new name.
 */
export function useStepNames(refs: string): Map<string, string> {
  const [names, setNames] = useState(new Map<string, string>());
  const run = useRunDefinitions();
  useEffect(() => {
    if (!refs) return;
    let live = true;
    const named = (kind: string, sets: { key: string; definition: { name: string } }[]) =>
      sets.map((s) => [`${kind}:${s.key}`, s.definition.name] as [string, string]);
    Promise.all([listSourceSchemas(), listReconcileSets(), listCriteriaSets(), listClassifications()])
      .then(([schemas, sets, criteria, classifications]) =>
        withRunDefinitions({ schemas, sets, criteria, classifications }, run),
      )
      .then(
        ({ schemas, sets, criteria, classifications }) =>
          live &&
          setNames(
            new Map([
              ...named("source.excel", schemas),
              ...named("reconcile.tables", sets),
              ...named("check.criteria", criteria),
              ...named(CLASSIFY_KIND, classifications),
            ]),
          ),
      )
      .catch(() => undefined); // The badge falls back to the key.
    return () => {
      live = false;
    };
  }, [refs, run]);
  return names;
}

/** The name of a step's saved definition, falling back to its key. */
export function stepRefName(ref: StepRef, names: Map<string, string>): string {
  return ref.key ? (names.get(`${ref.kind}:${ref.key}`) ?? ref.key) : "";
}

const MAX_CHARS = 24;

/** SVG line under a step title: the name (not the key) of the definition it uses. */
export function StepBadge({ y, stepRef, names }: { y: number; stepRef: StepRef; names: Map<string, string> }) {
  const badge = BADGED[stepRef.kind];
  const name = stepRefName(stepRef, names);
  const text = name ? (name.length > MAX_CHARS ? `${name.slice(0, MAX_CHARS - 1)}…` : name) : badge?.empty;
  return (
    <g className={`wf-step-badge is-${stepRef.kind.split(".")[0]}${name ? "" : " is-empty"}`} transform={`translate(12 ${y})`}>
      <title>{name ? `${badge?.label}: ${name}` : badge?.empty}</title>
      <rect width={NODE_WIDTH - 24} height={BADGE_HEIGHT - 6} rx="9" />
      <text x="10" y="13">
        {name ? "◆ " : ""}
        {text}
      </text>
    </g>
  );
}
