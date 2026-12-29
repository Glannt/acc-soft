import { useId, type ReactNode } from "react";
import { MAX_CELL_TERMS, optionOf, optionsFor, splitList, termsOf } from "../lib/cells";
import type { CellDraft, CellTerm, Factor, OpOption } from "../lib/cells";
import { columnName } from "../lib/reconcileSet";
import type { CodeChoice } from "../lib/resultTable";
import type { ColumnType, SchemaColumn } from "../types";
import { Select } from "./Select";
import { Input } from "./ui/input";
import { Checkbox } from "./ui/checkbox";
import { Field, FieldGroup, FieldLabel, FieldTitle } from "./ui/field";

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
  left,
  allowNone = false,
  disabled = false,
  choices = null,
  onChange,
}: {
  cell: CellDraft;
  type: ColumnType | undefined;
  columns: SchemaColumn[];
  options: OpOption[];
  label: string;
  /** CR-024: the left side: the criterion's column picker. */
  left: ReactNode;
  /** Table condition cells: "— không xét —". */
  allowNone?: boolean;
  disabled?: boolean;
  /** The column's known codes in words: picked, never typed (owner 11/12/2026). */
  choices?: CodeChoice[] | null;
  onChange: (cell: CellDraft) => void;
}) {
  const id = useId();
  const picked = splitList(cell.text);
  const option = optionOf(cell.op, options);
  const set = (patch: Partial<CellDraft>) => onChange({ ...cell, ...patch });
  const compare = cell.op.startsWith("CMP_");
  // A number is compared with a number column, a date with a date column.
  const comparable = columns.filter((c) =>
    type === "DATE_TIME" ? c.type === "DATE_TIME" : NUMERIC.includes(c.type),
  );
  const numeric = type !== undefined && NUMERIC.includes(type);
  const terms = termsOf(cell);
  const setTerm = (i: number, patch: Partial<CellTerm>) => {
    const t = { ...terms[i], ...patch };
    set(i === 0 ? { negate: t.negate, right: t.column, text: t.text, factor: t.factor } : { more: cell.more.map((m, j) => (j === i - 1 ? t : m)) });
  };
  // CR-024: laid out like a reconcile comparison — Vế trái (the column), Phép in the middle, Vế phải.
  return (
    <div className="reconcile-equation criteria-equation">
      <Field className="reconcile-terms gap-1.5 [&>*]:w-auto">
        <FieldTitle>Vế trái</FieldTitle>
        {left}
      </Field>
      <Field className="criteria-op gap-1.5">
        <FieldLabel htmlFor={`${id}-op`}>Phép</FieldLabel>
        <Select
          id={`${id}-op`}
          aria-label={`Phép ${label}`}
          value={cell.op}
          disabled={disabled}
          onChange={(event) => set({ op: event.target.value, right: "", negate: false, factor: undefined, more: [] })}
        >
          {allowNone && <option value="">— không xét —</option>}
          {optionsFor(type, options, cell.op).map((o) => (
            <option key={o.op} value={o.op}>
              {o.label}
            </option>
          ))}
        </Select>
      </Field>
      <Field className="reconcile-terms gap-1.5 [&>*]:w-auto">
        <FieldTitle>Vế phải</FieldTitle>
        {(!option || option.operand === "none") && <span className="finding-sub">Không cần giá trị.</span>}
        {option?.operand === "list" && choices && cell.op === "IN_LIST" && (
          <FieldGroup data-slot="checkbox-group" className="gap-1">
            {choices.map((choice, index) => (
              <Field key={choice.value} orientation="horizontal">
                <Checkbox
                  id={`${id}-choice-${index}`}
                  checked={picked.includes(choice.value)}
                  onCheckedChange={(checked) =>
                    set({
                      text: choices
                        .map((c) => c.value)
                        .filter((v) => (v === choice.value ? checked === true : picked.includes(v)))
                        .join(", "),
                    })
                  }
                />
                <FieldLabel htmlFor={`${id}-choice-${index}`}>{choice.label}</FieldLabel>
              </Field>
            ))}
          </FieldGroup>
        )}
        {option?.operand === "list" && !(choices && cell.op === "IN_LIST") && (
          <Input
            type="text"
            aria-label={`Giá trị ${label}`}
            title={HINT[cell.op] ?? "Cách nhau bằng dấu phẩy."}
            value={cell.text}
            maxLength={2000}
            placeholder={PLACEHOLDER[cell.op] ?? "Các giá trị, cách nhau bằng dấu phẩy"}
            onChange={(event) => set({ text: event.target.value })}
          />
        )}
        {option?.operand === "value" &&
          compare &&
          terms.map((t, i) => (
            <span key={i} className="reconcile-term">
              {numeric && (
                <Select
                  className="w-16 shrink-0"
                  aria-label={`Dấu ${i + 1} ${label}`}
                  value={t.negate ? "-" : "+"}
                  onChange={(event) => setTerm(i, { negate: event.target.value === "-" })}
                >
                  <option value="+">+</option>
                  <option value="-">−</option>
                </Select>
              )}
              <Select
                className="reconcile-term-column"
                aria-label={i === 0 ? `So với ${label}` : `Vế phải ${i + 1} ${label}`}
                value={t.column}
                onChange={(event) => setTerm(i, { column: event.target.value, ...(event.target.value ? {} : { factor: undefined }) })}
              >
                <option value="">Số nhập tay</option>
                {comparable.map((c) => (
                  <option key={c.key} value={c.key}>
                    Cột {columnName(c)}
                  </option>
                ))}
              </Select>
              {!t.column && (
                <Input
                  type="text"
                  className="w-28"
                  aria-label={i === 0 ? `Giá trị ${label}` : `Giá trị ${i + 1} ${label}`}
                  value={t.text}
                  maxLength={40}
                  placeholder="0"
                  onChange={(event) => setTerm(i, { text: event.target.value })}
                />
              )}
              {t.column && numeric && (
                <FactorFields
                  factor={t.factor}
                  columns={comparable}
                  label={i === 0 ? label : `${i + 1} ${label}`}
                  onChange={(factor) => setTerm(i, { factor })}
                />
              )}
              {i > 0 && (
                <button
                  type="button"
                  className="link-button is-danger"
                  aria-label={`Bỏ vế phải ${i + 1} ${label}`}
                  onClick={() => set({ more: cell.more.filter((_, j) => j !== i - 1) })}
                >
                  Bỏ
                </button>
              )}
            </span>
          ))}
        {option?.operand === "value" && compare && numeric && terms.length < MAX_CELL_TERMS && (
          <button
            type="button"
            className="link-button self-start"
            onClick={() => set({ more: [...cell.more, { negate: false, column: "", text: "" }] })}
          >
            + cột hoặc số
          </button>
        )}
        {option?.operand === "value" && !compare && choices && cell.op === "EQUALS" && (
          <Select aria-label={`Giá trị ${label}`} value={cell.text} onChange={(event) => set({ text: event.target.value })}>
            <option value="">Chọn</option>
            {choices.map((c) => (
              <option key={c.value} value={c.value}>
                {c.label}
              </option>
            ))}
          </Select>
        )}
        {option?.operand === "value" && !compare && !(choices && cell.op === "EQUALS") && (
          <Input
            type="text"
            aria-label={`Giá trị ${label}`}
            value={cell.text}
            maxLength={40}
            onChange={(event) => set({ text: event.target.value })}
          />
        )}
        {option?.operand === "range" && (
          <span className="reconcile-term">
            <Input type="text" className="w-28" aria-label={`Từ ${label}`} placeholder="Từ" value={cell.min} onChange={(event) => set({ min: event.target.value })} />
            <span aria-hidden="true">–</span>
            <Input type="text" className="w-28" aria-label={`Đến ${label}`} placeholder="Đến" value={cell.max} onChange={(event) => set({ max: event.target.value })} />
          </span>
        )}
        {option?.caseOption && (
          <Field orientation="horizontal">
            <Checkbox
              id={`${id}-case`}
              aria-label={`Phân biệt hoa thường ${label}`}
              checked={cell.caseSensitive}
              onCheckedChange={(checked) => set({ caseSensitive: checked === true })}
            />
            <FieldLabel htmlFor={`${id}-case`}>Phân biệt hoa thường</FieldLabel>
          </Field>
        )}
      </Field>
    </div>
  );
}

/** ×, ÷ or % on the column of a term: "Tổng tiền hàng" "%" "5" = 5% of it. */
function FactorFields({
  factor,
  columns,
  label,
  onChange,
}: {
  factor: Factor | undefined;
  columns: SchemaColumn[];
  label: string;
  onChange: (factor: Factor | undefined) => void;
}) {
  return (
    <>
      <Select
        className="w-32 shrink-0"
        aria-label={`Nhân, chia, phần trăm ${label}`}
        value={factor?.op ?? ""}
        onChange={(event) => {
          const op = event.target.value as Factor["op"] | "";
          onChange(op ? { op, column: op === "PCT" ? "" : (factor?.column ?? ""), text: factor?.text ?? "" } : undefined);
        }}
      >
        <option value="">cả cột</option>
        <option value="PCT">% của cột</option>
        <option value="MUL">× nhân</option>
        <option value="DIV">÷ chia</option>
      </Select>
      {factor && factor.op !== "PCT" && (
        <Select className="min-w-0 flex-1" aria-label={`Nhân hoặc chia với ${label}`} value={factor.column} onChange={(event) => onChange({ ...factor, column: event.target.value })}>
          <option value="">Số nhập tay</option>
          {columns.map((c) => (
            <option key={c.key} value={c.key}>
              Cột {columnName(c)}
            </option>
          ))}
        </Select>
      )}
      {factor && !factor.column && (
        <Input
          type="text"
          className="w-20"
          aria-label={`${factor.op === "PCT" ? "Số phần trăm" : "Số nhân hoặc chia"} ${label}`}
          value={factor.text}
          maxLength={20}
          placeholder={factor.op === "PCT" ? "5" : "1.1"}
          onChange={(event) => onChange({ ...factor, text: event.target.value })}
        />
      )}
    </>
  );
}
