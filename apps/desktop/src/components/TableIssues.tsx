// Issues found while reading sample files: blocking ones as errors, the rest
// (e.g. report rows left out, WF-087) as plain notes with their rows.

import type { TableIssue } from "../types";

const MAX_ROWS = 10;

export function rowsText(rows: number[]): string {
  if (rows.length === 0) {
    return "";
  }
  const shown = rows.slice(0, MAX_ROWS).join(", ");
  return ` (dòng ${shown}${rows.length > MAX_ROWS ? "…" : ""})`;
}

interface TableIssuesProps {
  /** Each issue with the label of its file (short code or file name). */
  issues: (TableIssue & { file: string })[];
}

export function TableIssues({ issues }: TableIssuesProps) {
  const errors = issues.filter((issue) => issue.blocking);
  const notes = issues.filter((issue) => !issue.blocking);
  return (
    <>
      {errors.length > 0 && (
        <ul className="mapping-errors">
          {errors.map((issue, index) => (
            <li key={index}>
              {issue.file}: {issue.message}
              {rowsText(issue.rows)}
            </li>
          ))}
        </ul>
      )}
      {notes.length > 0 && (
        <ul className="table-notes">
          {notes.map((issue, index) => (
            <li key={index}>
              {issue.file}: {issue.message}
              {rowsText(issue.rows)}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
