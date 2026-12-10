import { useEffect, useState } from "react";

import { errorMessage, readSourceRows } from "../api";
import { formatNumber } from "../lib/format";
import { PAGE_SIZE, pageLabel, sourceCellText } from "../lib/sourceRows";
import type { SourceRows } from "../types";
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
          <div className="table-frame">
            <table>
              <caption className="sr-only">Các dòng của tệp {page.fileName}</caption>
              <thead>
                <tr>
                  <th scope="col">Dòng</th>
                  {page.columns.map((column) => (
                    <th key={column.key} scope="col">
                      {column.label ?? column.key}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {page.rows.map((record) => (
                  <tr key={record.row}>
                    <td>{record.row}</td>
                    {page.columns.map((column) => (
                      <td key={column.key}>{sourceCellText(record.cells[column.key])}</td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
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
