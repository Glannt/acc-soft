// WF-111 (CR-010 §5, §6): one test on one column — a criterion of "Theo luật"
// or a cell of "Theo bảng". Operators come from `list_operators` (the Rust
// enums); pure helpers, the Rust validator is the authority.

import type { ColumnType, CompareOp, CriteriaTest, OperatorInfo, SchemaColumn, TextMatchOp } from "../types";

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
  caseSensitive: boolean;
}

export const emptyCell = (op: CellOp = ""): CellDraft => ({
  op,
  text: "",
  min: "",
  max: "",
  right: "",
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
    return { op: "COMPARE", cmp, right: cell.right ? { column: cell.right } : { const: cell.text.trim() } };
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
      const right = "column" in test.right ? test.right.column : "";
      return test.cmp === "BETWEEN"
        ? { ...emptyCell(CMP + test.cmp), min: constOf(test.right), max: constOf(test.high) }
        : { ...emptyCell(CMP + test.cmp), text: constOf(test.right), right };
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
    case "value":
      if (cell.op.startsWith(CMP) && cell.right) {
        return columns.some((c) => c.key === cell.right) ? null : "chọn cột so sánh.";
      }
      if (type === "DATE_TIME") {
        return "ngày chỉ so với một cột ngày khác.";
      }
      if (!cell.text.trim()) {
        return "nhập giá trị so.";
      }
      return option.op === "EQUALS" || number.test(cell.text.trim()) ? null : numberHint;
    case "range":
      if (type === "DATE_TIME") {
        return "ngày chỉ so với một cột ngày khác.";
      }
      return number.test(cell.min.trim()) && number.test(cell.max.trim()) ? null : numberHint;
    default:
      return null;
  }
}
