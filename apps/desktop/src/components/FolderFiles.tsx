import { useId } from "react";

import { formatDate, formatNumber } from "../lib/format";
import { pickedFiles } from "../lib/skippedFiles";
import type { FolderPick } from "../lib/skippedFiles";
import { stepCodeText } from "../lib/workflow";
import type { FileSummary, ScannedFile } from "../types";
import { Checkbox } from "./ui/checkbox";
import { Field, FieldLabel } from "./ui/field";
import { Input } from "./ui/input";

/** A folder being read before the run: `files` once done, `error` when it could not be. */
export interface FolderReading {
  total: number;
  done: number;
  files?: FileSummary[];
  error?: string;
}

/** CMB-003: which files of a "Lấy cả thư mục" folder are read. */
export interface FilesChoice {
  /** The folder's files, in the order they were read. */
  files: ScannedFile[];
  pick: FolderPick;
  disabled: boolean;
  onChange: (pick: FolderPick) => void;
}

/** CMB-002: the days and lines of each file of a picked folder, from the data, not the names. */
export function FolderFiles({ title, reading, choice }: { title: string; reading: FolderReading; choice?: FilesChoice }) {
  const id = useId();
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
  const read = choice && new Set(pickedFiles(choice.files, choice.pick).read.map((file) => file.path));
  const isRead = (index: number) => !read || read.has(choice!.files[index]!.path);
  const usable = files.filter((file, index) => !file.errorCode && isRead(index));
  const off = choice?.pick.off ?? [];
  const first = usable.flatMap((file) => file.firstDay ?? []).sort()[0];
  const last = usable.flatMap((file) => file.lastDay ?? []).sort().at(-1);
  const rows = usable.reduce((sum, file) => sum + file.rows, 0);
  const count = usable.length < files.length ? `${formatNumber(usable.length)}/${formatNumber(files.length)}` : formatNumber(files.length);
  return (
    <details className="run-folder-files" open={choice ? true : undefined}>
      <summary>
        {count} tệp đọc được{first && last ? ` · ${formatDate(first)} – ${formatDate(last)}` : ""} · {formatNumber(rows)} dòng
      </summary>
      {choice && (
        <Field className="my-2 max-w-[320px]">
          <FieldLabel htmlFor={`${id}-name`}>Chỉ đọc tệp có tên chứa</FieldLabel>
          <Input
            id={`${id}-name`}
            value={choice.pick.name ?? ""}
            placeholder="Để trống: mọi tệp"
            disabled={choice.disabled}
            onChange={(event) => choice.onChange({ ...choice.pick, name: event.target.value })}
          />
        </Field>
      )}
      <div className="table-frame">
        <table aria-label={`Các tệp của ${title}`}>
          <thead>
            <tr>
              {choice && <th scope="col">Đọc</th>}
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
              <tr key={index} className={isRead(index) ? undefined : "muted"}>
                {choice && (
                  <td>
                    <Checkbox
                      aria-label={`Đọc ${file.fileName}`}
                      checked={isRead(index)}
                      // Left out by its name: the text above decides.
                      disabled={choice.disabled || (!isRead(index) && !off.includes(choice.files[index]!.path))}
                      onCheckedChange={(on) => {
                        const path = choice.files[index]!.path;
                        choice.onChange({ ...choice.pick, off: on === true ? off.filter((p) => p !== path) : [...off, path] });
                      }}
                    />
                  </td>
                )}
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
