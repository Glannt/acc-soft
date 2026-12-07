// WF-075: editing a criteria set ("Kiểm tra", CR-002, ADR-012 §3, §4).
// Pure helpers; the Rust validator is the authority when saving or previewing.

import { groupNameKey } from "./sourceSchema";
import { fromPrefixCombination, prefixTableProblems, toPrefixCombination } from "./staffPrefix";
import type { PrefixTableDraft } from "./staffPrefix";
import type {
  ColumnGroupDefinition,
  ColumnType,
  CriteriaExpr,
  CriteriaOp,
  CriteriaSetDefinition,
  CriteriaTest,
  MatchOutcome,
  OnMissing,
  Quantifier,
  SchemaColumn,
  Severity,
  TableGrain,
} from "../types";

type Operand = "none" | "list" | "value" | "range";

const TEXTUAL: ColumnType[] = ["TEXT", "CODE"];
const NUMERIC: ColumnType[] = ["MONEY", "QUANTITY", "PERCENT"];
const ANY: ColumnType[] = ["TEXT", "CODE", "MONEY", "QUANTITY", "PERCENT", "DATE_TIME"];

/** Allowlisted tests in plain words, with the column types each accepts (ADR-012 §3). */
export const TESTS: { op: CriteriaOp; label: string; types: ColumnType[]; operand: Operand; hint?: string }[] = [
  { op: "CONTAINS_KEYWORD", label: "có từ khóa", types: TEXTUAL, operand: "list", hint: "Cả từ, không phân biệt hoa thường; cách nhau bằng dấu phẩy." },
  { op: "HAS_VALUE", label: "có giá trị", types: ANY, operand: "none", hint: "Số: khác 0." },
  { op: "IS_EMPTY", label: "để trống", types: ANY, operand: "none" },
  { op: "EQUALS", label: "bằng", types: TEXTUAL, operand: "value" },
  { op: "IN_LIST", label: "là một trong", types: TEXTUAL, operand: "list", hint: "Cách nhau bằng dấu phẩy." },
  { op: "PREFIX_IN", label: "bắt đầu bằng", types: ["CODE"], operand: "list", hint: "Ví dụ: HD, CHHD, TH." },
  { op: "GT", label: "lớn hơn", types: NUMERIC, operand: "value" },
  { op: "LT", label: "nhỏ hơn", types: NUMERIC, operand: "value" },
  { op: "BETWEEN", label: "trong khoảng (gồm hai đầu)", types: NUMERIC, operand: "range" },
];

export const testsFor = (type: ColumnType | undefined) => (type ? TESTS.filter((t) => t.types.includes(type)) : []);
/** WF-090: the only tests a column group takes. */
export const GROUP_TESTS = TESTS.filter((t) => t.op === "HAS_VALUE" || t.op === "IS_EMPTY");

/** Picker value of a group, so groups and columns share one list. */
const GROUP_TARGET = "group:";

/** Groups of the file schema whose columns are all in the table read (CR-004 §4.5). */
export const usableGroups = (groups: ColumnGroupDefinition[], columns: SchemaColumn[]) =>
  groups.filter((g) => g.columns.every((k) => columns.some((c) => c.key === k)));

const findGroup = (groups: ColumnGroupDefinition[], name: string) =>
  groups.find((g) => groupNameKey(g.name) === groupNameKey(name));

/** A group of whole-group columns is read once per group, without "có dòng nào / mọi dòng". */
const wholeGroup = (group: ColumnGroupDefinition, columns: SchemaColumn[]) =>
  group.columns.every((k) => columns.find((c) => c.key === k)?.group_value);

/** The picker value of a criterion: its column key, or its group. */
export const targetOf = (c: { column: string; group: string }) => (c.group ? GROUP_TARGET + c.group : c.column);

/** The draft fields for a picked column or group; the test is kept when it still applies. */
export function pickTarget(
  value: string,
  op: CriteriaOp,
  columns: SchemaColumn[],
): { column: string; group: string; op: CriteriaOp } {
  if (value.startsWith(GROUP_TARGET)) {
    return { column: "", group: value.slice(GROUP_TARGET.length), op: op === "IS_EMPTY" ? op : "HAS_VALUE" };
  }
  const allowed = testsFor(columns.find((c) => c.key === value)?.type);
  return { column: value, group: "", op: allowed.some((t) => t.op === op) ? op : (allowed[0]?.op ?? "HAS_VALUE") };
}

/** Whether a criterion needs "có dòng nào / mọi dòng" in group grain. */
export function needsQuantifier(
  c: { column: string; group: string },
  columns: SchemaColumn[],
  groups: ColumnGroupDefinition[],
): boolean {
  if (c.group) {
    const group = findGroup(groups, c.group);
    return !!group && !wholeGroup(group, columns);
  }
  return !columns.find((col) => col.key === c.column)?.group_value;
}

export const operandOf = (op: CriteriaOp): Operand => TESTS.find((t) => t.op === op)?.operand ?? "none";

/** Outcome names per combination; `EXPRESSION` reads true / false / unknown. */
export function outcomesFor(
  combination: "EXPRESSION" | "CLASSIFY",
  withRules = false,
): { outcome: MatchOutcome; label: string }[] {
  return combination === "EXPRESSION"
    ? [
        { outcome: "FULL_MATCH", label: withRules ? `Luật ${FIRST_RULE} (biểu thức trên) đúng` : "Biểu thức đúng" },
        { outcome: "NO_MATCH", label: "Biểu thức sai" },
        { outcome: "INSUFFICIENT_DATA", label: "Không đủ dữ liệu" },
      ]
    : [
        { outcome: "FULL_MATCH", label: "Full Match · mọi tiêu chí thỏa" },
        { outcome: "PARTIAL_MATCH", label: "Partial Match · có thỏa, có không" },
        { outcome: "NO_MATCH", label: "No Match · không tiêu chí nào thỏa" },
        { outcome: "INSUFFICIENT_DATA", label: "Không đủ dữ liệu" },
      ];
}

/** The "Gợi ý mức độ" suggestions (ADR-012 Q-5); only applied when the switch is on. */
export function suggestedSeverity(combination: "EXPRESSION" | "CLASSIFY"): Partial<Record<MatchOutcome, Severity>> {
  return combination === "EXPRESSION"
    ? { FULL_MATCH: "ERROR", INSUFFICIENT_DATA: "INFO" }
    : { PARTIAL_MATCH: "WARNING", NO_MATCH: "ERROR", INSUFFICIENT_DATA: "INFO" };
}

export interface CriterionDraft {
  id: string;
  column: string;
  /** WF-090: a column group name; "" = the criterion reads `column`. */
  group: string;
  op: CriteriaOp;
  /** Keywords, values or prefixes separated by commas; or the single value. */
  text: string;
  min: string;
  max: string;
  quantifier: Quantifier;
  onMissing: OnMissing;
}

/**
 * WF-091: a rule after the first. The first rule is the set's own expression,
 * message and FULL_MATCH severity, so a set saved before reads as one rule.
 */
export interface RuleDraft {
  id: string;
  name: string;
  /** `c1 VÀ KHÔNG c2`. */
  expression: string;
  message: string;
  /** "" until chosen: there is no default (ADR-012 §3). */
  severity: Severity | "";
}

/** Id of the first rule (the set's own expression) when saved as rules. */
export const FIRST_RULE = "r1";
/** Same limit as Rust `MAX_RULES`. */
export const MAX_RULES = 20;

export interface CriteriaDraft {
  key: string;
  name: string;
  grain: "ROW" | "GROUP";
  groupKey: string[];
  criteria: CriterionDraft[];
  combination: "EXPRESSION" | "CLASSIFY";
  /** `c1 VÀ (c2 HOẶC c3)`. */
  expression: string;
  severity: Partial<Record<MatchOutcome, Severity>>;
  message: string;
  /** WF-091: rules after the first (`EXPRESSION` only); empty = one rule, saved as before. */
  rules: RuleDraft[];
  /** WF-089: on a file with a group column, which table is checked. */
  table: TableGrain;
  /** WF-105: "Kiểm tra theo mã nhân viên"; `null` = a set of criteria. */
  prefixTable: PrefixTableDraft | null;
}

export const emptyCriteriaDraft = (groupKey: string[] = []): CriteriaDraft => ({
  key: "",
  name: "",
  grain: "ROW",
  groupKey,
  criteria: [],
  combination: "EXPRESSION",
  expression: "",
  severity: suggestedSeverity("EXPRESSION"),
  message: "",
  rules: [],
  table: "LINE",
  prefixTable: null,
});

/** A new rule with the next free id (`r2`, `r3`…). */
export function newRule(draft: CriteriaDraft, severity: Severity | "" = ""): RuleDraft {
  const taken = new Set([FIRST_RULE, ...draft.rules.map((r) => r.id)]);
  let n = draft.rules.length + 2;
  while (taken.has(`r${n}`)) {
    n += 1;
  }
  return { id: `r${n}`, name: "", expression: "", message: "", severity };
}

export function newCriterion(draft: CriteriaDraft): CriterionDraft {
  const taken = new Set(draft.criteria.map((c) => c.id));
  let n = draft.criteria.length + 1;
  while (taken.has(`c${n}`)) {
    n += 1;
  }
  return { id: `c${n}`, column: "", group: "", op: "HAS_VALUE", text: "", min: "", max: "", quantifier: "ANY_LINE", onMissing: "UNKNOWN" };
}

export const splitList = (text: string) =>
  text
    .split(/[,\n]/)
    .map((item) => item.trim())
    .filter(Boolean);

function testOf(c: CriterionDraft): CriteriaTest {
  switch (c.op) {
    case "CONTAINS_KEYWORD":
      return { op: c.op, keywords: splitList(c.text) };
    case "IN_LIST":
      return { op: c.op, values: splitList(c.text) };
    case "PREFIX_IN":
      return { op: c.op, prefixes: splitList(c.text) };
    case "EQUALS":
    case "GT":
    case "LT":
      return { op: c.op, value: c.text.trim() };
    case "BETWEEN":
      return { op: c.op, min: c.min.trim(), max: c.max.trim() };
    case "HAS_VALUE":
    case "IS_EMPTY":
      return { op: c.op };
  }
}

// --- Expressions ------------------------------------------------------------

// Unaccented forms too: many users type without Vietnamese accents.
const AND = ["VÀ", "VA", "AND"];
const OR = ["HOẶC", "HOAC", "OR"];
const NOT = ["KHÔNG", "KHONG", "NOT"];

/** Parses `c1 VÀ (c2 HOẶC KHÔNG c3)`; VÀ binds tighter than HOẶC. */
export function parseExpression(text: string): { expr: CriteriaExpr } | { error: string } {
  const tokens = text.match(/[()]|[^\s()]+/g) ?? [];
  let at = 0;
  const peek = () => tokens[at]?.toUpperCase();
  const fail = (error: string): never => {
    throw new Error(error);
  };
  const flat = (op: "AND" | "OR", items: CriteriaExpr[]): CriteriaExpr =>
    items.length === 1 ? items[0] : { op, items: items.flatMap((i) => (i.op === op ? i.items : [i])) };
  const atom = (): CriteriaExpr => {
    const token = tokens[at];
    if (token === undefined) {
      return fail("Biểu thức chưa xong.");
    }
    at += 1;
    if (token === "(") {
      const inner = or();
      if (tokens[at] !== ")") {
        fail("Thiếu dấu đóng ngoặc “)”.");
      }
      at += 1;
      return inner;
    }
    if (!/^[a-z][a-z0-9_]*$/.test(token)) {
      return fail(`Không hiểu “${token}”: dùng mã tiêu chí (c1, c2…), VÀ, HOẶC, KHÔNG và dấu ngoặc.`);
    }
    return { op: "CRITERION", id: token };
  };
  const not = (): CriteriaExpr => {
    if (NOT.includes(peek() ?? "")) {
      at += 1;
      return { op: "NOT", item: not() };
    }
    return atom();
  };
  const and = (): CriteriaExpr => {
    const items = [not()];
    while (AND.includes(peek() ?? "")) {
      at += 1;
      items.push(not());
    }
    return flat("AND", items);
  };
  const or = (): CriteriaExpr => {
    const items = [and()];
    while (OR.includes(peek() ?? "")) {
      at += 1;
      items.push(and());
    }
    return flat("OR", items);
  };
  try {
    if (tokens.length === 0) {
      return { error: "Chưa nhập biểu thức." };
    }
    const expr = or();
    if (at < tokens.length) {
      fail(`Thừa “${tokens[at]}” ở cuối biểu thức.`);
    }
    return { expr };
  } catch (error) {
    return { error: (error as Error).message };
  }
}

/** The text of an expression, with only the brackets it needs. */
export function expressionText(expr: CriteriaExpr): string {
  const wrap = (child: CriteriaExpr, parent: "AND" | "OR" | "NOT") => {
    const text = expressionText(child);
    const needs = (child.op === "OR" && parent !== "OR") || (child.op === "AND" && parent === "NOT");
    return needs ? `(${text})` : text;
  };
  switch (expr.op) {
    case "CRITERION":
      return expr.id;
    case "AND":
      return expr.items.map((i) => wrap(i, "AND")).join(" VÀ ");
    case "OR":
      return expr.items.map((i) => wrap(i, "OR")).join(" HOẶC ");
    case "NOT":
      return `KHÔNG ${wrap(expr.item, "NOT")}`;
  }
}

function idsOf(expr: CriteriaExpr): string[] {
  switch (expr.op) {
    case "CRITERION":
      return [expr.id];
    case "AND":
    case "OR":
      return expr.items.flatMap(idsOf);
    case "NOT":
      return idsOf(expr.item);
  }
}

// --- Draft ↔ definition -----------------------------------------------------

/** The stored definition of a draft whose problems are all fixed. */
export function toCriteriaDefinition(
  draft: CriteriaDraft,
  columns: SchemaColumn[],
  groups: ColumnGroupDefinition[] = [],
): CriteriaSetDefinition {
  if (draft.prefixTable) {
    // WF-105: stored as the table; one row per record, no criteria of its own.
    const { INSUFFICIENT_DATA } = draft.severity;
    return {
      name: draft.name.trim(),
      grain: { kind: "ROW" },
      criteria: [],
      combination: toPrefixCombination(draft.prefixTable),
      severity: INSUFFICIENT_DATA ? { INSUFFICIENT_DATA } : {},
      message: draft.message.trim(),
      ...(draft.table === "ORDER" ? { table: "ORDER" as const } : {}),
    };
  }
  const parsed = draft.combination === "EXPRESSION" ? parseExpression(draft.expression) : null;
  const expr = parsed && "expr" in parsed ? parsed.expr : null;
  const { FULL_MATCH: first, ...others } = draft.severity;
  const exprOf = (text: string) => {
    const result = parseExpression(text);
    return "expr" in result ? result.expr : { op: "AND" as const, items: [] };
  };
  // WF-091: more than one rule → RULES; the first rule is the set's own expression.
  const combination: CriteriaSetDefinition["combination"] =
    expr && draft.rules.length > 0
      ? {
          kind: "RULES",
          rules: [
            { id: FIRST_RULE, name: draft.name.trim(), expr, message: draft.message.trim(), severity: first ?? "ERROR" },
            ...draft.rules.map((r) => ({
              id: r.id,
              name: r.name.trim(),
              expr: exprOf(r.expression),
              message: r.message.trim(),
              severity: (r.severity || "ERROR") as Severity,
            })),
          ],
        }
      : expr
        ? { kind: "EXPRESSION", expr }
        : { kind: "CLASSIFY" };
  return {
    name: draft.name.trim(),
    grain: draft.grain === "GROUP" ? { kind: "GROUP", key: draft.groupKey } : { kind: "ROW" },
    criteria: draft.criteria.map((c) => ({
      id: c.id.trim(),
      column: c.group ? "" : c.column,
      ...(c.group ? { group: c.group } : {}),
      test: testOf(c),
      ...(draft.grain === "GROUP" && needsQuantifier(c, columns, groups) ? { quantifier: c.quantifier } : {}),
      on_missing: c.onMissing,
    })),
    combination,
    severity: combination.kind === "RULES" ? others : draft.severity,
    message: draft.message.trim(),
    ...(draft.table === "ORDER" ? { table: "ORDER" as const } : {}),
  };
}

/** A draft from a stored version, to edit it into the next version. */
export function fromCriteriaDefinition(key: string, definition: CriteriaSetDefinition): CriteriaDraft {
  return {
    key,
    name: definition.name,
    grain: definition.grain.kind,
    groupKey: definition.grain.kind === "GROUP" ? definition.grain.key : [],
    criteria: definition.criteria.map((c) => {
      const t = c.test;
      const text =
        t.op === "CONTAINS_KEYWORD"
          ? t.keywords.join(", ")
          : t.op === "IN_LIST"
            ? t.values.join(", ")
            : t.op === "PREFIX_IN"
              ? t.prefixes.join(", ")
              : t.op === "EQUALS" || t.op === "GT" || t.op === "LT"
                ? t.value
                : "";
      return {
        id: c.id,
        column: c.column,
        group: c.group ?? "",
        op: t.op,
        text,
        min: t.op === "BETWEEN" ? t.min : "",
        max: t.op === "BETWEEN" ? t.max : "",
        quantifier: c.quantifier ?? "ANY_LINE",
        onMissing: c.on_missing,
      };
    }),
    ...fromCombination(definition),
    table: definition.table ?? "LINE",
    prefixTable: definition.combination.kind === "PREFIX_TABLE" ? fromPrefixCombination(definition.combination) : null,
  };
}

/** The combination part of a draft; a RULES set opens with its first rule as the set's own. */
function fromCombination(
  definition: CriteriaSetDefinition,
): Pick<CriteriaDraft, "combination" | "expression" | "severity" | "message" | "rules"> {
  const c = definition.combination;
  if (c.kind !== "RULES") {
    return {
      combination: c.kind === "PREFIX_TABLE" ? "EXPRESSION" : c.kind,
      expression: c.kind === "EXPRESSION" ? expressionText(c.expr) : "",
      severity: definition.severity,
      message: definition.message,
      rules: [],
    };
  }
  const [first, ...rest] = c.rules;
  return {
    combination: "EXPRESSION",
    expression: first ? expressionText(first.expr) : "",
    severity: first ? { ...definition.severity, FULL_MATCH: first.severity } : definition.severity,
    message: first?.message ?? definition.message,
    rules: rest.map((r) => ({
      id: r.id,
      name: r.name,
      expression: expressionText(r.expr),
      message: r.message,
      severity: r.severity,
    })),
  };
}

/** Wording a finding must not use (AGENTS.md §8); Rust refuses it too. */
const FORBIDDEN = ["gian lận", "chiếm dụng", "khai khống", "vi phạm pháp luật", "kế toán làm sai"];

/** What still blocks saving, in plain words (the full check runs in Rust). */
export function criteriaProblems(
  draft: CriteriaDraft,
  columns: SchemaColumn[],
  groups: ColumnGroupDefinition[] = [],
): string[] {
  const problems: string[] = [];
  if (!draft.name.trim()) {
    problems.push("Chưa đặt tên bộ tiêu chí.");
  }
  if (draft.prefixTable) {
    return [...problems, ...prefixTableProblems(draft.prefixTable, columns), ...messageProblems(draft.message, "")];
  }
  if (draft.grain === "GROUP" && draft.groupKey.length === 0) {
    problems.push("Chọn cột nhóm, ví dụ Mã hóa đơn.");
  }
  if (draft.criteria.length === 0) {
    problems.push("Chưa có tiêu chí nào.");
  }
  const ids = draft.criteria.map((c) => c.id.trim());
  if (ids.some((id) => !/^[a-z][a-z0-9_]{0,19}$/.test(id))) {
    problems.push("Mã tiêu chí gồm a–z, 0–9 và _, bắt đầu bằng chữ, tối đa 20 ký tự.");
  }
  if (new Set(ids).size !== ids.length) {
    problems.push("Có hai tiêu chí trùng mã.");
  }
  for (const c of draft.criteria) {
    if (c.group) {
      const group = findGroup(usableGroups(groups, columns), c.group);
      if (!group) {
        problems.push(`Tiêu chí ${c.id}: nhóm cột “${c.group}” không có trong bảng đang đọc.`);
      } else if (!GROUP_TESTS.some((t) => t.op === c.op)) {
        problems.push(`Tiêu chí ${c.id}: nhóm cột chỉ dùng “có giá trị” hoặc “để trống”.`);
      } else if (
        draft.grain === "GROUP" &&
        group.columns.some((k) => columns.find((col) => col.key === k)?.group_value) &&
        !wholeGroup(group, columns)
      ) {
        problems.push(`Tiêu chí ${c.id}: nhóm “${c.group}” trộn cột theo dòng và cột giá trị của nhóm.`);
      }
      continue;
    }
    const column = columns.find((col) => col.key === c.column);
    if (!column) {
      problems.push(`Tiêu chí ${c.id}: chọn cột.`);
      continue;
    }
    if (!testsFor(column.type).some((t) => t.op === c.op)) {
      problems.push(`Tiêu chí ${c.id}: phép thử không dùng được cho cột này.`);
      continue;
    }
    const operand = operandOf(c.op);
    const number = column.type === "MONEY" ? /^-?\d+$/ : /^-?\d+(\.\d+)?$/;
    if (operand === "list" && splitList(c.text).length === 0) {
      problems.push(`Tiêu chí ${c.id}: nhập ít nhất một giá trị.`);
    } else if (operand === "value" && !c.text.trim()) {
      problems.push(`Tiêu chí ${c.id}: nhập giá trị so.`);
    } else if (
      ((c.op === "GT" || c.op === "LT") && !number.test(c.text.trim())) ||
      (c.op === "BETWEEN" && !(number.test(c.min.trim()) && number.test(c.max.trim())))
    ) {
      problems.push(
        `Tiêu chí ${c.id}: ${column.type === "MONEY" ? "số tiền là số nguyên đồng, ví dụ 50000" : "số viết dạng 12.5"}.`,
      );
    }
  }
  const expressionProblem = (text: string, prefix: string) => {
    const parsed = parseExpression(text);
    if ("error" in parsed) {
      problems.push(prefix + parsed.error);
    } else {
      const unknown = idsOf(parsed.expr).filter((id) => !ids.includes(id));
      if (unknown.length > 0) {
        problems.push(`${prefix}Biểu thức dùng tiêu chí chưa có: ${[...new Set(unknown)].join(", ")}.`);
      }
    }
  };
  const messageProblem = (text: string, prefix: string) => problems.push(...messageProblems(text, prefix));
  if (draft.combination === "EXPRESSION") {
    expressionProblem(draft.expression, "");
  }
  messageProblem(draft.message, "");
  if (draft.combination === "EXPRESSION" && draft.rules.length > 0) {
    problems.push(...ruleProblems(draft));
    for (const rule of draft.rules) {
      expressionProblem(rule.expression, `Luật ${rule.id}: `);
      messageProblem(rule.message, `Luật ${rule.id}: `);
    }
  }
  return problems;
}

function messageProblems(text: string, prefix: string): string[] {
  const message = text.trim().toLowerCase();
  if (!message) {
    return [`${prefix}Chưa nhập câu thông báo.`];
  }
  return FORBIDDEN.some((word) => message.includes(word))
    ? [`${prefix}Câu thông báo cần trung tính, ví dụ “Chênh lệch cần kiểm tra”.`]
    : [];
}

/** WF-091: rule names, ids, count and severities (expressions and messages are checked above). */
function ruleProblems(draft: CriteriaDraft): string[] {
  const problems: string[] = [];
  if (draft.rules.length + 1 > MAX_RULES) {
    problems.push(`Tối đa ${MAX_RULES} luật.`);
  }
  const ruleIds = [FIRST_RULE, ...draft.rules.map((r) => r.id)];
  if (new Set(ruleIds).size !== ruleIds.length) {
    problems.push("Có hai luật trùng mã.");
  }
  if (!draft.severity.FULL_MATCH) {
    problems.push(`Luật ${FIRST_RULE}: chọn mức độ khi biểu thức đúng.`);
  }
  for (const rule of draft.rules) {
    if (!rule.name.trim()) {
      problems.push(`Luật ${rule.id}: chưa đặt tên.`);
    }
    if (!rule.severity) {
      problems.push(`Luật ${rule.id}: chọn mức độ.`);
    }
  }
  return problems;
}
