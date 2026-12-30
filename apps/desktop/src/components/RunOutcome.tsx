import { useEffect, useState } from "react";
import type { ReactNode } from "react";

import { loadRunRecords } from "../api";
import { USER_DEFINED, USER_RULE_LABEL, severityLabels, severityTone, splitRecord } from "../lib/audit";
import { errorMessage } from "../lib/errors";
import { formatNumber } from "../lib/format";
import { matchesSearch } from "../lib/search";
import { sourcesText } from "../lib/sourceRows";
import type { EditorRunFinding, ListedRecords, RunRecords } from "../types";
import { Badge } from "./Badge";
import { CopyCode } from "./CopyCode";
import { BlamedRows, RowNumber, RowNumberHead } from "./RowNumber";
import { FilterField, FilterMenu } from "./FilterMenu";
import { usePagedRows } from "./ResultTable";
import { SearchBox } from "./SearchBox";
import { Select } from "./Select";
import { Alert, AlertDescription } from "./ui/alert";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "./ui/tabs";

type StepName = (nodeId: string) => string;

/**
 * The end of a run (owner, 29/12/2026): one table of what is wrong and at
 * which step, one of what passed every step. Records nothing was decided for
 * have a third one, only when there are any: they are neither. What each step
 * did is shown at the step. Counts are the core's.
 */
export function RunOutcome({
  failedCount,
  failed,
  records: { passed, undecided },
  stepName,
  silent = [],
}: {
  failedCount: number;
  /** The table of findings: the run dialog's, or the one a stored run is reviewed in. */
  failed: ReactNode;
  records: RunRecords;
  stepName: StepName;
  /** The checks that gave no result: "Đạt" says nothing of them. */
  silent?: string[];
}) {
  const [tab, setTab] = useState(failedCount > 0 ? "failed" : undecided.total > 0 ? "undecided" : passed.total > 0 ? "passed" : "failed");
  return (
    <section aria-label="Kết quả lần chạy" className="run-outcome">
      <Tabs value={tab} onValueChange={setTab}>
        <TabsList aria-label="Bảng kết quả">
          <TabsTrigger value="failed">Lỗi ({formatNumber(failedCount)})</TabsTrigger>
          <TabsTrigger value="passed">Đạt ({formatNumber(passed.total)})</TabsTrigger>
          {undecided.total > 0 && <TabsTrigger value="undecided">Chưa kết luận ({formatNumber(undecided.total)})</TabsTrigger>}
        </TabsList>
        <TabsContent value="failed">
          {/* Never a clean result while something was not decided. */}
          {failedCount === 0 && undecided.total > 0 ? (
            <p className="muted">Chưa thấy lỗi nào, nhưng còn {formatNumber(undecided.total)} mã hoặc dòng chưa kết luận được.</p>
          ) : (
            failed
          )}
        </TabsContent>
        <TabsContent value="passed">
          {silent.length > 0 && (
            <p className="finding-sub">Bước không cho kết quả: {silent.join(", ")}. Bảng này chỉ tính các bước còn lại.</p>
          )}
          <RecordTable listed={passed} kind="passed" stepName={stepName} />
        </TabsContent>
        <TabsContent value="undecided">
          <p className="finding-sub">Chưa đủ dữ liệu để kết luận, hoặc lệch mà bộ đối soát không đặt báo. Cần xác minh với chứng từ nguồn.</p>
          <RecordTable listed={undecided} kind="undecided" stepName={stepName} />
        </TabsContent>
      </Tabs>
    </section>
  );
}

const KIND = {
  passed: { mark: "✓ Đạt", tone: "ok", at: "Đạt ở bước", caption: "Các mã, dòng đạt ở mọi bước đã xét", search: "Tìm trong bảng đạt" },
  undecided: { mark: "? Chưa kết luận", tone: "muted", at: "Ở bước", caption: "Các mã, dòng chưa kết luận được", search: "Tìm trong bảng chưa kết luận" },
};

function RecordTable({ listed: { total, records }, kind, stepName }: { listed: ListedRecords; kind: keyof typeof KIND; stepName: StepName }) {
  const { mark, tone, at, caption, search } = KIND[kind];
  const [query, setQuery] = useState("");
  const found = records.filter((r) => matchesSearch(query, [r.label, ...r.steps.map(stepName), ...r.sources.map((s) => s.file_name)]));
  const view = usePagedRows(found.length);
  if (total === 0) {
    return <p className="muted">Lần chạy này không ghi mã hoặc dòng nào là đạt.</p>;
  }
  return (
    <>
      {total > records.length && (
        <p className="finding-sub">
          Chỉ hiện và tìm trong {formatNumber(records.length)} mục đầu của {formatNumber(total)}.
        </p>
      )}
      <div className="table-tools">
        <SearchBox value={query} onChange={setQuery} label={search} placeholder="Tìm mã, bước, tệp…" />
      </div>
      <div className="table-frame">
        <table>
          <caption className="sr-only">{caption}</caption>
          <thead>
            <tr>
              <RowNumberHead />
              <th scope="col">Kết quả</th>
              <th scope="col">Mã chứng từ</th>
              <th scope="col">Dòng</th>
              <th scope="col">{at}</th>
              <th scope="col">Nguồn</th>
            </tr>
          </thead>
          <tbody>
            {view.items.map(({ index }) => {
              const record = found[index]!;
              const sources = record.sources.map((s) => ({ fileName: s.file_name, rows: s.rows }));
              return (
                <tr key={index}>
                  <RowNumber value={index + 1} />
                  <td className={`result-cell result-${tone} nowrap`}>{mark}</td>
                  <td className="nowrap">
                    <CopyCode value={splitRecord(record.label).code ?? "—"} />
                  </td>
                  <BlamedRows record={record.label} rowsText={record.rows} />
                  <td>{record.steps.map(stepName).join(", ")}</td>
                  <td>{sourcesText(sources)}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
        {found.length === 0 && (
          <p className="muted">
            Không có mục nào khớp “{query.trim()}”{total > records.length ? ` trong ${formatNumber(records.length)} mục đầu` : ""}.
          </p>
        )}
      </div>
      {view.footer}
    </>
  );
}

/** Every finding of a run just made, by the step that made it. */
export function FailedTable({ findings, stepName }: { findings: EditorRunFinding[]; stepName: StepName }) {
  const [query, setQuery] = useState("");
  const [step, setStep] = useState("");
  const nameOf = (finding: EditorRunFinding) => (finding.nodeId ? stepName(finding.nodeId) : "—");
  const steps = [...new Set(findings.flatMap((f) => f.nodeId ?? []))];
  const found = findings.filter(
    (f) => (!step || f.nodeId === step) && matchesSearch(query, [nameOf(f), f.record, f.title, f.message]),
  );
  const view = usePagedRows(found.length);
  if (findings.length === 0) {
    return <p className="muted">Không có lỗi nào theo quy tắc đã cấu hình.</p>;
  }
  return (
    <>
      <div className="table-tools">
        <SearchBox value={query} onChange={setQuery} label="Tìm trong bảng lỗi" placeholder="Tìm mã, bước, nội dung…" />
        {steps.length > 1 && (
          <FilterMenu active={step ? 1 : 0}>
            <FilterField label="Bước">
              <Select aria-label="Lọc theo bước" value={step} onChange={(event) => setStep(event.target.value)}>
                <option value="">Mọi bước</option>
                {steps.map((id) => (
                  <option key={id} value={id}>
                    {stepName(id)}
                  </option>
                ))}
              </Select>
            </FilterField>
          </FilterMenu>
        )}
      </div>
      <div className="table-frame">
        <table>
          <caption className="sr-only">Lỗi của lần chạy, theo bước</caption>
          <thead>
            <tr>
              <RowNumberHead />
              <th scope="col">Bước</th>
              <th scope="col">Mức</th>
              <th scope="col">Mã chứng từ</th>
              <th scope="col">Dòng</th>
              <th scope="col">Nội dung</th>
              <th scope="col">Nguồn</th>
            </tr>
          </thead>
          <tbody>
            {view.items.map(({ index }) => {
              const finding = found[index]!;
              return (
                <tr key={index}>
                  <RowNumber value={index + 1} />
                  <td>{nameOf(finding)}</td>
                  <td>
                    <Badge tone={severityTone(finding.severity)}>{severityLabels[finding.severity]}</Badge>
                  </td>
                  <td className="nowrap">
                    <CopyCode value={splitRecord(finding.record ?? "").code ?? "—"} />
                  </td>
                  <BlamedRows record={finding.record} rowsText={finding.rowsText} />
                  <td>
                    <strong>{finding.title}</strong>
                    {finding.origin === USER_DEFINED && <span className="muted"> · {USER_RULE_LABEL}</span>}
                    <br />
                    {finding.message}
                  </td>
                  <td>{sourcesText(finding.sources)}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
        {found.length === 0 && <p className="muted">Không có lỗi nào theo bộ lọc này.</p>}
      </div>
      {view.footer}
    </>
  );
}

/** {@link RunOutcome} of a stored run, or of one of its steps. */
export function StoredOutcome({
  runId,
  nodeId,
  ...rest
}: {
  runId: string;
  nodeId?: string;
  failedCount: number;
  failed: ReactNode;
  stepName: StepName;
  silent?: string[];
}) {
  const [records, setRecords] = useState<RunRecords | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    loadRunRecords(runId, nodeId ?? null)
      .then((next) => live && setRecords(next))
      .catch((cause) => live && setError(errorMessage(cause)));
    return () => {
      live = false;
    };
  }, [runId, nodeId]);
  if (error) {
    return (
      <>
        <Alert className="mt-4" variant="destructive">
          <AlertDescription>{error}</AlertDescription>
        </Alert>
        {rest.failed}
      </>
    );
  }
  return records ? <RunOutcome records={records} {...rest} /> : <p className="muted">Đang đọc kết quả…</p>;
}
