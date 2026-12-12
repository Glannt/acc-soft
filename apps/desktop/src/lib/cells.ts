// WF-111 (CR-010 §5, §6): one test on one column — a criterion of "Theo luật"
// or a cell of "Theo bảng". Operators come from `list_operators` (the Rust
// enums); pure helpers, the Rust validator is the authority.

import type { ColumnType, CompareOp, CriteriaTest, OperatorInfo, Operand as Side, SchemaColumn, TextMatchOp } from "../types";

export type Operand = "none" | "list" | "value" | "range";

/**
 * Picker value of a test: a catalog code for text and presence tests,
 * `CMP_<code>` for comparisons; older tests keep their own op (`GT`,
 * `EQUALS`, `PREFIX_IN`…) so a set opened from an older version saves as it was.
 */
export type CellOp = string;

export interface CellDraft {
  /** "" = "— không xét —" (table condition cells only). */
  op: CellOp;
  /** Values separated by commas, or the number compared with. */
  text: string;
  min: string;
  max: string;
  /** Comparisons: "" = the number in `text`; else the column compared with. */
  right: string;
  /** CR-024: the first term of the right side is subtracted ("− cột"). */
  negate: boolean;
  /** CR-024: further terms of the right side, each + or −, like a reconcile comparison. */
  more: CellTerm[];
  caseSensitive: boolean;
}

/** CR-024: one term of a right side: a column, or a number when `column` is "". */
export interface CellTerm {
  negate: boolean;
  column: string;
  text: string;
}

/** Terms of a right side; 3 at most (the core allows 3 levels of arithmetic). */
export const MAX_CELL_TERMS = 3;

export const termsOf = (cell: CellDraft): CellTerm[] => [
  { negate: cell.negate, column: cell.right, text: cell.text },
  ...cell.more,
];

const side = (t: CellTerm): Side => (t.column ? { column: t.column } : { const: t.text.trim() });

/** "cột A", "− cột A + 500": the right side of a comparison, in words. */
export function rightText(cell: CellDraft, name: (key: string) => string): string {
  return termsOf(cell)
    .map((t, i) => `${t.negate ? "− " : i > 0 ? "+ " : ""}${t.column ? `cột ${name(t.column)}` : t.text}`)
    .join(" ");
}

/** The terms as one expression: −a + b − c = ((0 − a) + b) − c. */
function rightOperand(cell: CellDraft): Side {
  const [first, ...rest] = termsOf(cell);
  const start: Side = first.negate ? { op: "SUB", left: { const: "0" }, right: side(first) } : side(first);
  return rest.reduce<Side>((acc, t) => ({ op: t.negate ? "SUB" : "ADD", left: acc, right: side(t) }), start);
}

/** Terms back from an expression of + and − only; `null` for anything else. */
function termsFrom(o: Side): CellTerm[] | null {
  const leaf = (x: Side | undefined): CellTerm | null =>
    x && "column" in x ? { negate: false, column: x.column, text: "" } : x && "const" in x ? { negate: false, column: "", text: x.const } : null;
  const simple = leaf(o);
  if (simple) {
    return [simple];
  }
  if (!("op" in o) || (o.op !== "ADD" && o.op !== "SUB")) {
    return null;
  }
  const right = leaf(o.right);
  if (!right) {
    return null;
  }
  // "0 − a" is a first term with a minus sign.
  if (o.op === "SUB" && "const" in o.left && o.left.const === "0") {
    return [{ ...right, negate: true }];
  }
  const left = termsFrom(o.left);
  return left ? [...left, { ...right, negate: o.op === "SUB" }] : null;
}

export const emptyCell = (op: CellOp = ""): CellDraft => ({
  op,
  text: "",
  min: "",
  max: "",
  right: "",
  negate: false,
  more: [],
  caseSensitive: false,
});

export interface OpOption {
  op: CellOp;
  label: string;
  types: ColumnType[];
  operand: Operand;
  /** Text tests with a "Phân biệt hoa thường" option. */
  caseOption: boolean;
}

const CMP = "CMP_";
const CASE_OPS: TextMatchOp[] = ["TEXT_EQ", "TEXT_NE", "STARTS_WITH", "ENDS_WITH", "CONTAINS", "NOT_CONTAINS", "MATCHES"];
const NUMERIC: ColumnType[] = ["MONEY", "QUANTITY", "PERCENT"];

/** Tests of older versions, shown only on a criterion that already uses one. */
const LEGACY: OpOption[] = [
  { op: "EQUALS", label: "bằng", types: ["TEXT", "CODE"], operand: "value", caseOption: false },
  { op: "PREFIX_IN", label: "bắt đầu bằng (cũ)", types: ["CODE"], operand: "list", caseOption: false },
  { op: "GT", label: "lớn hơn", types: NUMERIC, operand: "value", caseOption: false },
  { op: "LT", label: "nhỏ hơn", types: NUMERIC, operand: "value", caseOption: false },
  { op: "BETWEEN", label: "trong khoảng (gồm hai đầu)", types: NUMERIC, operand: "range", caseOption: false },
];

/** The tests of the catalog, in its order; arithmetic builds expressions instead. */
export function opOptions(catalog: OperatorInfo[]): OpOption[] {
  return catalog
    .filter((o) => o.family !== "ARITHMETIC")
    .map((o) => {
      const compare = o.family === "COMPARISON";
      return {
        op: compare ? CMP + o.code : o.code,
        label: o.symbol === o.name || !compare ? o.name : `${o.symbol} ${o.name}`,
        types: o.types,
        operand: o.family === "PRESENCE" ? "none" : compare ? (o.operands === 2 ? "range" : "value") : "list",
        caseOption: CASE_OPS.includes(o.code as TextMatchOp),
      };
    });
}

/** The options for a column type; the current op stays offered even if older. */
export function optionsFor(type: ColumnType | undefined, options: OpOption[], current = ""): OpOption[] {
  const offered = type ? options.filter((o) => o.types.includes(type)) : [];
  const legacy = LEGACY.find((o) => o.op === current);
  return legacy && !offered.some((o) => o.op === current) ? [...offered, legacy] : offered;
}

export const optionOf = (op: CellOp, options: OpOption[]) =>
  options.find((o) => o.op === op) ?? LEGACY.find((o) => o.op === op);

export const splitList = (text: string) =>
  text
    .split(/[,\n]/)
    .map((item) => item.trim())
    .filter(Boolean);

/** The stored test of a cell; `op` must not be "". */
export function cellTest(cell: CellDraft): CriteriaTest {
  const { op } = cell;
  if (op.startsWith(CMP)) {
    const cmp = op.slice(CMP.length) as CompareOp;
    if (cmp === "BETWEEN") {
      return { op: "COMPARE", cmp, right: { const: cell.min.trim() }, high: { const: cell.max.trim() } };
    }
    return { op: "COMPARE", cmp, right: rightOperand(cell) };
  }
  if (CASE_OPS.includes(op as TextMatchOp)) {
    return {
      op: op as TextMatchOp,
      values: splitList(cell.text),
      ...(cell.caseSensitive ? { case_sensitive: true } : {}),
    };
  }
  switch (op) {
    case "CONTAINS_KEYWORD":
      return { op, keywords: splitList(cell.text) };
    case "IN_LIST":
      return { op, values: splitList(cell.text) };
    case "PREFIX_IN":
      return { op, prefixes: splitList(cell.text) };
    case "EQUALS":
    case "GT":
    case "LT":
      return { op, value: cell.text.trim() };
    case "BETWEEN":
      return { op, min: cell.min.trim(), max: cell.max.trim() };
    case "IS_EMPTY":
      return { op };
    default:
      return { op: "HAS_VALUE" };
  }
}

/** A cell from a stored test. */
export function cellOf(test: CriteriaTest): CellDraft {
  switch (test.op) {
    case "COMPARE": {
      // shortcut: a side that is an expression opens as an empty number; the UI never writes one.
      const constOf = (o: unknown) => (o && typeof o === "object" && "const" in o ? String(o.const) : "");
      if (test.cmp === "BETWEEN") {
        return { ...emptyCell(CMP + test.cmp), min: constOf(test.right), max: constOf(test.high) };
      }
      // shortcut: a side with × or ÷ (never written by this UI) opens as an empty number.
      const [first, ...more] = termsFrom(test.right) ?? [{ negate: false, column: "", text: "" }];
      return { ...emptyCell(CMP + test.cmp), right: first.column, text: first.text, negate: first.negate, more };
    }
    case "CONTAINS_KEYWORD":
      return { ...emptyCell(test.op), text: test.keywords.join(", ") };
    case "IN_LIST":
      return { ...emptyCell(test.op), text: test.values.join(", ") };
    case "PREFIX_IN":
      return { ...emptyCell(test.op), text: test.prefixes.join(", ") };
    case "EQUALS":
    case "GT":
    case "LT":
      return { ...emptyCell(test.op), text: test.value };
    case "BETWEEN":
      return { ...emptyCell(test.op), min: test.min, max: test.max };
    case "HAS_VALUE":
    case "IS_EMPTY":
      return emptyCell(test.op);
    default:
      return { ...emptyCell(test.op), text: test.values.join(", "), caseSensitive: !!test.case_sensitive };
  }
}

/** What still blocks saving a cell on a column of `type`, or `null`. */
export function cellProblem(
  cell: CellDraft,
  type: ColumnType | undefined,
  columns: SchemaColumn[],
  options: OpOption[],
): string | null {
  if (!cell.op) {
    return null;
  }
  const option = optionOf(cell.op, options);
  if (!option || !type || !option.types.includes(type)) {
    return "phép thử không dùng được cho cột này.";
  }
  const number = type === "MONEY" ? /^-?\d+$/ : /^-?\d+(\.\d+)?$/;
  const numberHint = type === "MONEY" ? "số tiền là số nguyên đồng, ví dụ 50000." : "số viết dạng 12.5.";
  switch (option.operand) {
    case "list":
      return splitList(cell.text).length === 0 ? "nhập ít nhất một giá trị." : null;
    case "value": {
      const sideProblem = (column: string, text: string) => {
        if (cell.op.startsWith(CMP) && column) {
          return columns.some((c) => c.key === column) ? null : "chọn cột so sánh.";
        }
        if (type === "DATE_TIME") {
          return "ngày chỉ so với một cột ngày khác.";
        }
        if (!text.trim()) {
          return "nhập giá trị so.";
        }
        return option.op === "EQUALS" || number.test(text.trim()) ? null : numberHint;
      };
      const terms = termsOf(cell);
      if ((terms.length > 1 || cell.negate) && type === "DATE_TIME") {
        return "ngày không cộng trừ được.";
      }
      for (const t of terms) {
        const problem = sideProblem(t.column, t.text);
        if (problem) {
          return problem;
        }
      }
      return null;
    }
    case "range":
      if (type === "DATE_TIME") {
        return "ngày chỉ so với một cột ngày khác.";
      }
      return number.test(cell.min.trim()) && number.test(cell.max.trim()) ? null : numberHint;
    default:
      return null;
  }
}
