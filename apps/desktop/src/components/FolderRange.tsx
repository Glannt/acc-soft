import { useId } from "react";

import { formatDate, formatNumber } from "../lib/format";
import type { RangeChoice, RangeFiles } from "../lib/mergedDays";
import { DatePicker } from "./DatePicker";
import { Checkbox } from "./ui/checkbox";
import { Field, FieldError, FieldLabel } from "./ui/field";
import { Input } from "./ui/input";

const SHOWN = 10;

/** The first ten, then how many more. */
function short(items: string[]): string {
  const rest = items.length - SHOWN;
  return items.slice(0, SHOWN).join(", ") + (rest > 0 ? ` và ${formatNumber(rest)} mục nữa` : "");
}

/** CR-044 §3: the days a folder step reads into one table, and the files that gives. */
export function FolderRange({
  title,
  files,
  choice,
  today,
  disabled,
  onChange,
}: {
  title: string;
  files: RangeFiles;
  choice: RangeChoice;
  today: string;
  disabled: boolean;
  onChange: (choice: RangeChoice) => void;
}) {
  const id = useId();
  const { listed, read, missing, overlaps, beyond, undated } = files;
  const off = choice.off ?? [];
  const day = (key: "from" | "to", label: string) => (
    <Field className="w-auto">
      <FieldLabel id={`${id}-${key}-label`} htmlFor={`${id}-${key}`}>
        {label}
      </FieldLabel>
      <DatePicker
        id={`${id}-${key}`}
        labelId={`${id}-${key}-label`}
        value={files[key] ?? today}
        today={today}
        disabled={disabled}
        onChange={(value) => onChange({ ...choice, [key]: value })}
      />
    </Field>
  );
  return (
    <section className="folder-range" aria-label={`Khoảng ngày của ${title}`}>
      <div className="folder-range-days">
        {day("from", "Từ ngày")}
        {day("to", "Đến ngày")}
        <Field className="w-auto">
          <FieldLabel htmlFor={`${id}-name`}>Chỉ tệp có tên chứa</FieldLabel>
          <Input
            id={`${id}-name`}
            value={choice.name ?? ""}
            placeholder="Để trống: mọi tệp"
            disabled={disabled}
            onChange={(event) => onChange({ ...choice, name: event.target.value })}
          />
        </Field>
      </div>
      {files.from && files.to && files.from > files.to ? (
        <FieldError>Từ ngày đang sau Đến ngày.</FieldError>
      ) : (
        <p>
          <strong>{title}</strong>: gộp {formatNumber(read.length)} tệp thành một bảng.
        </p>
      )}
      <ul className="table-notes">
        {missing.length > 0 && <li>Không có tệp cho {formatNumber(missing.length)} ngày: {short(missing.map(formatDate))}.</li>}
        {overlaps.length > 0 && (
          <li>Tệp trùng ngày nhau: {short(overlaps.map(([a, b]) => `${a.name} và ${b.name}`))}. Mã có ở nhiều tệp sẽ được báo.</li>
        )}
        {beyond.length > 0 && <li>Tệp có cả ngày ngoài khoảng, vẫn đọc mọi dòng: {short(beyond.map((file) => file.name))}.</li>}
        {undated.length > 0 && <li>Tên không rõ ngày, không đọc: {short(undated.map((file) => file.name))}.</li>}
      </ul>
      {listed.length > 0 && (
        <details>
          <summary>Các tệp trong khoảng ({formatNumber(listed.length)})</summary>
          <ul className="folder-range-files">
            {listed.map((file, index) => (
              <li key={file.path}>
                <Checkbox
                  id={`${id}-file-${index}`}
                  checked={!off.includes(file.path)}
                  disabled={disabled}
                  onCheckedChange={(on) =>
                    onChange({ ...choice, off: on === true ? off.filter((path) => path !== file.path) : [...off, file.path] })
                  }
                />
                <label htmlFor={`${id}-file-${index}`}>{file.name}</label>
              </li>
            ))}
          </ul>
        </details>
      )}
    </section>
  );
}
