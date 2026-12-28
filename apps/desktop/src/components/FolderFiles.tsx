import { formatDate, formatNumber } from "../lib/format";
import { stepCodeText } from "../lib/workflow";
import type { FileSummary } from "../types";

/** A folder being read before the run: `files` once done, `error` when it could not be. */
export interface FolderReading {
  total: number;
  done: number;
  files?: FileSummary[];
  error?: string;
}

/** CMB-002: the days and lines of each file of a picked folder, from the data, not the names. */
export function FolderFiles({ title, reading }: { title: string; reading: FolderReading }) {
  const { total, done, files, error } = reading;
  if (error) {
    return <p className="run-folder-files text-destructive">{error}</p>;
  }
  if (!files) {
    return (
      <p className="run-folder-files muted" role="status">
        Đang đọc {formatNumber(done)}/{formatNumber(total)} tệp…
      </p>
    );
  }
  const usable = files.filter((file) => !file.errorCode);
  const first = usable.flatMap((file) => file.firstDay ?? []).sort()[0];
  const last = usable.flatMap((file) => file.lastDay ?? []).sort().at(-1);
  const rows = usable.reduce((sum, file) => sum + file.rows, 0);
  const count = usable.length < files.length ? `${formatNumber(usable.length)}/${formatNumber(files.length)}` : formatNumber(files.length);
  return (
    <details className="run-folder-files">
      <summary>
        {count} tệp đọc được{first && last ? ` · ${formatDate(first)} – ${formatDate(last)}` : ""} · {formatNumber(rows)} dòng
      </summary>
      <div className="table-frame">
        <table aria-label={`Các tệp của ${title}`}>
          <thead>
            <tr>
              <th scope="col">Tệp</th>
              <th scope="col">Ngày đầu</th>
              <th scope="col">Ngày cuối</th>
              <th scope="col" className="numeric">
                Số dòng
              </th>
            </tr>
          </thead>
          <tbody>
            {files.map((file, index) => (
              <tr key={index}>
                <td>{file.fileName}</td>
                {file.errorCode ? (
                  <td colSpan={3}>Không đọc được: {stepCodeText(file.errorCode) ?? "tệp không khớp khai báo cột"}</td>
                ) : (
                  <>
                    <td className="nowrap">{file.firstDay ? formatDate(file.firstDay) : "—"}</td>
                    <td className="nowrap">{file.lastDay ? formatDate(file.lastDay) : "—"}</td>
                    <td className="numeric">
                      {formatNumber(file.rows)}
                      {file.undated > 0 && ` (${formatNumber(file.undated)} dòng không rõ ngày)`}
                    </td>
                  </>
                )}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </details>
  );
}
