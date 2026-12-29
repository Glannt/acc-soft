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
  /** ×, ÷ or % on the first term's column. */
  factor?: Factor;
  caseSensitive: boolean;
  /** A stored comparison this editor cannot show: kept as it is until it is entered again. */
  raw?: CriteriaTest;
}

/** "× 2", "÷ cột B", "5 %": what a column of a term is multiplied or divided by. */
export interface Factor {
  op: "MUL" | "DIV" | "PCT";
  column: string;
  text: string;
}

/** CR-024: one term of a right side: a column, or a number when `column` is "". */
export interface CellTerm {
  negate: boolean;
  column: string;
  text: string;
  factor?: Factor;
}

/** Terms of a right side; 3 at most (the core allows 3 levels of arithmetic). */
export const MAX_CELL_TERMS = 3;

export const termsOf = (cell: CellDraft): CellTerm[] => [
  { negate: cell.negate, column: cell.right, text: cell.text, ...(cell.factor ? { factor: cell.factor } : {}) },
  ...cell.more,
];

/** Moves the decimal point `by` places; text only, so no digit is lost. */
function shifted(text: string, by: number): string {
  const [, sign, whole, fraction = ""] = /^(-?)(\d+)(?:\.(\d+))?$/.exec(text)!;
  const digits = (by < 0 ? "0".repeat(-by) : "") + whole + fraction + (by > 0 ? "0".repeat(by) : "");
  const at = digits.length - fraction.length - (by > 0 ? by : 0) + by;
  const [left, right] = [digits.slice(0, at).replace(/^0+(?=\d)/, ""), digits.slice(at).replace(/0+$/, "")];
  return sign + left + (right ? `.${right}` : "");
}

const DECIMAL = /^-?\d+(\.\d+)?$/;

/** "5%" in the box of a % column is 5. */
const plainNumber = (text: string) => text.trim().replace(/\s*%$/, "");

function side(t: CellTerm): Side {
  if (!t.column) {
    return { const: plainNumber(t.text) };
  }
  const column: Side = { column: t.column };
  if (!t.factor) {
    return column;
  }
  const { op, column: by, text } = t.factor;
  if (op === "PCT") {
    const number = plainNumber(text);
    return { op: "MUL", left: column, right: { const: DECIMAL.test(number) ? shifted(number, -2) : number } };
  }
  const right: Side = by ? { column: by } : { const: text.trim() };
  // The exact quotient: nothing is rounded.
  return op === "DIV" ? { op, left: column, right, rounding: { mode: "NONE" } } : { op, left: column, right };
}

/** "cột A", "− cột A + 500": the right side of a comparison, in words. */
export function rightText(cell: CellDraft, name: (key: string) => string): string {
  const term = (t: CellTerm) => {
    if (!t.column) {
      return t.text;
    }
    const column = `cột ${name(t.column)}`;
    if (!t.factor) {
      return column;
    }
    const by = t.factor.column ? `cột ${name(t.factor.column)}` : t.factor.text;
    return t.factor.op === "PCT" ? `${plainNumber(by)}% ${column}` : `${column} ${t.factor.op === "MUL" ? "×" : "÷"} ${by}`;
  };
  return termsOf(cell)
    .map((t, i) => `${t.negate ? "− " : i > 0 ? "+ " : ""}${term(t)}`)
    .join(" ");
}

const SYMBOL: Record<string, string> = {
  ADD: "+", SUB: "−", MUL: "×", DIV: "÷", EQ: "=", NE: "≠", GT: ">", GTE: "≥", LT: "<", LTE: "≤", SAME_DAY: "cùng ngày", OTHER_DAY: "khác ngày",
};

/** A comparison kept as stored, in words: "cột A × 20 = cột B". */
export function rawText(test: CriteriaTest, column: string, name: (key: string) => string): string {
  if (test.op !== "COMPARE") {
    return "";
  }
  const text = (o: Side, inner = true): string => {
    if ("column" in o) return `cột ${name(o.column)}`;
    if ("const" in o) return o.const;
    if (!o.right) return `|${text(o.left, false)}|`;
    const all = `${text(o.left)} ${SYMBOL[o.op] ?? o.op} ${text(o.right)}`;
    return inner ? `(${all})` : all;
  };
  const left = text(test.left ?? { column }, false);
  const right = text(test.right, false);
  return test.high ? `${left} từ ${right} đến ${text(test.high, false)}` : `${left} ${SYMBOL[test.cmp] ?? test.cmp} ${right}`;
}

const depth = (o: Side): number => ("op" in o ? 1 + Math.max(depth(o.left), o.right ? depth(o.right) : 0) : 0);
/** Levels of arithmetic the core allows on one side (`compare.rs`). */
const MAX_DEPTH = 3;

/** The terms as one expression: −a + b − c = ((0 − a) + b) − c. */
function rightOperand(cell: CellDraft): Side {
  const [first, ...rest] = termsOf(cell);
  const start: Side = first.negate ? { op: "SUB", left: { const: "0" }, right: side(first) } : side(first);
  return rest.reduce<Side>((acc, t) => ({ op: t.negate ? "SUB" : "ADD", left: acc, right: side(t) }), start);
}

/** Terms back from an expression of + and − only; `null` for anything else. */
function termsFrom(o: Side): CellTerm[] | null {
  const plain = (x: Side | undefined) =>
    x && "column" in x ? { column: x.column, text: "" } : x && "const" in x ? { column: "", text: x.const } : null;
  const leaf = (x: Side | undefined): CellTerm | null => {
    const alone = plain(x);
    if (alone) {
      return { negate: false, ...alone };
    }
    if (!x || !("op" in x) || (x.op !== "MUL" && x.op !== "DIV") || (x.rounding && x.rounding.mode !== "NONE")) {
      return null;
    }
    const [of, by] = [plain(x.left), plain(x.right)];
    if (!of?.column || !by) {
      return null;
    }
    // Below 1 it is shown as the percentage it is: 0.05 = 5 %.
    const percent = x.op === "MUL" && /^-?0\.\d+$/.test(by.text);
    return { negate: false, ...of, factor: percent ? { op: "PCT", column: "", text: shifted(by.text, 2) } : { op: x.op, ...by } };
  };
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
  if (cell.raw) {
    return cell.raw;
  }
  const { op } = cell;
  if (op.startsWith(CMP)) {
    const cmp = op.slice(CMP.length) as CompareOp;
    if (cmp === "BETWEEN") {
      return { op: "COMPARE", cmp, right: { const: plainNumber(cell.min) }, high: { const: plainNumber(cell.max) } };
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
      return { op, value: cell.text.trim() };
    case "GT":
    case "LT":
      return { op, value: plainNumber(cell.text) };
    case "BETWEEN":
      return { op, min: plainNumber(cell.min), max: plainNumber(cell.max) };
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
      const kept = { ...emptyCell(CMP + test.cmp), raw: test };
      if (test.left) {
        return kept;
      }
      if (test.cmp === "BETWEEN") {
        return "const" in test.right && test.high && "const" in test.high
          ? { ...emptyCell(CMP + test.cmp), min: test.right.const, max: test.high.const }
          : kept;
      }
      const terms = termsFrom(test.right);
      if (!terms || terms.length > MAX_CELL_TERMS) {
        return kept;
      }
      const [first, ...more] = terms;
      return {
        ...emptyCell(CMP + test.cmp),
        right: first.column,
        text: first.text,
        negate: first.negate,
        ...(first.factor ? { factor: first.factor } : {}),
        more,
      };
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
  if (!cell.op || cell.raw) {
    return null;
  }
  const option = optionOf(cell.op, options);
  if (!option || !type || !option.types.includes(type)) {
    return "phép thử không dùng được cho cột này.";
  }
  const number = type === "MONEY" ? /^-?\d+$/ : type === "PERCENT" ? /^-?\d+(\.\d+)?\s*%?$/ : DECIMAL;
  const numberHint =
    type === "MONEY"
      ? "số tiền là số nguyên đồng, ví dụ 50000. Muốn so với phần trăm của một cột: chọn cột đó ở Vế phải, rồi chọn %."
      : "số viết dạng 12.5.";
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
        if (!t.column || !t.factor) {
          continue;
        }
        if (type === "DATE_TIME") {
          return "ngày không nhân chia được.";
        }
        const { op, column: by, text } = t.factor;
        const value = op === "PCT" ? plainNumber(text) : text.trim();
        if (by ? !columns.some((c) => c.key === by) : !DECIMAL.test(value)) {
          return op === "PCT" ? "nhập số phần trăm, ví dụ 5 hoặc 7.5." : "nhập số để nhân hoặc chia, ví dụ 1.1.";
        }
        if (op === "DIV" && !by && Number(value) === 0) {
          return "không chia cho 0.";
        }
      }
      return cell.op.startsWith(CMP) && depth(rightOperand(cell)) > MAX_DEPTH ? "vế phải có quá nhiều phép tính, bỏ bớt một." : null;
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
