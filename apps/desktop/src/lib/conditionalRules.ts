// WF-126 (CR-014 §3.4): the preview's scenario tables of a "Nếu – thì" rule.
// Pure; mirrors how Rust compiles a rule (`criteria/conditional.rs`, WF-124):
// FORBID fails on `when AND t`, REQUIRE on `when AND NOT t`; with "Ngược lại"
// also `NOT when AND <opposite>`. Three-valued (Kleene), like the engine.

import type {
  ConditionalAction,
  ConditionalRule,
  ConditionalTarget,
  Truth,
} from "../types";

export type ScenarioResult = "PASS" | "FAIL" | "INSUFFICIENT_DATA";

export interface ScenarioColumn {
  criterion: string;
}

export interface ScenarioRow {
  /** One value per column (Đúng / Sai). */
  values: Truth[];
  /** Whether "Nếu" holds on this row. */
  when: Truth;
  result: ScenarioResult;
  /** The finding text when the row fails. */
  message?: string;
}

export interface ScenarioTable {
  target: Pick<ConditionalTarget, "criterion" | "action">;
  /** CR-024: a criterion of "Ngược lại thì". */
  otherwiseBranch?: boolean;
  /** The condition criteria, then the next criterion (shared when it is also a condition). */
  columns: ScenarioColumn[];
  rows: ScenarioRow[];
}

const not = (t: Truth): Truth =>
  t === "TRUE" ? "FALSE" : t === "FALSE" ? "TRUE" : "UNKNOWN";
const and = (a: Truth, b: Truth): Truth =>
  a === "FALSE" || b === "FALSE"
    ? "FALSE"
    : a === "TRUE" && b === "TRUE"
      ? "TRUE"
      : "UNKNOWN";
const or = (a: Truth, b: Truth): Truth => not(and(not(a), not(b)));

const opposite = (action: ConditionalAction): ConditionalAction =>
  action === "REQUIRE"
    ? "FORBID"
    : action === "FORBID"
      ? "REQUIRE"
      : "OPTIONAL";

/** Whether the next criterion's value breaks `action`. */
const hit = (action: ConditionalAction, target: Truth): Truth =>
  action === "FORBID" ? target : action === "REQUIRE" ? not(target) : "FALSE";

/** CR-014 §3.4: one next criterion, given "Nếu" and its own value. */
export function targetResult(
  when: Truth,
  target: Truth,
  action: ConditionalAction,
  otherwise: boolean,
): ScenarioResult {
  const then = and(when, hit(action, target));
  const other = otherwise
    ? and(not(when), hit(opposite(action), target))
    : "FALSE";
  const failing = or(then, other);
  return failing === "TRUE"
    ? "FAIL"
    : failing === "UNKNOWN"
      ? "INSUFFICIENT_DATA"
      : "PASS";
}

/** CR-024: a criterion of "Ngược lại thì" counts only when "Nếu" does not hold. */
export function elseResult(when: Truth, target: Truth, action: ConditionalAction): ScenarioResult {
  const failing = and(not(when), hit(action, target));
  return failing === "TRUE" ? "FAIL" : failing === "UNKNOWN" ? "INSUFFICIENT_DATA" : "PASS";
}

/** One table per next criterion; rows are every Đúng / Sai combination (≤ 16). */
export function scenarioTables(rule: ConditionalRule): ScenarioTable[] {
  const otherwise = rule.otherwise === true && rule.when.length > 0;
  const branches = [
    ...rule.then.map((target) => ({ target, isElse: false })),
    ...(rule.when.length > 0 ? (rule.else ?? []) : []).map((target) => ({ target, isElse: true })),
  ];
  return branches.map(({ target, isElse }) => {
    const columns: ScenarioColumn[] = [];
    for (const { criterion } of [...rule.when, target]) {
      if (!columns.some((c) => c.criterion === criterion)) {
        columns.push({ criterion });
      }
    }
    const rows: ScenarioRow[] = [];
    for (let mask = 0; mask < 1 << columns.length; mask++) {
      // Đúng first: the highest bit is the first column.
      const values = columns.map((_, i): Truth =>
        (mask >> (columns.length - 1 - i)) & 1 ? "FALSE" : "TRUE",
      );
      const valueOf = (criterion: string) =>
        values[columns.findIndex((c) => c.criterion === criterion)];
      const when = rule.when.reduce<Truth>((acc, c) => {
        const value = valueOf(c.criterion);
        return and(acc, c.holds ? value : not(value));
      }, "TRUE");
      const result = isElse
        ? elseResult(when, valueOf(target.criterion), target.action)
        : targetResult(when, valueOf(target.criterion), target.action, otherwise);
      const row: ScenarioRow = { values, when, result };
      if (result === "FAIL") {
        row.message =
          isElse || when === "TRUE" ? target.message : target.otherwise_message;
      }
      rows.push(row);
    }
    const { criterion, action } = target;
    return {
      target: { criterion, action },
      columns,
      rows,
      ...(isElse ? { otherwiseBranch: true } : {}),
    };
  });
}
