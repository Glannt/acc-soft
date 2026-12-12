// WF-125 (CR-014 §3): editing a "Nếu – thì" criteria set (CONDITIONAL).
// Pure helpers; Rust validates and evaluates (WF-124) and is the authority.

import { cellOf, cellProblem, cellTest, rightText } from "./cells";
import type { CellDraft, OpOption } from "./cells";
import { SEED_OPTIONS } from "./criteriaSet";
import type {
  ConditionalAction,
  ConditionalRule,
  CriteriaSetDefinition,
  OnMissing,
  SchemaColumn,
  Severity,
} from "../types";

/** Same limits as Rust (`criteria/conditional.rs`). */
// CR-023 §3.4: the core's caps (`criteria/conditional.rs`).
export const MAX_CRITERIA = 200;
export const MAX_RULES = 200;
export const MAX_CONDITIONS = 50;
export const MAX_TARGETS = 50;
const MAX_NAME_CHARS = 80;

/** The set's own text: CR-014 §3.7 stops on undetermined data, so it is never a finding. */
export const SET_MESSAGE = "Dữ liệu chưa đủ để kết luận — cần xác minh với chứng từ nguồn";

export const ACTIONS: { value: ConditionalAction; label: string; hint: string }[] = [
  // CR-024: each next criterion "phải đúng" or "phải sai"; OPTIONAL only on older sets.
  { value: "REQUIRE", label: "phải đúng", hint: "Không đạt khi tiêu chí sai" },
  { value: "FORBID", label: "phải sai", hint: "Không đạt khi tiêu chí đúng" },
  { value: "OPTIONAL", label: "tùy chọn (cũ)", hint: "Không bao giờ báo" },
];

export interface CriterionItem extends CellDraft {
  id: string;
  label: string;
  section: string;
  column: string;
  onMissing: OnMissing;
}

export interface ConditionItem {
  criterion: string;
  holds: boolean;
  /** CR-030: joined to the previous one by HOẶC (VÀ binds first). */
  or?: boolean;
}

export interface TargetItem {
  criterion: string;
  action: ConditionalAction;
  message: string;
  otherwiseMessage: string;
}

export interface RuleItem {
  id: string;
  name: string;
  when: ConditionItem[];
  then: TargetItem[];
  /** CR-024: "Ngược lại thì". */
  elseThen: TargetItem[];
  otherwise: boolean;
  /** "" until chosen: there is no default (ADR-012 §3). */
  severity: Severity | "";
}

export interface ConditionalDraft {
  key: string;
  name: string;
  criteria: CriterionItem[];
  rules: RuleItem[];
}

export const emptyConditionalDraft = (): ConditionalDraft => ({
  key: "",
  name: "",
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
  op: "HAS_VALUE",
  text: "",
  min: "",
  max: "",
  right: "",
  negate: false,
  more: [],
  caseSensitive: false,
  onMissing: "UNKNOWN",
});

export const newRuleItem = (draft: ConditionalDraft): RuleItem => ({
  id: nextId(
    "r",
    draft.rules.map((r) => r.id),
  ),
  name: "",
  when: [],
  then: [newTargetItem(draft)],
  elseThen: [],
  otherwise: false,
  severity: "",
});

export const newConditionItem = (draft: ConditionalDraft): ConditionItem => ({
  criterion: draft.criteria[0]?.id ?? "",
  holds: true,
  or: false,
});

export function newTargetItem(draft: ConditionalDraft): TargetItem {
  return {
    criterion: draft.criteria[0]?.id ?? "",
    action: "FORBID",
    message: "",
    otherwiseMessage: "",
  };
}

export const isConditional = (definition: CriteriaSetDefinition) => definition.combination.kind === "CONDITIONAL";

/** The stored definition of a draft whose problems are all fixed. */
export function toConditionalDefinition(draft: ConditionalDraft): CriteriaSetDefinition {
  const rules: ConditionalRule[] = draft.rules.map((rule) => ({
    id: rule.id,
    name: rule.name.trim(),
    when: rule.when.map((c, i) => ({ criterion: c.criterion, holds: c.holds, ...(c.or && i > 0 ? { or: true } : {}) })),
    then: rule.then.map((t) => ({
      criterion: t.criterion,
      action: t.action,
      ...(t.action === "OPTIONAL" ? {} : { message: t.message.trim() }),
      ...(t.action !== "OPTIONAL" && rule.otherwise ? { otherwise_message: t.otherwiseMessage.trim() } : {}),
    })),
    ...(rule.elseThen.length > 0
      ? {
          else: rule.elseThen.map((t) => ({
            criterion: t.criterion,
            action: t.action,
            ...(t.action === "OPTIONAL" ? {} : { message: t.message.trim() }),
          })),
        }
      : {}),
    ...(rule.otherwise ? { otherwise: true } : {}),
    severity: (rule.severity || "WARNING") as Severity,
  }));
  return {
    name: draft.name.trim(),
    criteria: draft.criteria.map((c) => ({
      id: c.id,
      label: c.label.trim(),
      ...(c.section.trim() ? { section: c.section.trim() } : {}),
      column: c.column,
      test: cellTest(c),
      on_missing: c.onMissing,
    })),
    combination: { kind: "CONDITIONAL", rules },
    severity: {},
    message: SET_MESSAGE,
  };
}

const targetItem = (t: ConditionalRule["then"][number]): TargetItem => ({
  criterion: t.criterion,
  action: t.action,
  message: t.message ?? "",
  otherwiseMessage: t.otherwise_message ?? "",
});

/** A draft from a stored CONDITIONAL version, to edit it into the next version. */
export function fromConditionalDefinition(key: string, definition: CriteriaSetDefinition): ConditionalDraft {
  const rules = definition.combination.kind === "CONDITIONAL" ? definition.combination.rules : [];
  return {
    key,
    name: definition.name,
    criteria: definition.criteria.map((c) => ({
      ...cellOf(c.test),
      id: c.id,
      label: c.label ?? c.id,
      section: c.section ?? "",
      column: c.column,
      onMissing: c.on_missing,
    })),
    rules: rules.map((r) => ({
      id: r.id,
      name: r.name,
      when: r.when.map((c) => ({ criterion: c.criterion, holds: c.holds, or: c.or ?? false })),
      then: r.then.map(targetItem),
      elseThen: (r.else ?? []).map(targetItem),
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
  draft.criteria.forEach((c, index) => {
    const name = c.label.trim() || `Tiêu chí ${index + 1}`;
    if (!c.label.trim() || c.label.trim().length > MAX_NAME_CHARS) {
      problems.push(`Tiêu chí ${index + 1}: đặt tên (tối đa ${MAX_NAME_CHARS} ký tự).`);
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
    if (rule.when.length > MAX_CONDITIONS) {
      problems.push(`${where}: tối đa ${MAX_CONDITIONS} điều kiện.`);
    }
    if (rule.then.length === 0 || rule.then.length > MAX_TARGETS) {
      problems.push(`${where}: cần 1–${MAX_TARGETS} tiêu chí tiếp theo.`);
    }
    if (rule.otherwise && rule.when.length === 0) {
      problems.push(`${where}: “Ngược lại” cần ít nhất một điều kiện “Nếu”.`);
    }
    if (rule.elseThen.length > 0 && rule.when.length === 0) {
      problems.push(`${where}: “Ngược lại thì” cần ít nhất một điều kiện “Nếu”.`);
    }
    if (rule.elseThen.length > MAX_TARGETS) {
      problems.push(`${where}: tối đa ${MAX_TARGETS} tiêu chí ở “Ngược lại thì”.`);
    }
    if (rule.elseThen.length > 0 && rule.otherwise) {
      problems.push(`${where}: dùng “Ngược lại thì”, bỏ ô “Ngược lại” kiểu cũ.`);
    }
    const elseTargets = rule.elseThen.map((t) => t.criterion);
    if (new Set(elseTargets).size !== elseTargets.length) {
      problems.push(`${where}: một tiêu chí chỉ ở phần “Ngược lại thì” một lần.`);
    }
    for (const target of rule.elseThen.filter((t) => t.action !== "OPTIONAL")) {
      push(messageProblem(target.message, `${where} (ngược lại thì)`));
    }
    if ([...rule.when, ...rule.then, ...rule.elseThen].some((item) => !ids.has(item.criterion))) {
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

/** CR-023 §3.4: the list with the item at `from` moved to `to` (order = priority). */
export function moveItem<T>(list: T[], from: number, to: number): T[] {
  if (from === to || from < 0 || to < 0 || from >= list.length || to >= list.length) {
    return list;
  }
  const next = [...list];
  const [item] = next.splice(from, 1);
  next.splice(to, 0, item);
  return next;
}

const missingText: Record<OnMissing, string> = {
  UNKNOWN: "",
  FALSE: "ô trống tính là sai",
  TRUE: "ô trống tính là đúng",
};

/**
 * CR-023 §3.4: a criterion on its card, in words: "Tên hàng · chứa từ khóa ·
 * SALE". Display only; the core evaluates the saved definition.
 */
export function criterionSummary(
  c: CriterionItem,
  columns: SchemaColumn[],
  options: OpOption[],
  /** Known codes of a column in words, e.g. LEFT_ONLY → "Chỉ có ở HDCT". */
  choicesOf: (key: string) => { value: string; label: string }[] | null = () => null,
): string {
  const choices = choicesOf(c.column);
  const words = (text: string) =>
    choices
      ? text
          .split(",")
          .map((v) => v.trim())
          .filter(Boolean)
          .map((v) => choices.find((x) => x.value === v)?.label ?? v)
          .join(", ")
      : text;
  const name = (key: string) => {
    const col = columns.find((x) => x.key === key);
    return col ? col.label || col.letter || col.key : key;
  };
  const target = c.column ? name(c.column) : "Chưa chọn cột";
  const option = options.find((o) => o.op === c.op);
  const operand = !option
    ? ""
    : option.operand === "range"
      ? `${c.min || "…"} – ${c.max || "…"}`
      : option.operand === "value"
        ? choices && !c.right
          ? words(c.text)
          : rightText(c, name)
        : option.operand === "list"
          ? words(c.text)
          : "";
  return [target, option?.label ?? (c.op ? c.op : "chưa chọn phép"), operand, missingText[c.onMissing]]
    .filter(Boolean)
    .join(" · ");
}

/** CR-023 §3.4: a rule on its card: "Nếu A đúng VÀ B không đúng thì Cấm có C". */
export function ruleSummary(rule: RuleItem, criteria: CriterionItem[]): string {
  const label = (id: string) => {
    const i = criteria.findIndex((c) => c.id === id);
    return i < 0 ? "(chưa chọn)" : criteria[i].label || `Tiêu chí ${i + 1}`;
  };
  const when =
    rule.when.length === 0
      ? "Luôn luôn"
      : `Nếu ${rule.when
          .map((c, i) => `${i === 0 ? "" : c.or ? " HOẶC " : " VÀ "}${label(c.criterion)} ${c.holds ? "đúng" : "không đúng"}`)
          .join("")}`;
  const list = (targets: TargetItem[]) =>
    targets
      .map((t) => `${label(t.criterion)} ${ACTIONS.find((a) => a.value === t.action)?.label ?? t.action}`)
      .join(", ");
  const otherwise = rule.elseThen.length > 0 ? `; ngược lại thì ${list(rule.elseThen)}` : rule.otherwise ? " (có Ngược lại)" : "";
  return `${when} thì ${list(rule.then)}${otherwise}`;
}
