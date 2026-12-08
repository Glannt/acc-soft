import { useEffect, useState } from "react";

import { listCriteriaSets } from "../api";
import { NODE_WIDTH } from "../lib/workflow";

/** Height a criteria badge adds below a "Kiểm tra" step. */
export const BADGE_HEIGHT = 24;

/** The criteria set key a step uses, or null when it is not a "Kiểm tra" step. */
export function criteriaKeyOf(
  node: { params: Record<string, unknown> },
  kind: string,
): string | null {
  if (kind !== "check.criteria") return null;
  return typeof node.params.criteria === "string" ? node.params.criteria : "";
}

/**
 * Saved criteria set names by key. Reloads when the referenced keys or
 * versions change, so a set saved from the editor shows its new name.
 */
export function useCriteriaNames(refs: string): Map<string, string> {
  const [names, setNames] = useState(new Map<string, string>());
  useEffect(() => {
    if (!refs) return;
    let live = true;
    listCriteriaSets()
      .then(
        (sets) =>
          live &&
          setNames(new Map(sets.map((s) => [s.key, s.definition.name]))),
      )
      .catch(() => undefined); // The badge falls back to the key.
    return () => {
      live = false;
    };
  }, [refs]);
  return names;
}

const MAX_CHARS = 24;

/** SVG line under a step title: the criteria set's name (not its key). */
export function CriteriaBadge({
  y,
  criteriaKey,
  names,
}: {
  y: number;
  criteriaKey: string;
  names: Map<string, string>;
}) {
  const name = criteriaKey ? (names.get(criteriaKey) ?? criteriaKey) : "";
  const text = name
    ? name.length > MAX_CHARS
      ? `${name.slice(0, MAX_CHARS - 1)}…`
      : name
    : "Chưa chọn bộ tiêu chí";
  return (
    <g
      className={`wf-criteria-badge${name ? "" : " is-empty"}`}
      transform={`translate(12 ${y})`}
    >
      <title>{name ? `Bộ tiêu chí: ${name}` : "Chưa chọn bộ tiêu chí"}</title>
      <rect width={NODE_WIDTH - 24} height={BADGE_HEIGHT - 6} rx="9" />
      <text x="10" y="13">
        {name ? "◆ " : ""}
        {text}
      </text>
    </g>
  );
}
