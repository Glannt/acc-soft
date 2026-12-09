import { useMemo, useState } from "react";

import {
  findingLocation,
  reviewStatusLabels,
  reviewStatusTone,
  ruleLabel,
  ruleSummary,
  severityLabels,
  severityTone,
  USER_DEFINED,
  USER_RULE_LABEL,
} from "../lib/audit";
import { formatDate, formatDateTime, formatNumber, formatSignedMoney } from "../lib/format";
import type { AuditRun, Finding, ReviewStatus } from "../types";
import { Badge } from "./Badge";
import { FindingPanel } from "./FindingPanel";
import { Select } from "./Select";

type Filter = "errors" | "all" | string;
type StatusFilter = "all" | ReviewStatus;

interface RunFindingsProps {
  run: AuditRun;
  /** A finding's review status changed (WF-098: reviewed in the Workflow tab). */
  onChanged: (finding: Finding) => void;
}

/**
 * WF-098: the findings of one stored run, filtered by severity / rule /
 * review status; a row opens its detail to verify. Moved from the old
 * Đối soát tab. Every check ran in the Rust core; this only shows results.
 */
export function RunFindings({ run, onChanged }: RunFindingsProps) {
  const [filter, setFilter] = useState<Filter>(run.errorCount > 0 ? "errors" : "all");
  const [statusFilter, setStatusFilter] = useState<StatusFilter>("all");
  const [openFinding, setOpenFinding] = useState<string | null>(null);

  const summary = useMemo(() => ruleSummary(run.findings), [run]);
  const visible = useMemo(() => {
    const findings = run.findings.filter((finding) => statusFilter === "all" || finding.status === statusFilter);
    if (filter === "errors") {
      return findings.filter((finding) => finding.severity === "ERROR");
    }
    return filter === "all" ? findings : findings.filter((finding) => finding.ruleCode === filter);
  }, [run, filter, statusFilter]);

  return (
    <section className="run-findings" aria-labelledby="run-findings-title">
      <h3 id="run-findings-title" className="sr-only">
        Kết quả lần chạy
      </h3>
      <div className="stat-strip">
        <div className="stat">
          <span className="stat-label">Lỗi cần xử lý</span>
          <span className={`stat-value${run.errorCount > 0 ? " is-danger" : ""}`}>{formatNumber(run.errorCount)}</span>
          <span className="stat-caption">
            ngày {formatDate(run.businessDate)} · {formatDateTime(run.startedAt)}
          </span>
        </div>
        <div className="stat">
          <span className="stat-label">Thông tin</span>
          <span className="stat-value">{formatNumber(run.infoCount)}</span>
          <span className="stat-caption">thiếu dữ liệu, cần xem thêm</span>
        </div>
        <div className="stat">
          <span className="stat-label">Tổng kết quả</span>
          <span className="stat-value">{formatNumber(run.findings.length)}</span>
          <span className="stat-caption">{run.policyVersion}</span>
        </div>
      </div>

      {run.findings.length > 0 && (
        <div className="data-toolbar">
          <div className="segmented" role="group" aria-label="Lọc kết quả">
            <button
              type="button"
              className={filter === "errors" ? "is-active" : undefined}
              aria-pressed={filter === "errors"}
              onClick={() => setFilter("errors")}
            >
              Chỉ lỗi ({formatNumber(run.errorCount)})
            </button>
            <button
              type="button"
              className={filter === "all" ? "is-active" : undefined}
              aria-pressed={filter === "all"}
              onClick={() => setFilter("all")}
            >
              Tất cả ({formatNumber(run.findings.length)})
            </button>
            {summary.map((item) => (
              <button
                key={item.ruleCode}
                type="button"
                className={filter === item.ruleCode ? "is-active" : undefined}
                aria-pressed={filter === item.ruleCode}
                onClick={() => setFilter(item.ruleCode)}
                title={item.label}
              >
                {item.label} ({formatNumber(item.total)})
              </button>
            ))}
          </div>
          <label className="audit-status-filter">
            <span className="sr-only">Lọc theo trạng thái xác minh</span>
            <Select value={statusFilter} onChange={(event) => setStatusFilter(event.target.value as StatusFilter)}>
              <option value="all">Mọi trạng thái</option>
              {(Object.keys(reviewStatusLabels) as ReviewStatus[]).map((status) => (
                <option key={status} value={status}>
                  {reviewStatusLabels[status]}
                </option>
              ))}
            </Select>
          </label>
        </div>
      )}

      <div className="table-frame">
        {visible.length === 0 ? (
          run.findings.length === 0 ? (
            <div className="empty-state empty-state-ok" role="status">
              <p className="empty-title">✓ Không phát hiện sai sót</p>
              <p className="empty-body">Chạy xong, không có chênh lệch nào theo quy tắc đã cấu hình.</p>
            </div>
          ) : (
            <div className="empty-state">
              <p className="empty-title">Không có kết quả cho bộ lọc này</p>
              <p className="empty-body">Chọn bộ lọc khác để xem các kết quả còn lại.</p>
            </div>
          )
        ) : (
          <table>
            <caption className="sr-only">Kết quả lần chạy ngày {formatDate(run.businessDate)}</caption>
            <thead>
              <tr>
                <th scope="col">Mức</th>
                <th scope="col">Xác minh</th>
                <th scope="col">Quy tắc</th>
                <th scope="col">Mã</th>
                <th scope="col">Dòng</th>
                <th scope="col">Nội dung</th>
                <th scope="col" className="numeric">
                  Chênh lệch
                </th>
              </tr>
            </thead>
            <tbody>
              {visible.map((finding, index) => (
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
                    <span className="code">{finding.invoiceCode ?? "—"}</span>
                  </td>
                  <td className="nowrap">{finding.record ?? findingLocation(finding)}</td>
                  <td className="audit-message">{finding.message}</td>
                  <td className={`numeric amount-${formatSignedMoney(finding.difference).direction}`}>{formatSignedMoney(finding.difference).text}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      {openFinding && (
        <FindingPanel findingId={openFinding} onClose={() => setOpenFinding(null)} onChanged={onChanged} />
      )}
    </section>
  );
}
