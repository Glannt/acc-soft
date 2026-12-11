import { useEffect, useState } from "react";

import { errorMessage, readSourceRows } from "../api";
import { formatNumber } from "../lib/format";
import { PAGE_SIZE, pageLabel, sourceCellText } from "../lib/sourceRows";
import type { SchemaColumn, SourceRecord, SourceRows } from "../types";
import { TableIssues } from "./TableIssues";
import { Pagination } from "./ui/pagination";
import { Select } from "./Select";
import { Dialog, DialogBody, DialogCloseButton, DialogContent, DialogHeader, DialogTitle } from "./ui/dialog";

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
  const [page, setPage] = useState<SourceRows | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    readSourceRows(path, schema, schemaVersion, offset, size)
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
  }, [path, schema, schemaVersion, offset, size]);

  const issues = page?.issues ?? [];
  return (
    <>
      {error && (
        <div className="notice notice-error" role="alert">
          <span className="notice-kicker">Không đọc được tệp</span>
          <span className="notice-body">{error}</span>
        </div>
      )}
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
          <RowsTable columns={page.columns} rows={page.rows} caption={`Các dòng của tệp ${page.fileName}`} />
          <div className="table-pager">
            <span className="muted">{pageLabel(page.offset, page.rows.length, page.total)}</span>
            <label className="table-pager-size">
              Số dòng
              <Select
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
            </label>
            <Pagination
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
      <DialogContent className="max-w-[1180px]">
        <DialogHeader>
          <div>
            <p className="eyebrow">Chi tiết tệp · {stepLabel}</p>
            <DialogTitle asChild>
              <h3 className="mt-0.5 mb-0">{path.split(/[\/]/).pop()}</h3>
            </DialogTitle>
          </div>
          <DialogCloseButton label="Đóng" />
        </DialogHeader>
        <DialogBody>
          <SourceRowsView path={path} schema={schema} schemaVersion={schemaVersion} />
        </DialogBody>
      </DialogContent>
    </Dialog>
  );
}

/** A table of source rows by column, with the Excel row first (WF-097, CR-023). */
/** The source rows of a grouped record, the first ten then "…". */
const sourceRowsText = (record: SourceRecord) => {
  const rows = record.group_rows?.length ? record.group_rows : [record.row];
  return `${rows.slice(0, 10).join(", ")}${rows.length > 10 ? `… (${rows.length} dòng)` : ""}`;
};

export function RowsTable({ columns, rows, caption }: { columns: SchemaColumn[]; rows: SourceRecord[]; caption: string }) {
  // CR-027: a grouped record names every source row of its group.
  const grouped = rows.some((record) => (record.group_rows?.length ?? 0) > 0);
  return (
    <div className="table-frame">
      <table>
        <caption className="sr-only">{caption}</caption>
        <thead>
          <tr>
            <th scope="col">{grouped ? "Dòng nguồn" : "Dòng"}</th>
            {columns.map((column) => (
              <th key={column.key} scope="col">
                {column.label ?? column.key}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((record) => (
            <tr key={record.row}>
              <td>{grouped ? sourceRowsText(record) : record.row}</td>
              {columns.map((column) => (
                <td key={column.key}>{sourceCellText(record.cells[column.key])}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
