// Issues found while reading sample files: blocking ones as errors, the rest
// (e.g. report rows left out, WF-087) as plain notes with their rows.

import { CircleAlert, Info } from "lucide-react";

import { rowsLabel } from "../lib/sourceRows";
import type { SourceRow, TableIssue } from "../types";

const MAX_ROWS = 10;

export function rowsText(rows: SourceRow[], files?: string[]): string {
  if (rows.length === 0) {
    return "";
  }
  const shown = rowsLabel(rows.slice(0, MAX_ROWS), files);
  return ` (dòng ${shown}${rows.length > MAX_ROWS ? "…" : ""})`;
}

interface TableIssuesProps {
  /** Each issue with the label of its file (short code or file name). */
  issues: (TableIssue & { file: string })[];
  /** Every file by its number in the rows, when there are several. */
  files?: string[];
}

export function TableIssues({ issues, files }: TableIssuesProps) {
  const errors = issues.filter((issue) => issue.blocking);
  const notes = issues.filter((issue) => !issue.blocking);
  return (
    <>
      {errors.length > 0 && (
        <ul className="mapping-errors">
          {errors.map((issue, index) => (
            <li key={index} className="issue-line">
              <CircleAlert size={14} aria-hidden className="issue-icon" />
              <span>
                <span className="sr-only">Lỗi chặn: </span>
                {issue.file}: {issue.message}
                {issue.values && `: ${issue.values.join(", ")}`}
                {rowsText(issue.rows, files)}
              </span>
            </li>
          ))}
        </ul>
      )}
      {notes.length > 0 && (
        <ul className="table-notes">
          {notes.map((issue, index) => (
            <li key={index} className="issue-line">
              <Info size={14} aria-hidden className="issue-icon" />
              <span>
                <span className="sr-only">Ghi chú: </span>
                {issue.file}: {issue.message}
                {issue.values && `: ${issue.values.join(", ")}`}
                {rowsText(issue.rows, files)}
              </span>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
