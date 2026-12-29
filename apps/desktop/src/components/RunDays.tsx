import { formatDate, formatNumber } from "../lib/format";
import { undecidedText } from "../lib/classify";
import { dayRuns, dayState } from "../lib/folderDays";
import type { DayChoice, FolderDay } from "../lib/folderDays";
import type { EditorRun } from "../types";
import { Badge } from "./Badge";
import { Select } from "./Select";
import { Button } from "./ui/button";
import { Checkbox } from "./ui/checkbox";

export type DayResult =
  | { state: "running"; run?: undefined }
  | { state: "done"; run: EditorRun }
  | { state: "error"; message: string; run?: undefined };

function ResultCell({ result }: { result: DayResult | undefined }) {
  if (!result) {
    return <>—</>;
  }
  if (result.state === "running") {
    return <>Đang chạy…</>;
  }
  if (result.state === "error") {
    return <Badge tone="error">{result.message}</Badge>;
  }
  const { status, findings, nodes } = result.run;
  const undecided = undecidedText(nodes);
  // CR-046 §3.1: every step may have run on files that are not all.
  const failed = nodes.some((node) => node.status !== "SUCCEEDED");
  const count = `${formatNumber(findings.length)} kết quả${
    undecided ? ` · ${undecided} chưa đủ dữ liệu` : ""
  }`;
  return status === "COMPLETED" ? (
    <Badge tone={findings.length > 0 || undecided ? "warn" : "ok"}>{count}</Badge>
  ) : (
    <Badge tone={failed ? "error" : "warn"}>{failed ? "Có bước lỗi" : "Chưa đầy đủ"} · {count}</Badge>
  );
}

/** CR-042 §4: the days found in the picked folders, their files and how each run went. */
export function RunDays({
  days,
  undated,
  checked,
  steps,
  choices,
  onRun,
  onPick,
  results,
  running,
  open,
  onOpen,
}: {
  days: FolderDay[];
  undated: string[];
  /** "Kiểm tra tệp" was pressed for every folder: names alone no longer decide. */
  checked: boolean;
  steps: { id: string; name: string }[];
  choices: Record<string, DayChoice>;
  onRun: (day: string, run: boolean) => void;
  onPick: (day: string, step: string, path: string) => void;
  results: Record<string, DayResult>;
  running: boolean;
  open: string | null;
  onOpen: (day: string) => void;
}) {
  const ids = steps.map((step) => step.id);
  return (
    <section aria-label="Các ngày trong thư mục">
      {days.length === 0 ? (
        <p className="muted">{checked ? "Không có tệp nào có dữ liệu của đúng một ngày." : "Tên tệp không cho biết ngày. Bấm “Kiểm tra tệp” để lấy ngày trong dữ liệu."}</p>
      ) : (
        <div className="table-frame">
          <table>
            <thead>
              <tr>
                <th scope="col">Chạy</th>
                <th scope="col">Ngày bán</th>
                {steps.map((step) => (
                  <th key={step.id} scope="col">
                    {step.name}
                  </th>
                ))}
                <th scope="col">Kết quả</th>
                <th scope="col">
                  <span className="sr-only">Mở kết quả</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {days.map((day) => {
                const choice = choices[day.date];
                const label = formatDate(day.date);
                return (
                  <tr key={day.date} aria-current={open === day.date || undefined}>
                    <td>
                      <Checkbox
                        aria-label={`Chạy ngày ${label}`}
                        checked={dayRuns(day, ids, choice)}
                        disabled={running || dayState(day, ids, choice) === "ambiguous"}
                        onCheckedChange={(checked) => onRun(day.date, checked === true)}
                      />
                    </td>
                    <td className="nowrap">{label}</td>
                    {steps.map((step) => {
                      const files = day.files[step.id] ?? [];
                      return (
                        <td key={step.id}>
                          {files.length === 0 ? (
                            <Badge tone="warn">Thiếu tệp</Badge>
                          ) : files.length === 1 ? (
                            files[0]!.name
                          ) : (
                            <Select
                              aria-label={`Tệp ${step.name} ngày ${label}`}
                              disabled={running}
                              value={choice?.picked?.[step.id] ?? ""}
                              onChange={(event) => onPick(day.date, step.id, event.target.value)}
                            >
                              <option value="">Có {files.length} tệp, chọn một…</option>
                              {files.map((file) => (
                                <option key={file.path} value={file.path}>
                                  {file.name}
                                </option>
                              ))}
                            </Select>
                          )}
                        </td>
                      );
                    })}
                    <td>
                      <ResultCell result={results[day.date]} />
                    </td>
                    <td>
                      {results[day.date]?.state === "done" && (
                        <Button variant="outline" size="sm" aria-label={`Xem ngày ${label}`} onClick={() => onOpen(day.date)}>
                          Xem
                        </Button>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
      {undated.length > 0 && (
        <details>
          <summary>
            {formatNumber(undated.length)} tệp không rõ ngày, không chạy{checked ? "" : ". Bấm “Kiểm tra tệp” để lấy ngày trong dữ liệu"}
          </summary>
          <ul>
            {undated.map((name) => (
              <li key={name}>{name}</li>
            ))}
          </ul>
        </details>
      )}
    </section>
  );
}
