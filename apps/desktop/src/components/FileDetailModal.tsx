import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";

import { errorMessage, readSourceRows } from "../api";
import { formatNumber } from "../lib/format";
import { PAGE_SIZE, pageLabel, rowsLabel, sourceCellText } from "../lib/sourceRows";
import type { SchemaColumn, SourceRecord, SourceRows } from "../types";
import type { Mark } from "../lib/resultTable";
import { CopyCode } from "./CopyCode";
import { RowNumber, RowNumberHead } from "./RowNumber";
import { SearchBox } from "./SearchBox";
import { TableIssues } from "./TableIssues";
import { TablePager } from "./TablePager";
import { Select } from "./Select";
import { Field, FieldLabel } from "./ui/field";
import { Dialog, DialogTitle } from "./ui/dialog";
import { ModalBody, ModalCloseButton, ModalContent, ModalHeader } from "./Modal";
import { Tabs, TabsList, TabsTrigger } from "./ui/tabs";
import { useToast } from "../lib/toast";

interface FileDetailModalProps {
  path: string;
  /** The step's schema key and pinned version (null = newest). */
  schema: string;
  schemaVersion: number | null;
  stepLabel: string;
  onClose: () => void;
}

const PAGE_SIZES = [5, 10, 20, 50, 100];

/**
 * The rows of a picked file as the run step reads them (WF-097): through
 * the step's schema, a page at a time, the page size picked under the
 * table. Display only; nothing is stored and the workbook is not changed.
 */
export function SourceRowsView({ path, schema, schemaVersion }: { path: string; schema: string; schemaVersion: number | null }) {
  const [offset, setOffset] = useState(0);
  const [size, setSize] = useState(PAGE_SIZE);
  const sizeId = useId();
  const [page, setPage] = useState<SourceRows | null>(null);
  const [error, setError] = useState<string | null>(null);
  useToast(error, "error", "Không đọc được tệp");
  const [loading, setLoading] = useState(true);
  const [query, setQuery] = useState("");
  const [search, setSearch] = useState("");
  // CR-038 §3.4: the table shown; null = the file's first.
  const [table, setTable] = useState<string | null>(null);
  // Typing waits a moment before the file is read again.
  useEffect(() => {
    const timer = setTimeout(() => {
      setSearch(query.trim());
      setOffset(0);
    }, 300);
    return () => clearTimeout(timer);
  }, [query]);
  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    readSourceRows(path, schema, schemaVersion, offset, size, search || null, table)
      .then((next) => {
        if (!cancelled) {
          setPage(next);
          setError(null);
        }
      })
      .catch((cause) => {
        if (!cancelled) {
          setError(errorMessage(cause));
        }
      })
      .finally(() => {
        if (!cancelled) {
          setLoading(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [path, schema, schemaVersion, offset, size, search, table]);

  const issues = page?.issues ?? [];
  return (
    <>
      {!page && loading && <p className="muted">Đang đọc tệp…</p>}
      {page && (
        <>
          <p className="finding-sub">
            Trang “{page.sheet}” · đọc theo “{page.schemaName}” v{page.schemaVersion} · {formatNumber(page.total)} dòng
            đưa vào
            {page.filteredRows > 0 && ` · ${formatNumber(page.filteredRows)} dòng bị lọc`}
            {page.blankRows > 0 && ` · ${formatNumber(page.blankRows)} dòng trống`}
          </p>
          {issues.length > 0 && <TableIssues issues={issues.map((issue) => ({ ...issue, file: page.fileName }))} />}
          {page.tables && page.tables.length > 1 && (
            <Tabs
              value={table ?? page.tables[0].key}
              onValueChange={(key) => {
                setTable(key);
                setOffset(0);
              }}
              className="mb-3"
            >
              <TabsList aria-label="Bảng của tệp">
                {page.tables.map((t) => (
                  <TabsTrigger key={t.key} value={t.key}>
                    {t.name} · {formatNumber(t.records)}
                  </TabsTrigger>
                ))}
              </TabsList>
            </Tabs>
          )}
          <SearchBox
            className="mb-3"
            value={query}
            onChange={setQuery}
            label="Tìm trong các dòng của tệp"
            placeholder="Tìm mã, tên hàng, số tiền…"
          />
          {search && (
            <p className="finding-sub">
              {formatNumber(page.total)} dòng có “{search}”.
            </p>
          )}
          <RowsTable columns={page.columns} rows={page.rows} start={page.offset} caption={`Các dòng của tệp ${page.fileName}`} />
          <div className="table-pager">
            <span className="muted">{pageLabel(page.offset, page.rows.length, page.total)}</span>
            <Field orientation="horizontal" className="w-auto">
              <FieldLabel htmlFor={sizeId}>Số dòng</FieldLabel>
              <Select
                id={sizeId}
                className="w-auto"
                aria-label="Số dòng mỗi trang"
                value={String(size)}
                onChange={(event) => {
                  setSize(Number(event.target.value));
                  setOffset(0);
                }}
              >
                {PAGE_SIZES.map((n) => (
                  <option key={n} value={n}>
                    {n}
                  </option>
                ))}
              </Select>
            </Field>
            <TablePager
              page={Math.floor(offset / size)}
              pageCount={Math.ceil(page.total / size)}
              disabled={loading}
              onChange={(next) => setOffset(next * size)}
              label="Phân trang dòng của tệp"
            />
          </div>
        </>
      )}
    </>
  );
}

/** WF-097: the rows of a picked file in a dialog. */
export function FileDetailModal({ path, schema, schemaVersion, stepLabel, onClose }: FileDetailModalProps) {
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <ModalContent className="sm:max-w-[1180px]">
        <ModalHeader>
          <div>
            <p className="eyebrow">Chi tiết tệp · {stepLabel}</p>
            <DialogTitle asChild>
              <h3 className="mt-0.5 mb-0">{path.split(/[\/]/).pop()}</h3>
            </DialogTitle>
          </div>
          <ModalCloseButton label="Đóng" />
        </ModalHeader>
        <ModalBody>
          <SourceRowsView path={path} schema={schema} schemaVersion={schemaVersion} />
        </ModalBody>
      </ModalContent>
    </Dialog>
  );
}

/** A table of source rows by column, with the Excel row first (WF-097, CR-023). */
/** The source rows of a grouped record, the first ten then "…". */
const sourceRowsText = (record: SourceRecord, files?: string[]) => {
  const rows = record.group_rows?.length ? record.group_rows : [record.row];
  return `${rowsLabel(rows.slice(0, 10), files)}${rows.length > 10 ? `… (${rows.length} dòng)` : ""}`;
};

export function RowsTable({
  columns,
  rows,
  caption,
  start = 0,
  marks,
  files,
  onOpen,
}: {
  columns: SchemaColumn[];
  rows: SourceRecord[];
  caption: string;
  /** Rows on the pages before this one, for the row numbers. */
  start?: number;
  /** A check's result for each row, shown first. */
  marks?: (Mark | undefined)[];
  /** Every file by its number in the rows, when there are several. */
  files?: string[];
  /** Opens the card of a joined row (CR-044 §6). */
  onOpen?: (record: SourceRecord) => void;
}) {
  // CR-027: a grouped record names every source row of its group.
  const grouped = rows.some((record) => (record.group_rows?.length ?? 0) > 0);
  // The row column sticks right after the result column, as wide as it really is.
  // Set on the cells, not as a CSS variable on the table: Chromium does not
  // re-resolve an inherited variable in a sticky cell's `left` after a layout read.
  const markHead = useRef<HTMLTableCellElement>(null);
  const [rowLeft, setRowLeft] = useState(0);
  useLayoutEffect(() => {
    const head = markHead.current;
    if (!head) {
      return;
    }
    const number = head.previousElementSibling as HTMLElement;
    const set = () => setRowLeft(number.offsetWidth + head.offsetWidth);
    set();
    const watch = new ResizeObserver(set);
    watch.observe(head);
    return () => watch.disconnect();
  }, [marks]);
  const rowStyle = marks ? { left: rowLeft } : undefined;
  return (
    <div className="table-frame">
      <table>
        <caption className="sr-only">{caption}</caption>
        <thead>
          <tr>
            <RowNumberHead />
            {marks && (
              <th ref={markHead} scope="col" className="mark-col">
                Kết quả
              </th>
            )}
            <th scope="col" className={marks ? "sticky-col-2" : undefined} style={rowStyle}>
              {grouped ? "Dòng nguồn" : "Dòng"}
            </th>
            {columns.map((column) => (
              <th key={column.key} scope="col">
                {column.label ?? column.key}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((record, index) => (
            <tr key={index}>
              <RowNumber value={start + index + 1} />
              {marks && (
                <td className={marks[index] ? `mark-col result-cell result-${marks[index].tone}` : "mark-col"}>
                  {marks[index] ? `${marks[index].symbol} ${marks[index].label}` : "—"}
                </td>
              )}
              <td className={marks ? "sticky-col-2" : undefined} style={rowStyle}>
                {sourceRowsText(record, files)}
                {onOpen && (
                  <>
                    {" "}
                    <button type="button" className="link-button" onClick={() => onOpen(record)}>
                      Thẻ đơn
                    </button>
                  </>
                )}
              </td>
              {columns.map((column) => (
                <td key={column.key}>
                  {column.type === "CODE" ? (
                    <CopyCode value={sourceCellText(record.cells[column.key])} />
                  ) : (
                    sourceCellText(record.cells[column.key])
                  )}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
