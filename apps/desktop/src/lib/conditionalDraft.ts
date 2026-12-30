// WF-125 (CR-014 §3): editing a "Nếu – thì" criteria set (CONDITIONAL).
// Pure helpers; Rust validates and evaluates (WF-124) and is the authority.

import { cellOf, cellProblem, cellTest, optionOf, rawText, rightText } from "./cells";
import type { CellDraft, OpOption } from "./cells";
import { SEED_OPTIONS } from "./criteriaSet";
import type {
  ConditionalAction,
  ConditionalRule,
  CriteriaSetDefinition,
  CriterionDefinition,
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
  /** CR-033: key of the library criterion this copies; "" = this set only. */
  lib: string;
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
  /** CR-033: ids of rules nested in "thì" / "ngược lại thì". */
  thenRules: string[];
  elseRules: string[];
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

/** Anything holding criteria: a "Nếu – thì" set, a "Phân loại" step (CR-044 §5). */
export interface HasCriteria {
  criteria: CriterionItem[];
}

/** Longest id of a criterion, rule or class (`MAX_ID_CHARS` in `criteria.rs`). */
export const MAX_ID_CHARS = 20;

export const nextId = (prefix: string, taken: string[]) => {
  const id = (n: number) => `${prefix.slice(0, MAX_ID_CHARS - String(n).length)}${n}`;
  let n = taken.length + 1;
  while (taken.includes(id(n))) {
    n += 1;
  }
  return id(n);
};

export const newCriterionItem = (draft: HasCriteria): CriterionItem => ({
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
  lib: "",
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
  thenRules: [],
  elseRules: [],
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
    ...(rule.thenRules.length > 0 ? { then_rules: rule.thenRules } : {}),
    ...(rule.elseRules.length > 0 ? { else_rules: rule.elseRules } : {}),
  }));
  return {
    name: draft.name.trim(),
    criteria: draft.criteria.map((c) => ({
      ...toCriterionDefinition(c),
      ...(c.lib ? { lib: c.lib } : {}),
    })),
    combination: { kind: "CONDITIONAL", rules },
    severity: {},
    message: SET_MESSAGE,
  };
}

/** What still blocks a criterion's test, or `null`; the core checks one kept as stored. */
export function testProblem(c: CriterionItem, columns: SchemaColumn[], options: OpOption[]): string | null {
  const column = columns.find((col) => col.key === c.column);
  return c.raw ? null : column ? cellProblem(c, column.type, columns, options) : "chọn cột.";
}

/** One criterion as stored (no `lib`): in a set, or in the library (CR-033). */
export const toCriterionDefinition = (c: CriterionItem): CriterionDefinition => ({
  id: c.id,
  label: c.label.trim(),
  ...(c.section.trim() ? { section: c.section.trim() } : {}),
  column: c.column,
  test: cellTest(c),
  on_missing: c.onMissing,
});

export const criterionItem = (c: CriterionDefinition): CriterionItem => ({
  ...cellOf(c.test),
  id: c.id,
  label: c.label ?? c.id,
  section: c.section ?? "",
  column: c.column,
  onMissing: c.on_missing,
  lib: c.lib ?? "",
});

/**
 * CR-033: the draft with a copy of library criterion `key` (once) and the id
 * of that copy in the set.
 */
export function withLibraryCriterion<D extends HasCriteria>(draft: D, key: string, library: CriterionDefinition): [D, string] {
  const found = draft.criteria.find((c) => c.lib === key);
  if (found) {
    return [draft, found.id];
  }
  const taken = draft.criteria.map((c) => c.id);
  const id = taken.includes(key) ? nextId(`${key}_`, taken) : key;
  return [{ ...draft, criteria: [...draft.criteria, { ...criterionItem(library), id, lib: key }] }, id];
}

/** CR-033: ids of rules nested somewhere; the others are the set's top-level rules. */
export const nestedIds = (rules: RuleItem[]) => new Set(rules.flatMap((r) => [...r.thenRules, ...r.elseRules]));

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
    criteria: definition.criteria.map(criterionItem),
    rules: rules.map((r) => ({
      id: r.id,
      name: r.name,
      when: r.when.map((c) => ({ criterion: c.criterion, holds: c.holds, or: c.or ?? false })),
      then: r.then.map(targetItem),
      elseThen: (r.else ?? []).map(targetItem),
      otherwise: r.otherwise === true,
      severity: r.severity,
      thenRules: r.then_rules ?? [],
      elseRules: r.else_rules ?? [],
    })),
  };
}

/** Wording a finding must not use (AGENTS.md §8); Rust refuses it too. */
const FORBIDDEN = ["gian lận", "chiếm dụng", "khai khống", "vi phạm pháp luật", "kế toán làm sai"];

const messageProblem = (text: string, where: string): string | null => {
  const message = text.trim().toLowerCase();
  if (!message) {
    return null; // CR-033: Rust writes the text from the rule.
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
    const problem = testProblem(c, columns, options);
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
    const nests = rule.thenRules.length + rule.elseRules.length > 0;
    if ((rule.then.length === 0 && !nests) || rule.then.length > MAX_TARGETS) {
      problems.push(`${where}: thêm tiêu chí hoặc quy tắc lồng ở “thì”.`);
    }
    if (rule.elseRules.length > 0 && rule.when.length === 0) {
      problems.push(`${where}: “Ngược lại thì” cần ít nhất một điều kiện “Nếu”.`);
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
  problems.push(...nestingProblems(draft.rules));
  return [...new Set(problems)];
}

/** CR-033: the nesting checks of `conditional.rs`, in words. */
export function nestingProblems(rules: RuleItem[]): string[] {
  const problems: string[] = [];
  const name = (id: string) => rules.find((r) => r.id === id)?.name.trim() || id;
  const parent = new Map<string, string>();
  for (const rule of rules) {
    for (const child of [...rule.thenRules, ...rule.elseRules]) {
      if (child === rule.id || !rules.some((r) => r.id === child)) {
        problems.push(`${name(rule.id)}: quy tắc lồng không hợp lệ.`);
      } else if (parent.has(child)) {
        problems.push(`${name(child)}: chỉ lồng ở một nơi.`);
      } else {
        parent.set(child, rule.id);
      }
    }
  }
  for (const rule of rules) {
    let depth = 0;
    let at = rule.id;
    while (parent.has(at)) {
      at = parent.get(at) as string;
      depth += 1;
      if (at === rule.id || depth > rules.length) {
        problems.push(`${name(rule.id)}: lồng vòng.`);
        break;
      }
    }
  }
  return problems;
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
  if (c.raw) {
    return [rawText(c.raw, c.column, name), missingText[c.onMissing]].filter(Boolean).join(" · ");
  }
  const target = c.column ? name(c.column) : "Chưa chọn cột";
  const option = c.op ? optionOf(c.op, options) : undefined;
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

const criterionLabel = (criteria: CriterionItem[]) => (id: string) => {
  const i = criteria.findIndex((c) => c.id === id);
  return i < 0 ? "(chưa chọn)" : criteria[i].label || `Tiêu chí ${i + 1}`;
};

/** Conditions in words: "A đúng VÀ B không đúng". */
export const whenSummary = (when: ConditionItem[], criteria: CriterionItem[]) =>
  when
    .map((c, i) => `${i === 0 ? "" : c.or ? " HOẶC " : " VÀ "}${criterionLabel(criteria)(c.criterion)} ${c.holds ? "đúng" : "không đúng"}`)
    .join("");

/** CR-023 §3.4: a rule on its card: "Nếu A đúng VÀ B không đúng thì Cấm có C". */
export function ruleSummary(rule: RuleItem, criteria: CriterionItem[], rules: RuleItem[] = []): string {
  const label = criterionLabel(criteria);
  const when = rule.when.length === 0 ? "Luôn luôn" : `Nếu ${whenSummary(rule.when, criteria)}`;
  // CR-033: nested rules by name, after the criteria of the branch.
  const ruleName = (id: string) => `↳ ${rules.find((r) => r.id === id)?.name.trim() || id}`;
  const list = (targets: TargetItem[], nested: string[] = []) =>
    [
      ...targets.map((t) => `${label(t.criterion)} ${ACTIONS.find((a) => a.value === t.action)?.label ?? t.action}`),
      ...nested.map(ruleName),
    ].join(", ");
  const otherwise =
    rule.elseThen.length + rule.elseRules.length > 0
      ? `; ngược lại thì ${list(rule.elseThen, rule.elseRules)}`
      : rule.otherwise
        ? " (có Ngược lại)"
        : "";
  return `${when} thì ${list(rule.then, rule.thenRules)}${otherwise}`;
}

/** CR-033: the draft without rule `id`; rules nested in it become top-level. */
export function removeRule(draft: ConditionalDraft, id: string): ConditionalDraft {
  return {
    ...draft,
    rules: draft.rules
      .filter((r) => r.id !== id)
      .map((r) => ({
        ...r,
        thenRules: r.thenRules.filter((x) => x !== id),
        elseRules: r.elseRules.filter((x) => x !== id),
      })),
  };
}

/** CR-033: rule `id` and the rules above it (a rule cannot nest one of these). */
export function ruleAndParents(rules: RuleItem[], id: string): Set<string> {
  const out = new Set<string>([id]);
  let at = id;
  for (let i = 0; i < rules.length; i += 1) {
    const up = rules.find((r) => r.thenRules.includes(at) || r.elseRules.includes(at));
    if (!up || out.has(up.id)) {
      break;
    }
    out.add(up.id);
    at = up.id;
  }
  return out;
}

/** CR-033: library copies no rule uses are dropped on save; own criteria stay. */
export function withoutUnusedCopies(draft: ConditionalDraft): ConditionalDraft {
  const used = new Set(
    draft.rules.flatMap((r) => [...r.when, ...r.then, ...r.elseThen].map((x) => x.criterion)),
  );
  return { ...draft, criteria: draft.criteria.filter((c) => !c.lib || used.has(c.id)) };
}

/**
 * CR-033: the rules in the order the list shows them: each top-level rule,
 * then the rules nested in it ("thì" first, then "ngược lại"), numbered 1, 1.1…
 */
export function ruleTree(rules: RuleItem[]): { rule: RuleItem; number: string; depth: number }[] {
  const nested = nestedIds(rules);
  const out: { rule: RuleItem; number: string; depth: number }[] = [];
  const seen = new Set<string>();
  const walk = (rule: RuleItem, number: string, depth: number) => {
    if (seen.has(rule.id)) return;
    seen.add(rule.id);
    out.push({ rule, number, depth });
    [...rule.thenRules, ...rule.elseRules]
      .map((id) => rules.find((r) => r.id === id))
      .forEach((child, i) => child && walk(child, `${number}.${i + 1}`, depth + 1));
  };
  rules.filter((r) => !nested.has(r.id)).forEach((r, i) => walk(r, String(i + 1), 0));
  return out;
}

/** CR-033: the ids rule `id` is ordered among: its parent's branch, or the top-level rules. */
export function ruleSiblings(rules: RuleItem[], id: string): string[] {
  const parent = rules.find((r) => r.thenRules.includes(id) || r.elseRules.includes(id));
  if (parent) return parent.thenRules.includes(id) ? parent.thenRules : parent.elseRules;
  const nested = nestedIds(rules);
  return rules.filter((r) => !nested.has(r.id)).map((r) => r.id);
}

/**
 * CR-033: rule `id` takes the place of `target`, a rule of the same list
 * (order = priority). Any other target leaves the draft as it is.
 */
export function moveRuleTo(draft: ConditionalDraft, id: string, target: string): ConditionalDraft {
  const siblings = ruleSiblings(draft.rules, id);
  if (id === target || !siblings.includes(target)) return draft;
  const parent = draft.rules.find((r) => r.thenRules === siblings || r.elseRules === siblings);
  if (parent) {
    const key = parent.thenRules === siblings ? "thenRules" : "elseRules";
    const ids = moveItem(siblings, siblings.indexOf(id), siblings.indexOf(target));
    return { ...draft, rules: draft.rules.map((r) => (r.id === parent.id ? { ...r, [key]: ids } : r)) };
  }
  const at = (x: string) => draft.rules.findIndex((r) => r.id === x);
  return { ...draft, rules: moveItem(draft.rules, at(id), at(target)) };
}

/** CR-033: moves rule `id` one place up (-1) or down (+1) in its list. */
export function moveRule(draft: ConditionalDraft, id: string, step: -1 | 1): ConditionalDraft {
  const siblings = ruleSiblings(draft.rules, id);
  const other = siblings[siblings.indexOf(id) + step];
  return other ? moveRuleTo(draft, id, other) : draft;
}

/**
 * CR-033: a criterion of another set copied in as this set's own (no `lib`).
 * One with the same content already here is reused.
 */
export function withOwnCriterion<D extends HasCriteria>(draft: D, item: CriterionItem): [D, string] {
  const same = (c: CriterionItem) =>
    JSON.stringify(toCriterionDefinition({ ...c, id: "", lib: "" })) ===
    JSON.stringify(toCriterionDefinition({ ...item, id: "", lib: "" }));
  const found = draft.criteria.find(same);
  if (found) {
    return [draft, found.id];
  }
  const taken = draft.criteria.map((c) => c.id);
  const id = taken.includes(item.id) || !item.id ? nextId(`${item.id || "c"}_`, taken) : item.id;
  return [{ ...draft, criteria: [...draft.criteria, { ...item, id, lib: "" }] }, id];
}
