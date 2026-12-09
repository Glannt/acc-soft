import { columnName } from "../lib/reconcileSet";
import { MAX_PREFIX_CHARS, MAX_PREFIX_ROWS, amountColumns, newPrefixRow, staffColumns } from "../lib/staffPrefix";
import type { PrefixRowDraft, PrefixTableDraft } from "../lib/staffPrefix";
import type { SchemaColumn, Severity } from "../types";
import { Select } from "./Select";

const SEVERITY: { value: Severity; label: string }[] = [
  { value: "ERROR", label: "Lỗi" },
  { value: "WARNING", label: "Cảnh báo" },
  { value: "INFO", label: "Thông tin" },
];

/**
 * WF-105 (CR-008 §4.4): "Kiểm tra theo mã nhân viên" — the staff column and
 * a table of prefixes, each with the column that must be ≠ 0 and the one
 * that must be = 0. Edits the draft only; Rust validates and evaluates.
 */
export function StaffPrefixTable({
  table,
  columns,
  onChange,
}: {
  table: PrefixTableDraft;
  columns: SchemaColumn[];
  onChange: (table: PrefixTableDraft) => void;
}) {
  const amounts = amountColumns(columns);
  const setRow = (index: number, patch: Partial<PrefixRowDraft>) =>
    onChange({
      ...table,
      rows: table.rows.map((r, i) => (i === index ? { ...r, ...patch } : r)),
    });
  const amountSelect = (label: string, value: string, onPick: (key: string) => void) => (
    <Select aria-label={label} value={value} onChange={(event) => onPick(event.target.value)}>
      <option value="">Chọn cột</option>
      {amounts.map((c) => (
        <option key={c.key} value={c.key}>
          {columnName(c)}
        </option>
      ))}
    </Select>
  );
  return (
    <>
      <h4 className="reconcile-heading">Kiểm tra theo mã nhân viên</h4>
      <p className="finding-sub">
        Đơn có giá trị cột nhân viên bắt đầu bằng mẫu (không phân biệt hoa thường) cần có cột thứ nhất khác 0 và cột thứ
        hai bằng 0. Hai mẫu không được chồng nhau. Ô tiền không hợp lệ, hoặc ô “phải bằng 0” để trống → không đủ dữ
        liệu.
      </p>
      <label className="audit-field">
        <span className="aside-label">Cột nhân viên</span>
        <Select
          aria-label="Cột nhân viên"
          value={table.staffColumn}
          onChange={(event) => onChange({ ...table, staffColumn: event.target.value })}
        >
          <option value="">Chọn cột</option>
          {staffColumns(columns).map((c) => (
            <option key={c.key} value={c.key}>
              {columnName(c)}
            </option>
          ))}
        </Select>
      </label>
      {table.rows.map((row, index) => {
        const n = index + 1;
        return (
          <div key={index} className="reconcile-comparison criteria-row" data-testid="prefix-row">
            <label className="audit-field">
              <span className="aside-label">Mẫu (bắt đầu bằng)</span>
              <input
                type="text"
                aria-label={`Mẫu dòng ${n}`}
                value={row.prefix}
                maxLength={MAX_PREFIX_CHARS}
                placeholder="DT-"
                onChange={(event) => setRow(index, { prefix: event.target.value })}
              />
            </label>
            <label className="audit-field">
              <span className="aside-label">Cột phải khác 0</span>
              {amountSelect(`Cột phải khác 0 dòng ${n}`, row.nonZero, (nonZero) => setRow(index, { nonZero }))}
            </label>
            <label className="audit-field">
              <span className="aside-label">Cột phải bằng 0</span>
              {amountSelect(`Cột phải bằng 0 dòng ${n}`, row.zero, (zero) => setRow(index, { zero }))}
            </label>
            <label className="audit-field">
              <span className="aside-label">Mức độ</span>
              <Select
                aria-label={`Mức độ dòng ${n}`}
                value={row.severity}
                onChange={(event) =>
                  setRow(index, {
                    severity: event.target.value as Severity | "",
                  })
                }
              >
                <option value="">Chọn mức độ</option>
                {SEVERITY.map((s) => (
                  <option key={s.value} value={s.value}>
                    {s.label}
                  </option>
                ))}
              </Select>
            </label>
            <button
              type="button"
              className="link-button"
              aria-label={`Bỏ dòng mẫu ${n}`}
              onClick={() =>
                onChange({
                  ...table,
                  rows: table.rows.filter((_, i) => i !== index),
                })
              }
            >
              Bỏ
            </button>
          </div>
        );
      })}
      {table.rows.length < MAX_PREFIX_ROWS && (
        <button
          type="button"
          className="button button-secondary"
          onClick={() => onChange({ ...table, rows: [...table.rows, newPrefixRow()] })}
        >
          + Thêm dòng
        </button>
      )}
      <div className="reconcile-key-row">
        <label className="reconcile-check">
          <input
            type="checkbox"
            checked={table.reportUnmatched}
            onChange={(event) => onChange({ ...table, reportUnmatched: event.target.checked })}
          />
          Đơn không khớp mẫu nào → báo “Chưa xác định loại”
        </label>
        {table.reportUnmatched && (
          <label className="audit-field">
            <span className="aside-label">Mức độ</span>
            <Select
              aria-label="Mức độ Chưa xác định loại"
              value={table.unmatchedSeverity}
              onChange={(event) =>
                onChange({
                  ...table,
                  unmatchedSeverity: event.target.value as Severity,
                })
              }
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
