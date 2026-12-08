// WF-125 (CR-014 §3): editing a "Nếu – thì" criteria set (CONDITIONAL).
// Pure helpers; Rust validates and evaluates (WF-124) and is the authority.

import { cellOf, cellProblem, cellTest } from "./cells";
import type { CellDraft, OpOption } from "./cells";
import { GROUP_TESTS, SEED_OPTIONS, needsQuantifier, usableGroups } from "./criteriaSet";
import { groupNameKey } from "./sourceSchema";
import type {
  ColumnGroupDefinition,
  ConditionalAction,
  ConditionalRule,
  CriteriaSetDefinition,
  OnMissing,
  Quantifier,
  SchemaColumn,
  Severity,
  TableGrain,
} from "../types";

/** Same limits as Rust (`criteria/conditional.rs`). */
export const MAX_CRITERIA = 30;
export const MAX_RULES = 20;
export const MAX_CONDITIONS = 3;
export const MAX_TARGETS = 5;
const MAX_NAME_CHARS = 80;

/** The set's own text: CR-014 §3.7 stops on undetermined data, so it is never a finding. */
export const SET_MESSAGE = "Dữ liệu chưa đủ để kết luận — cần xác minh với chứng từ nguồn";

export const ACTIONS: { value: ConditionalAction; label: string; hint: string }[] = [
  { value: "REQUIRE", label: "Bắt buộc có", hint: "Không đạt khi tiêu chí không đúng" },
  { value: "FORBID", label: "Cấm có", hint: "Không đạt khi tiêu chí đúng" },
  { value: "OPTIONAL", label: "Tùy chọn", hint: "Có hay không đều được" },
];

export interface CriterionItem extends CellDraft {
  id: string;
  label: string;
  section: string;
  column: string;
  /** A column group name; "" = the criterion reads `column`. */
  group: string;
  onMissing: OnMissing;
}

export interface ConditionItem {
  criterion: string;
  holds: boolean;
  quantifier: Quantifier;
}

export interface TargetItem {
  criterion: string;
  action: ConditionalAction;
  quantifier: Quantifier;
  message: string;
  otherwiseMessage: string;
}

export interface RuleItem {
  id: string;
  name: string;
  scope: "ROW" | "GROUP";
  when: ConditionItem[];
  then: TargetItem[];
  otherwise: boolean;
  /** "" until chosen: there is no default (ADR-012 §3). */
  severity: Severity | "";
}

export interface ConditionalDraft {
  key: string;
  name: string;
  /** On a file with a group column, which table is checked. */
  table: TableGrain;
  /** The set's group column(s); empty = rules read line by line only. */
  groupKey: string[];
  criteria: CriterionItem[];
  rules: RuleItem[];
}

export const emptyConditionalDraft = (groupKey: string[] = []): ConditionalDraft => ({
  key: "",
  name: "",
  table: "LINE",
  groupKey,
  criteria: [],
  rules: [],
});

const nextId = (prefix: string, taken: string[]) => {
  let n = taken.length + 1;
  while (taken.includes(`${prefix}${n}`)) {
    n += 1;
  }
  return `${prefix}${n}`;
};

export const newCriterionItem = (draft: ConditionalDraft): CriterionItem => ({
  id: nextId(
    "c",
    draft.criteria.map((c) => c.id),
  ),
  label: "",
  section: "",
  column: "",
  group: "",
  op: "HAS_VALUE",
  text: "",
  min: "",
  max: "",
  right: "",
  caseSensitive: false,
  onMissing: "UNKNOWN",
});

export const newRuleItem = (draft: ConditionalDraft): RuleItem => ({
  id: nextId(
    "r",
    draft.rules.map((r) => r.id),
  ),
  name: "",
  scope: "ROW",
  when: [],
  then: [newTargetItem(draft)],
  otherwise: false,
  severity: "",
});

export const newConditionItem = (draft: ConditionalDraft): ConditionItem => ({
  criterion: draft.criteria[0]?.id ?? "",
  holds: true,
  quantifier: "ANY_LINE",
});

export function newTargetItem(draft: ConditionalDraft): TargetItem {
  return {
    criterion: draft.criteria[0]?.id ?? "",
    action: "FORBID",
    quantifier: "ANY_LINE",
    message: "",
    otherwiseMessage: "",
  };
}

/** Whether a criterion read by a rule needs "ít nhất 1 dòng / mọi dòng". */
export function ruleNeedsQuantifier(
  rule: Pick<RuleItem, "scope">,
  criterion: CriterionItem | undefined,
  columns: SchemaColumn[],
  groups: ColumnGroupDefinition[],
): boolean {
  return rule.scope === "GROUP" && !!criterion && needsQuantifier(criterion, columns, groups);
}

export const isConditional = (definition: CriteriaSetDefinition) => definition.combination.kind === "CONDITIONAL";

/** The stored definition of a draft whose problems are all fixed. */
export function toConditionalDefinition(
  draft: ConditionalDraft,
  columns: SchemaColumn[],
  groups: ColumnGroupDefinition[] = [],
): CriteriaSetDefinition {
  const byId = (id: string) => draft.criteria.find((c) => c.id === id);
  const quantified = (rule: RuleItem, id: string, quantifier: Quantifier) =>
    ruleNeedsQuantifier(rule, byId(id), columns, groups) ? { quantifier } : {};
  const rules: ConditionalRule[] = draft.rules.map((rule) => ({
    id: rule.id,
    name: rule.name.trim(),
    scope: rule.scope,
    when: rule.when.map((c) => ({
      criterion: c.criterion,
      holds: c.holds,
      ...quantified(rule, c.criterion, c.quantifier),
    })),
    then: rule.then.map((t) => ({
      criterion: t.criterion,
      action: t.action,
      ...quantified(rule, t.criterion, t.quantifier),
      ...(t.action === "OPTIONAL" ? {} : { message: t.message.trim() }),
      ...(t.action !== "OPTIONAL" && rule.otherwise ? { otherwise_message: t.otherwiseMessage.trim() } : {}),
    })),
    ...(rule.otherwise ? { otherwise: true } : {}),
    severity: (rule.severity || "WARNING") as Severity,
  }));
  return {
    name: draft.name.trim(),
    grain: draft.groupKey.length > 0 ? { kind: "GROUP", key: draft.groupKey } : { kind: "ROW" },
    criteria: draft.criteria.map((c) => ({
      id: c.id,
      label: c.label.trim(),
      ...(c.section.trim() ? { section: c.section.trim() } : {}),
      column: c.group ? "" : c.column,
      ...(c.group ? { group: c.group } : {}),
      test: cellTest(c),
      on_missing: c.onMissing,
    })),
    combination: { kind: "CONDITIONAL", rules },
    severity: {},
    message: SET_MESSAGE,
    ...(draft.table === "ORDER" ? { table: "ORDER" as const } : {}),
  };
}

/** A draft from a stored CONDITIONAL version, to edit it into the next version. */
export function fromConditionalDefinition(key: string, definition: CriteriaSetDefinition): ConditionalDraft {
  const rules = definition.combination.kind === "CONDITIONAL" ? definition.combination.rules : [];
  return {
    key,
    name: definition.name,
    table: definition.table ?? "LINE",
    groupKey: definition.grain.kind === "GROUP" ? definition.grain.key : [],
    criteria: definition.criteria.map((c) => ({
      ...cellOf(c.test),
      id: c.id,
      label: c.label ?? c.id,
      section: c.section ?? "",
      column: c.column,
      group: c.group ?? "",
      onMissing: c.on_missing,
    })),
    rules: rules.map((r) => ({
      id: r.id,
      name: r.name,
      scope: r.scope,
      when: r.when.map((c) => ({ criterion: c.criterion, holds: c.holds, quantifier: c.quantifier ?? "ANY_LINE" })),
      then: r.then.map((t) => ({
        criterion: t.criterion,
        action: t.action,
        quantifier: t.quantifier ?? "ANY_LINE",
        message: t.message ?? "",
        otherwiseMessage: t.otherwise_message ?? "",
      })),
      otherwise: r.otherwise === true,
      severity: r.severity,
    })),
  };
}

/** Wording a finding must not use (AGENTS.md §8); Rust refuses it too. */
const FORBIDDEN = ["gian lận", "chiếm dụng", "khai khống", "vi phạm pháp luật", "kế toán làm sai"];

const messageProblem = (text: string, where: string): string | null => {
  const message = text.trim().toLowerCase();
  if (!message) {
    return `${where}: chưa nhập câu báo.`;
  }
  return FORBIDDEN.some((word) => message.includes(word))
    ? `${where}: câu báo cần trung tính, ví dụ “Chênh lệch cần kiểm tra”.`
    : null;
};

/** What still blocks saving, in plain words (the full check runs in Rust). */
export function conditionalProblems(
  draft: ConditionalDraft,
  columns: SchemaColumn[],
  groups: ColumnGroupDefinition[] = [],
  options: OpOption[] = SEED_OPTIONS,
): string[] {
  const problems: string[] = [];
  const push = (problem: string | null) => problem && problems.push(problem);
  if (!draft.name.trim()) {
    problems.push("Chưa đặt tên bộ tiêu chí.");
  }
  if (draft.criteria.length === 0 || draft.criteria.length > MAX_CRITERIA) {
    problems.push(`Cần 1–${MAX_CRITERIA} tiêu chí.`);
  }
  const offered = usableGroups(groups, columns);
  const byGroup = new Set(
    draft.rules
      .filter((r) => r.scope === "GROUP")
      .flatMap((r) => [...r.when, ...r.then].map((item) => item.criterion)),
  );
  draft.criteria.forEach((c, index) => {
    const name = c.label.trim() || `Tiêu chí ${index + 1}`;
    if (!c.label.trim() || c.label.trim().length > MAX_NAME_CHARS) {
      problems.push(`Tiêu chí ${index + 1}: đặt tên (tối đa ${MAX_NAME_CHARS} ký tự).`);
    }
    if (c.group) {
      const group = offered.find((g) => groupNameKey(g.name) === groupNameKey(c.group));
      const whole = group?.columns.map((k) => !!columns.find((col) => col.key === k)?.group_value) ?? [];
      if (!group) {
        problems.push(`${name}: nhóm cột “${c.group}” không có trong bảng đang đọc.`);
      } else if (!GROUP_TESTS.some((t) => t.op === c.op)) {
        problems.push(`${name}: nhóm cột chỉ dùng “có giá trị” hoặc “để trống”.`);
      } else if (byGroup.has(c.id) && whole.includes(true) && whole.includes(false)) {
        problems.push(`${name}: nhóm “${c.group}” trộn cột theo dòng và cột giá trị của nhóm.`);
      }
      return;
    }
    const column = columns.find((col) => col.key === c.column);
    if (!column) {
      problems.push(`${name}: chọn cột.`);
      return;
    }
    const problem = cellProblem(c, column.type, columns, options);
    if (problem) {
      problems.push(`${name}: ${problem}`);
    }
  });
  if (draft.rules.length === 0 || draft.rules.length > MAX_RULES) {
    problems.push(`Cần 1–${MAX_RULES} quy tắc.`);
  }
  const ids = new Set(draft.criteria.map((c) => c.id));
  draft.rules.forEach((rule, index) => {
    const where = rule.name.trim() || `Quy tắc ${index + 1}`;
    if (!rule.name.trim()) {
      problems.push(`Quy tắc ${index + 1}: đặt tên.`);
    }
    if (!rule.severity) {
      problems.push(`${where}: chọn mức độ.`);
    }
    if (rule.scope === "GROUP" && draft.groupKey.length === 0) {
      problems.push(`${where}: xét theo nhóm cần chọn cột nhóm của bộ.`);
    }
    if (rule.when.length > MAX_CONDITIONS) {
      problems.push(`${where}: tối đa ${MAX_CONDITIONS} điều kiện.`);
    }
    if (rule.then.length === 0 || rule.then.length > MAX_TARGETS) {
      problems.push(`${where}: cần 1–${MAX_TARGETS} tiêu chí tiếp theo.`);
    }
    if (rule.otherwise && rule.when.length === 0) {
      problems.push(`${where}: “Ngược lại” cần ít nhất một điều kiện “Nếu”.`);
    }
    if ([...rule.when, ...rule.then].some((item) => !ids.has(item.criterion))) {
      problems.push(`${where}: chọn tiêu chí cho mọi điều kiện và tiêu chí tiếp theo.`);
    }
    const targets = rule.then.map((t) => t.criterion);
    if (new Set(targets).size !== targets.length) {
      problems.push(`${where}: một tiêu chí chỉ ở phần “thì” một lần.`);
    }
    for (const target of rule.then.filter((t) => t.action !== "OPTIONAL")) {
      push(messageProblem(target.message, where));
      if (rule.otherwise) {
        push(messageProblem(target.otherwiseMessage, `${where} (ngược lại)`));
      }
    }
  });
  return [...new Set(problems)];
}
