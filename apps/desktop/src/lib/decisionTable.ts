// WF-111 (CR-010 §4.1): "Theo bảng" — a criteria set written as a decision
// table. Pure helpers; Rust validates, compiles and evaluates (WF-110).

import { cellOf, cellProblem, cellTest, emptyCell } from "./cells";
import { columnName } from "./reconcileSet";
import type { CellDraft, OpOption } from "./cells";
import type {
  ArithOp,
  ColumnType,
  CriteriaSetDefinition,
  OnMissing,
  Operand,
  Quantifier,
  SchemaColumn,
  Severity,
  TableColumn,
  TableRow,
} from "../types";

/** Same limits as Rust (`criteria/decision_table.rs`). */
export const MAX_TABLE_COLUMNS = 10;
export const MAX_TABLE_ROWS = 50;
export const MAX_PRIORITY = 999;
const MAX_NAME_CHARS = 80;
export const MAX_ROUNDING_SCALE = 6;

/** CR-010 §8: the default finding text of a row (neutral, AGENTS.md §8). */
export const DEFAULT_ROW_MESSAGE = "Không khớp theo quy tắc đã cấu hình — cần kiểm tra";

export type RoundingMode = "NONE" | "DOWN" | "UP";

/** One arithmetic step: `left op right` (column, or a number on the right). */
export interface ExprDraft {
  left: string;
  op: Exclude<ArithOp, "ABS">;
  /** "" = the number in `number`. */
  right: string;
  number: string;
  rounding: RoundingMode;
  scale: number;
}

export interface TableColumnDraft {
  id: string;
  /** The column read; "" when `expr` is set. */
  column: string;
  expr: ExprDraft | null;
  /** "" = the test's default (CR-010 §5.3). */
  onMissing: OnMissing | "";
  quantifier: Quantifier;
}

export interface TableRowDraft {
  id: string;
  /** Text while typing; 1–999 when saved. */
  priority: string;
  name: string;
  key: CellDraft;
  /** By column id; op "" = not checked. */
  cells: Record<string, CellDraft>;
  message: string;
  severity: Severity | "";
}

export interface TableDraft {
  keyColumn: string;
  columns: TableColumnDraft[];
  rows: TableRowDraft[];
  reportUnmatched: boolean;
  /** CR-008 §4.4: "Chưa xác định loại" is Thông tin by default, editable. */
  unmatchedSeverity: Severity;
}

type TableCombination = Extract<CriteriaSetDefinition["combination"], { kind: "DECISION_TABLE" }>;

export const ARITH: { op: ExprDraft["op"]; symbol: string }[] = [
  { op: "ADD", symbol: "+" },
  { op: "SUB", symbol: "−" },
  { op: "MUL", symbol: "×" },
  { op: "DIV", symbol: "÷" },
];

export const emptyTable = (): TableDraft => ({
  keyColumn: "",
  columns: [],
  rows: [],
  reportUnmatched: true,
  unmatchedSeverity: "INFO",
});

const freeId = (prefix: string, taken: string[]) => {
  let n = taken.length + 1;
  while (taken.includes(`${prefix}${n}`)) {
    n += 1;
  }
  return `${prefix}${n}`;
};

export const newTableColumn = (table: TableDraft): TableColumnDraft => ({
  id: freeId("c", table.columns.map((c) => c.id)),
  column: "",
  expr: null,
  onMissing: "",
  quantifier: "ANY_LINE",
});

export const emptyExpr = (): ExprDraft => ({ left: "", op: "ADD", right: "", number: "", rounding: "NONE", scale: 0 });

/** A new row, priority 10 above the highest (10, 20, 30…: room to insert). */
export function newTableRow(table: TableDraft): TableRowDraft {
  const highest = Math.max(0, ...table.rows.map((r) => Number(r.priority)).filter(Number.isInteger));
  return {
    id: freeId("r", table.rows.map((r) => r.id)),
    priority: String(Math.min(MAX_PRIORITY, Math.floor(highest / 10) * 10 + 10)),
    name: "",
    key: emptyCell("STARTS_WITH"),
    cells: {},
    message: DEFAULT_ROW_MESSAGE,
    severity: "",
  };
}

function exprOperand(e: ExprDraft): Operand {
  return {
    op: e.op,
    left: { column: e.left },
    right: e.right ? { column: e.right } : { const: e.number.trim() },
    ...(e.op === "DIV"
      ? { rounding: e.rounding === "NONE" ? { mode: "NONE" as const } : { mode: e.rounding, scale: e.scale } }
      : {}),
  };
}

function exprDraft(o: Operand): ExprDraft | null {
  // shortcut: only `column op column|number` opens; Rust takes deeper trees the UI never writes.
  if (!("op" in o) || o.op === "ABS" || !("column" in o.left) || !o.right) {
    return null;
  }
  const r = o.right;
  return {
    left: o.left.column,
    op: o.op,
    right: "column" in r ? r.column : "",
    number: "const" in r ? r.const : "",
    rounding: o.rounding?.mode ?? "NONE",
    scale: o.rounding && "scale" in o.rounding ? o.rounding.scale : 0,
  };
}

export function toTableCombination(table: TableDraft, groupGrain: boolean, columns: SchemaColumn[]): TableCombination {
  const wholeGroup = (key: string) => !!columns.find((c) => c.key === key)?.group_value;
  return {
    kind: "DECISION_TABLE",
    key_column: table.keyColumn,
    columns: table.columns.map((c): TableColumn => ({
      id: c.id,
      column: c.expr ? "" : c.column,
      ...(c.expr ? { expr: exprOperand(c.expr) } : {}),
      ...(c.onMissing ? { on_missing: c.onMissing } : {}),
      ...(groupGrain && !c.expr && !wholeGroup(c.column) ? { quantifier: c.quantifier } : {}),
    })),
    rows: table.rows.map((r): TableRow => ({
      id: r.id,
      priority: Number(r.priority),
      name: r.name.trim(),
      key: cellTest(r.key),
      cells: Object.fromEntries(
        table.columns.filter((c) => r.cells[c.id]?.op).map((c) => [c.id, cellTest(r.cells[c.id])]),
      ),
      message: r.message.trim(),
      severity: (r.severity || "WARNING") as Severity,
    })),
    unmatched: { report: table.reportUnmatched, severity: table.unmatchedSeverity },
  };
}

export function fromTableCombination(c: TableCombination): TableDraft {
  return {
    keyColumn: c.key_column,
    columns: c.columns.map((col) => ({
      id: col.id,
      column: col.column,
      expr: col.expr ? (exprDraft(col.expr) ?? emptyExpr()) : null,
      onMissing: col.on_missing ?? "",
      quantifier: col.quantifier ?? "ANY_LINE",
    })),
    rows: c.rows.map((r) => ({
      id: r.id,
      priority: String(r.priority),
      name: r.name,
      key: cellOf(r.key),
      cells: Object.fromEntries(Object.entries(r.cells).map(([id, test]) => [id, cellOf(test)])),
      message: r.message,
      severity: r.severity,
    })),
    reportUnmatched: c.unmatched.report,
    unmatchedSeverity: c.unmatched.severity,
  };
}

const NUMERIC: ColumnType[] = ["MONEY", "QUANTITY", "PERCENT"];
export const numericColumns = (columns: SchemaColumn[]) => columns.filter((c) => NUMERIC.includes(c.type));

/** The type a condition column's cells compare: its column's, or the expression's left column. */
export function columnType(column: TableColumnDraft, columns: SchemaColumn[]): ColumnType | undefined {
  return columns.find((c) => c.key === (column.expr ? column.expr.left : column.column))?.type;
}

/** What still blocks saving the table, in plain words (Rust checks again). */
export function tableProblems(
  table: TableDraft,
  columns: SchemaColumn[],
  options: OpOption[],
  messageProblems: (text: string, prefix: string) => string[],
): string[] {
  const problems: string[] = [];
  const keyType = columns.find((c) => c.key === table.keyColumn)?.type;
  if (!keyType) {
    problems.push("Chọn cột chính.");
  }
  if (table.columns.length === 0 || table.columns.length > MAX_TABLE_COLUMNS) {
    problems.push(`Cần 1–${MAX_TABLE_COLUMNS} cột điều kiện.`);
  }
  const numbers = numericColumns(columns);
  table.columns.forEach((c, index) => {
    const at = `Cột điều kiện ${index + 1}: `;
    if (!c.expr) {
      if (!columns.some((col) => col.key === c.column)) {
        problems.push(`${at}chọn cột.`);
      }
      return;
    }
    const e = c.expr;
    const number = /^-?\d+(\.\d+)?$/;
    if (!numbers.some((col) => col.key === e.left)) {
      problems.push(`${at}chọn cột số bên trái phép tính.`);
    }
    if (e.right ? !numbers.some((col) => col.key === e.right) : !number.test(e.number.trim())) {
      problems.push(`${at}vế phải là cột số hoặc số viết dạng 12.5.`);
    }
  });
  if (table.rows.length === 0 || table.rows.length > MAX_TABLE_ROWS) {
    problems.push(`Cần 1–${MAX_TABLE_ROWS} dòng.`);
  }
  const priorities = new Map<number, number>();
  table.rows.forEach((row, index) => {
    const at = `Dòng ${index + 1}: `;
    const priority = Number(row.priority.trim());
    if (!/^\d+$/.test(row.priority.trim()) || priority < 1 || priority > MAX_PRIORITY) {
      problems.push(`${at}ưu tiên là số 1–${MAX_PRIORITY}.`);
    } else if (priorities.has(priority)) {
      problems.push(`${at}ưu tiên ${priority} trùng với dòng ${(priorities.get(priority) ?? 0) + 1}.`);
    } else {
      priorities.set(priority, index);
    }
    const name = row.name.trim();
    if (!name || [...name].length > MAX_NAME_CHARS) {
      problems.push(`${at}tên cần 1–${MAX_NAME_CHARS} ký tự.`);
    }
    if (!row.key.op) {
      problems.push(`${at}chọn phép cho cột chính.`);
    } else {
      const keyProblem = cellProblem(row.key, keyType, columns, options);
      if (keyProblem && keyType) {
        problems.push(`${at}cột chính: ${keyProblem}`);
      }
    }
    table.columns.forEach((c, ci) => {
      const cell = row.cells[c.id];
      // A broken expression is reported once, above, not again per cell.
      if (!cell?.op || (c.expr && !numbers.some((n) => n.key === c.expr?.left))) {
        return;
      }
      // An expression column is a number: only comparisons (Rust: DECISION_TABLE_CELL_INVALID).
      if (c.expr && !cell.op.startsWith("CMP_")) {
        problems.push(`${at}cột điều kiện ${ci + 1} là biểu thức, chỉ dùng phép so sánh.`);
        return;
      }
      const type = columnType(c, columns);
      const problem = type ? cellProblem(cell, type, columns, options) : null;
      if (problem) {
        problems.push(`${at}cột điều kiện ${ci + 1}: ${problem}`);
      }
    });
    if (!row.severity) {
      problems.push(`${at}chọn mức độ.`);
    }
    problems.push(...messageProblems(row.message, at));
  });
  return problems;
}

/** The label of a condition column: its column, or its expression. */
export function columnLabel(column: TableColumnDraft, columns: SchemaColumn[]): string {
  const name = (key: string) => {
    const c = columns.find((col) => col.key === key);
    return c ? columnName(c) : key || "?";
  };
  if (!column.expr) {
    return name(column.column);
  }
  const e = column.expr;
  const symbol = ARITH.find((a) => a.op === e.op)?.symbol ?? "?";
  return `${name(e.left)} ${symbol} ${e.right ? name(e.right) : e.number || "?"}`;
}

