import { optionOf, optionsFor } from "../lib/cells";
import type { CellDraft, OpOption } from "../lib/cells";
import { columnName } from "../lib/reconcileSet";
import type { ColumnType, SchemaColumn } from "../types";
import { Select } from "./Select";

const NUMERIC: ColumnType[] = ["MONEY", "QUANTITY", "PERCENT"];

const PLACEHOLDER: Record<string, string> = {
  STARTS_WITH: "DT-",
  ENDS_WITH: "-HN",
  MATCHES: "DT-??-*",
  CONTAINS_KEYWORD: "SALE",
  PREFIX_IN: "HD, CHHD",
};

const HINT: Record<string, string> = {
  MATCHES: "* = mọi chuỗi, ? = đúng một ký tự; gõ \\* \\? \\\\ để được ký tự thật.",
  CONTAINS_KEYWORD: "Cả từ, không phân biệt hoa thường.",
};

/**
 * WF-111 (CR-010 §5, §6.1): one test on one column — the operator (from
 * `list_operators`) and what it needs. Shared by "Theo luật" and "Theo bảng".
 * `label` ends every control's accessible name ("Phép Ghi nợ dòng 1").
 */
export function CellEditor({
  cell,
  type,
  columns,
  options,
  label,
  allowNone = false,
  disabled = false,
  onChange,
}: {
  cell: CellDraft;
  type: ColumnType | undefined;
  columns: SchemaColumn[];
  options: OpOption[];
  label: string;
  /** Table condition cells: "— không xét —". */
  allowNone?: boolean;
  disabled?: boolean;
  onChange: (cell: CellDraft) => void;
}) {
  const option = optionOf(cell.op, options);
  const set = (patch: Partial<CellDraft>) => onChange({ ...cell, ...patch });
  const compare = cell.op.startsWith("CMP_");
  // A number is compared with a number column, a date with a date column.
  const comparable = columns.filter((c) =>
    type === "DATE_TIME" ? c.type === "DATE_TIME" : NUMERIC.includes(c.type),
  );
  return (
    <>
      <label className="audit-field">
        <span className="aside-label">Phép</span>
        <Select
          aria-label={`Phép ${label}`}
          value={cell.op}
          disabled={disabled}
          onChange={(event) => set({ op: event.target.value, right: "" })}
        >
          {allowNone && <option value="">— không xét —</option>}
          {optionsFor(type, options, cell.op).map((o) => (
            <option key={o.op} value={o.op}>
              {o.label}
            </option>
          ))}
        </Select>
      </label>
      {option?.operand === "list" && (
        <label className="audit-field criteria-operand" title={HINT[cell.op] ?? "Cách nhau bằng dấu phẩy."}>
          <span className="aside-label">Các giá trị</span>
          <input
            type="text"
            aria-label={`Giá trị ${label}`}
            value={cell.text}
            maxLength={2000}
            placeholder={PLACEHOLDER[cell.op] ?? ""}
            onChange={(event) => set({ text: event.target.value })}
          />
        </label>
      )}
      {option?.operand === "value" && compare && (
        <label className="audit-field">
          <span className="aside-label">So với</span>
          <Select aria-label={`So với ${label}`} value={cell.right} onChange={(event) => set({ right: event.target.value })}>
            <option value="">Số nhập tay</option>
            {comparable.map((c) => (
              <option key={c.key} value={c.key}>
                Cột {columnName(c)}
              </option>
            ))}
          </Select>
        </label>
      )}
      {option?.operand === "value" && !cell.right && (
        <label className="audit-field">
          <span className="aside-label">Giá trị</span>
          <input
            type="text"
            aria-label={`Giá trị ${label}`}
            value={cell.text}
            maxLength={40}
            placeholder={type === "MONEY" ? "0" : ""}
            onChange={(event) => set({ text: event.target.value })}
          />
        </label>
      )}
      {option?.operand === "range" && (
        <>
          <label className="audit-field">
            <span className="aside-label">Từ</span>
            <input type="text" aria-label={`Từ ${label}`} value={cell.min} onChange={(event) => set({ min: event.target.value })} />
          </label>
          <label className="audit-field">
            <span className="aside-label">Đến</span>
            <input type="text" aria-label={`Đến ${label}`} value={cell.max} onChange={(event) => set({ max: event.target.value })} />
          </label>
        </>
      )}
      {option?.caseOption && (
        <label className="reconcile-check">
          <input
            type="checkbox"
            aria-label={`Phân biệt hoa thường ${label}`}
            checked={cell.caseSensitive}
            onChange={(event) => set({ caseSensitive: event.target.checked })}
          />
          Phân biệt hoa thường
        </label>
      )}
    </>
  );
}
