import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

import { errorMessage, readSourceRows } from "../api";
import { formatNumber } from "../lib/format";
import { PAGE_SIZE, pageLabel, sourceCellText } from "../lib/sourceRows";
import type { SourceRows } from "../types";
import { TableIssues } from "./TableIssues";

interface FileDetailModalProps {
  path: string;
  /** The step's schema key and pinned version (null = newest). */
  schema: string;
  schemaVersion: number | null;
  stepLabel: string;
  onClose: () => void;
}

/**
 * The rows of a picked file as the run step will read them (WF-097):
 * read through the step's schema, a page at a time. Display only; nothing
 * is stored and the workbook is not changed.
 */
export function FileDetailModal({ path, schema, schemaVersion, stepLabel, onClose }: FileDetailModalProps) {
  const [offset, setOffset] = useState(0);
  const [page, setPage] = useState<SourceRows | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const close = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    close.current?.focus();
  }, []);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    readSourceRows(path, schema, schemaVersion, offset, PAGE_SIZE)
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
  }, [path, schema, schemaVersion, offset]);

  const issues = page?.issues ?? [];
  return createPortal(
    <div className="wf-modal-layer is-page">
      <div
        className="wf-modal wf-modal-wide"
        role="dialog"
        aria-modal="true"
        aria-labelledby="file-detail-title"
        onKeyDown={(event) => {
          event.stopPropagation();
          if (event.key === "Escape") {
            event.preventDefault();
            onClose();
          }
        }}
      >
        <header className="wf-modal-head">
          <div>
            <p className="eyebrow">Chi tiết tệp · {stepLabel}</p>
            <h3 id="file-detail-title">{page?.fileName ?? path.split(/[\\/]/).pop()}</h3>
          </div>
          <button ref={close} type="button" className="wf-close" aria-label="Đóng" onClick={onClose}>
            ×
          </button>
        </header>

        <div className="wf-modal-body">
          {error && (
            <div className="notice notice-error" role="alert">
              <span className="notice-kicker">Không đọc được tệp</span>
              <span className="notice-body">{error}</span>
            </div>
          )}
          {page && (
            <>
              <p className="finding-sub">
                Trang “{page.sheet}” · đọc theo “{page.schemaName}” v{page.schemaVersion} ·{" "}
                {formatNumber(page.total)} dòng đưa vào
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
            </>
          )}
        </div>

        <footer className="wf-modal-foot">
          <span className="muted">
            {page ? pageLabel(page.offset, page.rows.length, page.total) : loading ? "Đang đọc tệp…" : ""}
          </span>
          <button
            type="button"
            className="button button-secondary"
            disabled={loading || offset === 0}
            onClick={() => setOffset(Math.max(0, offset - PAGE_SIZE))}
          >
            Trang trước
          </button>
          <button
            type="button"
            className="button button-secondary"
            disabled={loading || !page || offset + PAGE_SIZE >= page.total}
            onClick={() => setOffset(offset + PAGE_SIZE)}
          >
            Trang sau
          </button>
        </footer>
      </div>
    </div>,
    document.body,
  );
}
