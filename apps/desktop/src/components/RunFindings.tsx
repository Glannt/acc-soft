import { useMemo, useState } from "react";

import {
  findingLocation,
  reviewStatusLabels,
  reviewStatusTone,
  rowsCell,
  ruleLabel,
  ruleSummary,
  severityLabels,
  severityTone,
  splitRecord,
  USER_DEFINED,
  USER_RULE_LABEL,
} from "../lib/audit";
import { formatDate, formatDateTime, formatNumber, formatSignedMoney, policyLabel } from "../lib/format";
import type { AuditRun, Finding, ReviewStatus } from "../types";
import { matchesSearch } from "../lib/search";
import { sourcesText } from "../lib/sourceRows";
import { CopyCode } from "./CopyCode";
import { Badge } from "./Badge";
import { SearchBox } from "./SearchBox";
import { FilterField, FilterMenu, FilterSwitch } from "./FilterMenu";
import { FindingPanel } from "./FindingPanel";
import { usePagedRows } from "./ResultTable";
import { RowNumber, RowNumberHead } from "./RowNumber";
import { Select } from "./Select";
import { Alert, AlertDescription, AlertTitle } from "./ui/alert";
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from "./ui/empty";

type StatusFilter = "all" | ReviewStatus;

/** The code to look a finding up by, and the rows it is about. */
const codeOf = (finding: Finding) => finding.invoiceCode ?? (finding.record ? splitRecord(finding.record).code : null) ?? "—";
const rowsOf = (finding: Finding) => (finding.record ? rowsCell(finding.record, finding.rowsText) : findingLocation(finding));

interface RunFindingsProps {
  run: AuditRun;
  /** CR-044 §5: rows a "Phân loại" step could not decide; not a clean result. */
  undecided: string;
  /** Every finding, or those of one step. */
  findings: Finding[];
  /** A step in words, for the column that says where each finding was made. */
  stepName: (nodeId: string) => string;
  /** A finding's review status changed (WF-098: reviewed in the Workflow tab). */
  onChanged: (finding: Finding) => void;
}

/**
 * WF-098: the findings of one stored run, filtered by severity / rule /
 * review status; a row opens its detail to verify. Moved from the old
 * Đối soát tab. Every check ran in the Rust core; this only shows results.
 */
export function RunFindings({ run, findings: all, undecided, stepName, onChanged }: RunFindingsProps) {
  const [errorsOnly, setErrorsOnly] = useState(false);
  const [ruleFilter, setRuleFilter] = useState("all");
  const [statusFilter, setStatusFilter] = useState<StatusFilter>("all");
  const [openFinding, setOpenFinding] = useState<string | null>(null);
  const [query, setQuery] = useState("");

  const summary = useMemo(() => ruleSummary(all), [all]);
  const visible = useMemo(() => {
    const findings = all.filter(
      (finding) =>
        (statusFilter === "all" || finding.status === statusFilter) &&
        matchesSearch(query, [
          ruleLabel(finding.ruleCode, finding.title),
          finding.nodeId && stepName(finding.nodeId),
          finding.invoiceCode,
          finding.record ?? findingLocation(finding),
          finding.message,
        ]),
    );
    return findings.filter(
      (finding) =>
        (!errorsOnly || finding.severity === "ERROR") && (ruleFilter === "all" || finding.ruleCode === ruleFilter),
    );
  }, [all, errorsOnly, ruleFilter, statusFilter, query]);

  const count = (severity: Finding["severity"]) => all.filter((finding) => finding.severity === severity).length;
  const [errorCount, infoCount] = [count("ERROR"), count("INFO")];
  const view = usePagedRows(visible.length);

  return (
    <section className="run-findings" aria-labelledby="run-findings-title">
      <h3 id="run-findings-title" className="sr-only">
        Kết quả lần chạy
      </h3>
      <div className="stat-strip">
        <div className="stat">
          <span className="stat-label">Lỗi cần xử lý</span>
          <span className={`stat-value${errorCount > 0 ? " is-danger" : ""}`}>{formatNumber(errorCount)}</span>
          <span className="stat-caption">
            ngày {formatDate(run.businessDate)} · {formatDateTime(run.startedAt)}
          </span>
        </div>
        <div className="stat">
          <span className="stat-label">Thông tin</span>
          <span className="stat-value">{formatNumber(infoCount)}</span>
          <span className="stat-caption">thiếu dữ liệu, cần xem thêm</span>
        </div>
        <div className="stat">
          <span className="stat-label">Tổng kết quả</span>
          <span className="stat-value">{formatNumber(all.length)}</span>
          <span className="stat-caption">{policyLabel(run.policyVersion)}</span>
        </div>
      </div>

      {all.length > 0 && (
        <div className="table-tools">
          <SearchBox value={query} onChange={setQuery} label="Tìm kết quả" placeholder="Tìm mã, quy tắc, nội dung…" />
          <FilterMenu
            active={[errorsOnly, ruleFilter !== "all", statusFilter !== "all"].filter(Boolean).length}
          >
            <FilterSwitch
              label={`Chỉ lỗi (${formatNumber(errorCount)})`}
              checked={errorsOnly}
              onChange={setErrorsOnly}
            />
            <FilterField label="Quy tắc">
              <Select aria-label="Lọc theo quy tắc" value={ruleFilter} onChange={(event) => setRuleFilter(event.target.value)}>
                <option value="all">Mọi quy tắc ({formatNumber(all.length)})</option>
                {summary.map((item) => (
                  <option key={item.ruleCode} value={item.ruleCode}>
                    {item.label} ({formatNumber(item.total)})
                  </option>
                ))}
              </Select>
            </FilterField>
            <FilterField label="Trạng thái xác minh">
              <Select
                aria-label="Lọc theo trạng thái xác minh"
                value={statusFilter}
                onChange={(event) => setStatusFilter(event.target.value as StatusFilter)}
              >
                <option value="all">Mọi trạng thái</option>
                {(Object.keys(reviewStatusLabels) as ReviewStatus[]).map((status) => (
                  <option key={status} value={status}>
                    {reviewStatusLabels[status]}
                  </option>
                ))}
              </Select>
            </FilterField>
          </FilterMenu>
        </div>
      )}

      {undecided && (
        <Alert className="mb-2">
          <AlertTitle>{undecided} chưa đủ dữ liệu để kết luận</AlertTitle>
          <AlertDescription>Bấm bước Phân loại hoặc Kiểm tra trên sơ đồ để xem số lượng.</AlertDescription>
        </Alert>
      )}

      <div className="table-frame">
        {visible.length === 0 ? (
          all.length === 0 && undecided ? (
            <Empty>
              <EmptyHeader>
                <EmptyTitle>Không có kết quả nào</EmptyTitle>
                <EmptyDescription>Còn {undecided} chưa đủ dữ liệu nên chưa kết luận được là không có chênh lệch.</EmptyDescription>
              </EmptyHeader>
            </Empty>
          ) : all.length === 0 ? (
            <Empty className="bg-in-wash" role="status">
              <EmptyHeader>
                <EmptyTitle className="text-in-text">✓ Không phát hiện sai sót</EmptyTitle>
                <EmptyDescription>Chạy xong, không có chênh lệch nào theo quy tắc đã cấu hình.</EmptyDescription>
              </EmptyHeader>
            </Empty>
          ) : (
            <Empty>
              <EmptyHeader>
                <EmptyTitle>Không có kết quả cho bộ lọc này</EmptyTitle>
                <EmptyDescription>Chọn bộ lọc khác để xem các kết quả còn lại.</EmptyDescription>
              </EmptyHeader>
            </Empty>
          )
        ) : (
          <table>
            <caption className="sr-only">Kết quả lần chạy ngày {formatDate(run.businessDate)}</caption>
            <thead>
              <tr>
                <RowNumberHead />
                <th scope="col">Bước</th>
                <th scope="col">Mức</th>
                <th scope="col">Xác minh</th>
                <th scope="col">Quy tắc</th>
                <th scope="col">Mã chứng từ</th>
                <th scope="col">Dòng</th>
                <th scope="col">Nội dung</th>
                <th scope="col" className="numeric">
                  Chênh lệch
                </th>
              </tr>
            </thead>
            <tbody>
              {view.items.map(({ index }) => ({ index, finding: visible[index]! })).map(({ index, finding }) => (
                <tr
                  key={finding.id || `${finding.ruleCode}-${index}`}
                  className="is-clickable"
                  tabIndex={0}
                  onClick={() => setOpenFinding(finding.id)}
                  onKeyDown={(event) => {
                    if (event.key === "Enter" || event.key === " ") {
                      event.preventDefault();
                      setOpenFinding(finding.id);
                    }
                  }}
                  aria-label={`Mở chi tiết ${ruleLabel(finding.ruleCode, finding.title)} ${finding.invoiceCode ?? ""}`}
                >
                  <RowNumber value={index + 1} />
                  <td>{finding.nodeId ? stepName(finding.nodeId) : "—"}</td>
                  <td>
                    <Badge tone={severityTone(finding.severity)}>{severityLabels[finding.severity]}</Badge>
                  </td>
                  <td>
                    <Badge tone={reviewStatusTone(finding.status)}>{reviewStatusLabels[finding.status]}</Badge>
                  </td>
                  <td className="nowrap" title={finding.title}>
                    {ruleLabel(finding.ruleCode, finding.title)}
                    {finding.origin === USER_DEFINED && <Badge tone="neutral">{USER_RULE_LABEL}</Badge>}
                  </td>
                  <td>
                    <span className="code">
                      <CopyCode value={codeOf(finding)} />
                    </span>
                  </td>
                  <td title={finding.sources?.length ? sourcesText(finding.sources) : undefined}>{rowsOf(finding)}</td>
                  <td className="audit-message">{finding.message}</td>
                  <td className={`numeric amount-${formatSignedMoney(finding.difference).direction}`}>{formatSignedMoney(finding.difference).text}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
      {view.footer}

      {openFinding && (
        <FindingPanel findingId={openFinding} onClose={() => setOpenFinding(null)} onChanged={onChanged} />
      )}
    </section>
  );
}
