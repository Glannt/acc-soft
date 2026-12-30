import { rowsCell } from "../lib/audit";
import { formatNumber } from "../lib/format";

/** The head of the narrow "STT" column, shown as "#"; its cells are {@link RowNumber}. */
export function RowNumberHead() {
  return (
    <th scope="col" className="row-number" title="Số thứ tự">
      <span aria-hidden="true">#</span>
      <span className="sr-only">STT</span>
    </th>
  );
}

/** The place of a row in the list as filtered, counted from 1 across pages. */
export function RowNumber({ value }: { value: number }) {
  return <td className="row-number" data-wide={value > 999 || undefined}>{formatNumber(value)}</td>;
}

/** The "Dòng" cell of a result: its failing rows, which may wrap, or "Tất cả" on one line. */
export function BlamedRows({ record, rowsText }: { record: string | null; rowsText?: string }) {
  const rows = rowsCell(record, rowsText);
  return <td className={rows.includes(",") ? undefined : "nowrap"}>{rows}</td>;
}
