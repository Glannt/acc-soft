import { emptyCell } from "../lib/cells";
import type { CellDraft, OpOption } from "../lib/cells";
import {
  ARITH,
  MAX_ROUNDING_SCALE,
  MAX_TABLE_COLUMNS,
  MAX_TABLE_ROWS,
  columnLabel,
  columnType,
  emptyExpr,
  newTableColumn,
  newTableRow,
  numericColumns,
} from "../lib/decisionTable";
import type { ExprDraft, RoundingMode, TableColumnDraft, TableDraft, TableRowDraft } from "../lib/decisionTable";
import { columnName } from "../lib/reconcileSet";
import type { OnMissing, Quantifier, SchemaColumn, Severity } from "../types";
import { CellEditor } from "./CellEditor";
import { Select } from "./Select";

const SEVERITY: { value: Severity; label: string }[] = [
  { value: "ERROR", label: "Lỗi" },
  { value: "WARNING", label: "Cảnh báo" },
  { value: "INFO", label: "Thông tin" },
];

const ROUNDING: { value: RoundingMode; label: string }[] = [
  { value: "NONE", label: "Không làm tròn" },
  { value: "DOWN", label: "Làm tròn xuống" },
  { value: "UP", label: "Làm tròn lên" },
];

/**
 * WF-111 (CR-010 §4.1): "Theo bảng" — a key column choosing the row, condition
 * columns (a column or `cột ± × ÷ cột|số`), rows by priority. Edits the draft
 * only; Rust validates, compiles and evaluates (WF-110).
 */
export function DecisionTableEditor({
  table,
  columns,
  options,
  groupGrain,
  warnings,
  onChange,
}: {
  table: TableDraft;
  columns: SchemaColumn[];
  options: OpOption[];
  /** "Theo nhóm": a line column then needs "có dòng nào / mọi dòng". */
  groupGrain: boolean;
  /** CR-010 §5.4: from Rust; saving is still allowed. */
  warnings: string[];
  onChange: (table: TableDraft) => void;
}) {
  const numbers = numericColumns(columns);
  const keyType = columns.find((c) => c.key === table.keyColumn)?.type;
  const setColumn = (index: number, patch: Partial<TableColumnDraft>) =>
    onChange({ ...table, columns: table.columns.map((c, i) => (i === index ? { ...c, ...patch } : c)) });
  const setExpr = (index: number, patch: Partial<ExprDraft>) => {
    const expr = table.columns[index].expr;
    if (expr) {
      setColumn(index, { expr: { ...expr, ...patch } });
    }
  };
  const setRow = (index: number, patch: Partial<TableRowDraft>) =>
    onChange({ ...table, rows: table.rows.map((r, i) => (i === index ? { ...r, ...patch } : r)) });
  const setCell = (index: number, columnId: string, cell: CellDraft) =>
    setRow(index, { cells: { ...table.rows[index].cells, [columnId]: cell } });

  return (
    <>
      <h4 className="reconcile-heading">Bảng kiểm tra</h4>
      <p className="finding-sub">
        Mỗi bản ghi lấy dòng đầu tiên (ưu tiên nhỏ nhất) khớp cột chính, rồi kiểm các ô điều kiện của dòng đó: mọi ô
        đúng → Đạt; có ô sai → Không đạt; còn lại → Không đủ dữ liệu.
      </p>
      <label className="audit-field">
        <span className="aside-label">Cột chính</span>
        <Select
          aria-label="Cột chính"
          value={table.keyColumn}
          onChange={(event) => onChange({ ...table, keyColumn: event.target.value })}
        >
          <option value="">Chọn cột</option>
          {columns.map((c) => (
            <option key={c.key} value={c.key}>
              {columnName(c)}
            </option>
          ))}
        </Select>
      </label>

      <h4 className="reconcile-heading">Cột điều kiện</h4>
      {table.columns.map((column, index) => {
        const n = index + 1;
        const expr = column.expr;
        const line = groupGrain && !expr && !columns.find((c) => c.key === column.column)?.group_value;
        return (
          <div key={column.id} className="reconcile-comparison criteria-row" data-testid="table-column">
            <label className="audit-field">
              <span className="aside-label">Loại</span>
              <Select
                aria-label={`Loại cột điều kiện ${n}`}
                value={expr ? "EXPR" : "COLUMN"}
                onChange={(event) =>
                  setColumn(index, event.target.value === "EXPR" ? { expr: emptyExpr(), column: "" } : { expr: null })
                }
              >
                <option value="COLUMN">Cột của tệp</option>
                <option value="EXPR">Biểu thức số</option>
              </Select>
            </label>
            {!expr && (
              <label className="audit-field">
                <span className="aside-label">Cột</span>
                <Select
                  aria-label={`Cột điều kiện ${n}`}
                  value={column.column}
                  onChange={(event) => setColumn(index, { column: event.target.value })}
                >
                  <option value="">Chọn cột</option>
                  {columns.map((c) => (
                    <option key={c.key} value={c.key}>
                      {columnName(c)}
                    </option>
                  ))}
                </Select>
              </label>
            )}
            {expr && (
              <>
                <label className="audit-field">
                  <span className="aside-label">Cột</span>
                  <Select
                    aria-label={`Vế trái cột điều kiện ${n}`}
                    value={expr.left}
                    onChange={(event) => setExpr(index, { left: event.target.value })}
                  >
                    <option value="">Chọn cột</option>
                    {numbers.map((c) => (
                      <option key={c.key} value={c.key}>
                        {columnName(c)}
                      </option>
                    ))}
                  </Select>
                </label>
                <label className="audit-field criteria-id">
                  <span className="aside-label">Phép tính</span>
                  <Select
                    aria-label={`Phép tính cột điều kiện ${n}`}
                    value={expr.op}
                    onChange={(event) => setExpr(index, { op: event.target.value as ExprDraft["op"] })}
                  >
                    {ARITH.map((a) => (
                      <option key={a.op} value={a.op}>
                        {a.symbol}
                      </option>
                    ))}
                  </Select>
                </label>
                <label className="audit-field">
                  <span className="aside-label">Vế phải</span>
                  <Select
                    aria-label={`Vế phải cột điều kiện ${n}`}
                    value={expr.right}
                    onChange={(event) => setExpr(index, { right: event.target.value })}
                  >
                    <option value="">Số nhập tay</option>
                    {numbers.map((c) => (
                      <option key={c.key} value={c.key}>
                        {columnName(c)}
                      </option>
                    ))}
                  </Select>
                </label>
                {!expr.right && (
                  <label className="audit-field criteria-id">
                    <span className="aside-label">Số</span>
                    <input
                      type="text"
                      aria-label={`Số vế phải cột điều kiện ${n}`}
                      value={expr.number}
                      maxLength={30}
                      onChange={(event) => setExpr(index, { number: event.target.value })}
                    />
                  </label>
                )}
                {expr.op === "DIV" && (
                  <>
                    <label className="audit-field">
                      <span className="aside-label">Kết quả chia</span>
                      <Select
                        aria-label={`Làm tròn cột điều kiện ${n}`}
                        value={expr.rounding}
                        onChange={(event) => setExpr(index, { rounding: event.target.value as RoundingMode })}
                      >
                        {ROUNDING.map((r) => (
                          <option key={r.value} value={r.value}>
                            {r.label}
                          </option>
                        ))}
                      </Select>
                    </label>
                    {expr.rounding !== "NONE" && (
                      <label className="audit-field">
                        <span className="aside-label">đến</span>
                        <Select
                          aria-label={`Làm tròn đến cột điều kiện ${n}`}
                          value={String(expr.scale)}
                          onChange={(event) => setExpr(index, { scale: Number(event.target.value) })}
                        >
                          {Array.from({ length: MAX_ROUNDING_SCALE + 1 }, (_, s) => (
                            <option key={s} value={String(s)}>
                              {s === 0 ? "số nguyên" : `${s} chữ số lẻ`}
                            </option>
                          ))}
                        </Select>
                      </label>
                    )}
                  </>
                )}
              </>
            )}
            <label className="audit-field">
              <span className="aside-label">Ô trống</span>
              <Select
                aria-label={`Ô trống cột điều kiện ${n}`}
                value={column.onMissing}
                onChange={(event) => setColumn(index, { onMissing: event.target.value as OnMissing | "" })}
              >
                <option value="">theo phép (≠ 0, có giá trị: sai)</option>
                <option value="UNKNOWN">chưa biết</option>
                <option value="FALSE">tính là sai</option>
                <option value="TRUE">tính là đúng</option>
              </Select>
            </label>
            {line && (
              <label className="audit-field">
                <span className="aside-label">Trong nhóm</span>
                <Select
                  aria-label={`Trong nhóm cột điều kiện ${n}`}
                  value={column.quantifier}
                  onChange={(event) => setColumn(index, { quantifier: event.target.value as Quantifier })}
                >
                  <option value="ANY_LINE">có dòng nào</option>
                  <option value="ALL_LINES">mọi dòng</option>
                </Select>
              </label>
            )}
            <button
              type="button"
              className="link-button"
              aria-label={`Bỏ cột điều kiện ${n}`}
              onClick={() => onChange({ ...table, columns: table.columns.filter((_, i) => i !== index) })}
            >
              Bỏ
            </button>
          </div>
        );
      })}
      {table.columns.length < MAX_TABLE_COLUMNS && (
        <button
          type="button"
          className="button button-secondary"
          onClick={() => onChange({ ...table, columns: [...table.columns, newTableColumn(table)] })}
        >
          + Thêm cột điều kiện
        </button>
      )}

      <h4 className="reconcile-heading">Dòng (xét theo ưu tiên tăng dần)</h4>
      {table.rows.map((row, index) => {
        const n = index + 1;
        return (
          <div key={row.id} className="reconcile-comparison criteria-row" data-testid="table-row">
            <label className="audit-field criteria-id">
              <span className="aside-label">Ưu tiên</span>
              <input
                type="text"
                inputMode="numeric"
                aria-label={`Ưu tiên dòng ${n}`}
                value={row.priority}
                maxLength={3}
                onChange={(event) => setRow(index, { priority: event.target.value })}
              />
            </label>
            <label className="audit-field">
              <span className="aside-label">Tên trường hợp</span>
              <input
                type="text"
                aria-label={`Tên dòng ${n}`}
                value={row.name}
                maxLength={80}
                placeholder="Đơn ghi nợ"
                onChange={(event) => setRow(index, { name: event.target.value })}
              />
            </label>
            <label className="audit-field">
              <span className="aside-label">Mức độ</span>
              <Select
                aria-label={`Mức độ dòng ${n}`}
                value={row.severity}
                onChange={(event) => setRow(index, { severity: event.target.value as Severity | "" })}
              >
                <option value="">Chọn mức độ</option>
                {SEVERITY.map((s) => (
                  <option key={s.value} value={s.value}>
                    {s.label}
                  </option>
                ))}
              </Select>
            </label>
            <span className="table-cell-group">
              <span className="aside-label">Cột chính</span>
              <CellEditor
              cell={row.key}
              type={keyType}
              columns={columns}
              options={options}
              label={`cột chính dòng ${n}`}
              disabled={!keyType}
              onChange={(key) => setRow(index, { key })}
            />
            </span>
            {table.columns.map((column, ci) => (
              <span key={column.id} className="table-cell-group" data-testid="table-cell">
                <span className="aside-label">{columnLabel(column, columns)}</span>
                <CellEditor
                  cell={row.cells[column.id] ?? emptyCell()}
                  type={columnType(column, columns)}
                  columns={columns}
                  // An expression is a number: comparisons only.
                  options={column.expr ? options.filter((o) => o.op.startsWith("CMP_")) : options}
                  label={`cột điều kiện ${ci + 1} dòng ${n}`}
                  allowNone
                  onChange={(cell) => setCell(index, column.id, cell)}
                />
              </span>
            ))}
            <label className="audit-field criteria-operand">
              <span className="aside-label">Câu kết quả khi không đạt (trung tính)</span>
              <input
                type="text"
                aria-label={`Câu kết quả dòng ${n}`}
                value={row.message}
                maxLength={300}
                onChange={(event) => setRow(index, { message: event.target.value })}
              />
            </label>
            <button
              type="button"
              className="link-button"
              aria-label={`Bỏ dòng ${n}`}
              onClick={() => onChange({ ...table, rows: table.rows.filter((_, i) => i !== index) })}
            >
              Bỏ
            </button>
          </div>
        );
      })}
      {table.rows.length < MAX_TABLE_ROWS && (
        <button
          type="button"
          className="button button-secondary"
          onClick={() => onChange({ ...table, rows: [...table.rows, newTableRow(table)] })}
        >
          + Thêm dòng
        </button>
      )}
      {warnings.length > 0 && (
        <div className="notice" role="status" data-testid="table-warnings">
          <span className="notice-kicker">Cảnh báo (vẫn lưu được)</span>
          <ul className="mapping-errors">
            {warnings.map((w) => (
              <li key={w}>{w}</li>
            ))}
          </ul>
        </div>
      )}
      <div className="reconcile-key-row">
        <label className="reconcile-check">
          <input
            type="checkbox"
            checked={table.reportUnmatched}
            onChange={(event) => onChange({ ...table, reportUnmatched: event.target.checked })}
          />
          Bản ghi không khớp dòng nào → báo “Chưa xác định loại”
        </label>
        {table.reportUnmatched && (
          <label className="audit-field">
            <span className="aside-label">Mức độ</span>
            <Select
              aria-label="Mức độ Chưa xác định loại"
              value={table.unmatchedSeverity}
              onChange={(event) => onChange({ ...table, unmatchedSeverity: event.target.value as Severity })}
            >
              {SEVERITY.map((s) => (
                <option key={s.value} value={s.value}>
                  {s.label}
                </option>
              ))}
            </Select>
          </label>
        )}
      </div>
    </>
  );
}
