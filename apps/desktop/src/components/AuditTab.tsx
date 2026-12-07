import { useCallback, useEffect, useMemo, useState } from "react";

import { errorMessage, listAuditRuns, listBusinessDays, loadAuditRun, runAudit } from "../api";
import {
  findingLocation,
  reviewStatusLabels,
  reviewStatusTone,
  ruleLabel,
  ruleStep,
  ruleSummary,
  severityLabels,
  severityTone,
  USER_DEFINED,
  USER_RULE_LABEL,
} from "../lib/audit";
import { formatDate, formatDateTime, formatMoney, formatNumber } from "../lib/format";
import type { AuditRun, BusinessDay, Finding, ReviewStatus, RunSummary } from "../types";
import { Badge } from "./Badge";
import { FindingPanel } from "./FindingPanel";
import { KeywordSettings } from "./KeywordSettings";
import { Select } from "./Select";

interface AuditTabProps {
  /** Changes whenever an import finished, so the day list is reloaded. */
  refreshKey: number;
  /** Opens a stored run, e.g. from the Workflow tab; `nonce` repeats a request. */
  openRequest?: { runId: string; nonce: number } | null;
}

type Filter = "errors" | "all" | string;
type StatusFilter = "all" | ReviewStatus;

const rules = [
  ["Bước 1", "Sản phẩm SALE không được giảm giá dòng (DG06); mỗi bill chỉ giảm ở dòng hoặc ở tổng, không cả hai (DG01)."],
  ["Bước 2", "Hóa đơn phải có ở cả hai tệp (BC01) và các khoản tiền khớp nhau theo phép so ở tab Cấu hình (BC02–BC05…)."],
  ["Bước 3", "So tệp trả hàng với báo cáo cuối ngày: chờ tệp mẫu."],
  ["Bước 4", "Mỗi đơn trả trong báo cáo có đơn bán cùng khách, cùng nhân viên, tiền cộng lại bằng 0 (RT01)."],
] as const;

/**
 * Audit of one business day (CR-001): every finding with the invoice code and
 * the Excel rows to open in each file. All checks run in the Rust core.
 */
export function AuditTab({ refreshKey, openRequest = null }: AuditTabProps) {
  const [days, setDays] = useState<BusinessDay[]>([]);
  const [date, setDate] = useState<string>("");
  const [run, setRun] = useState<AuditRun | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState<Filter>("errors");
  const [statusFilter, setStatusFilter] = useState<StatusFilter>("all");
  const [history, setHistory] = useState<RunSummary[]>([]);
  const [openFinding, setOpenFinding] = useState<string | null>(null);

  const loadHistory = useCallback(async (day: string) => {
    if (!day) {
      setHistory([]);
      return;
    }
    try {
      setHistory(await listAuditRuns(day));
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }, []);

  useEffect(() => {
    void loadHistory(date);
  }, [date, loadHistory]);

  const show = (result: AuditRun) => {
    setRun(result);
    setFilter(result.errorCount > 0 ? "errors" : "all");
    setStatusFilter("all");
  };

  const reopen = async (runId: string) => {
    if (!runId) {
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const result = await loadAuditRun(runId);
      setDate(result.businessDate);
      show(result);
      void loadHistory(result.businessDate);
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    if (openRequest) {
      void reopen(openRequest.runId);
    }
    // Only a new request (runId + nonce) opens a run.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [openRequest]);

  const updateFinding = (updated: Finding) => {
    setRun((current) =>
      current
        ? {
            ...current,
            findings: current.findings.map((item) => (item.id === updated.id ? updated : item)),
          }
        : current,
    );
    void loadHistory(date);
  };

  const loadDays = useCallback(async () => {
    try {
      const next = await listBusinessDays();
      setDays(next);
      setDate((current) => current || next[0]?.date || "");
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }, []);

  useEffect(() => {
    void loadDays();
  }, [loadDays, refreshKey]);

  const selected = days.find((day) => day.date === date) ?? null;

  const start = async () => {
    if (!date || busy) {
      return;
    }
    setBusy(true);
    setError(null);
    try {
      show(await runAudit(date));
      await loadHistory(date);
    } catch (cause) {
      setRun(null);
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  };

  const summary = useMemo(() => ruleSummary(run?.findings ?? []), [run]);
  const earlierErrors = (run?.findings ?? []).filter(
    (finding) => finding.severity === "ERROR" && [1, 2].includes(ruleStep(finding.ruleCode)),
  ).length;
  const hasStep4 = (run?.findings ?? []).some((finding) => ruleStep(finding.ruleCode) === 4);
  const visible = useMemo(() => {
    const findings = (run?.findings ?? []).filter(
      (finding) => statusFilter === "all" || finding.status === statusFilter,
    );
    if (filter === "errors") {
      return findings.filter((finding) => finding.severity === "ERROR");
    }
    if (filter === "all") {
      return findings;
    }
    return findings.filter((finding) => finding.ruleCode === filter);
  }, [run, filter, statusFilter]);

  return (
    <section className="data-section audit" aria-labelledby="audit-heading">
      <header className="data-heading">
        <div>
          <p className="eyebrow">Đối soát theo ngày · CR-001</p>
          <h2 id="audit-heading">Báo cáo cuối ngày ↔ chi tiết hóa đơn</h2>
        </div>
        <p className="data-note">Mọi phép kiểm tra chạy trong lõi Rust; bảng chỉ hiển thị kết quả.</p>
      </header>

      <div className="audit-controls panel">
        <label className="audit-field">
          <span className="aside-label">Ngày bán</span>
          <Select
            value={date}
            onChange={(event) => {
              setDate(event.target.value);
              setRun(null);
            }}
            disabled={days.length === 0 || busy}
          >
            {days.length === 0 && <option value="">Chưa có ngày nào được nhập</option>}
            {days.map((day) => (
              <option key={day.date} value={day.date}>
                {formatDate(day.date)}
              </option>
            ))}
          </Select>
        </label>

        <dl className="audit-sources">
          <div>
            <dt>Báo cáo cuối ngày</dt>
            <dd>{selected?.dailyFile ?? <span className="muted">Chưa nhập</span>}</dd>
          </div>
          <div>
            <dt>Chi tiết hóa đơn</dt>
            <dd>{selected?.invoiceFile ?? <span className="muted">Chưa nhập</span>}</dd>
          </div>
        </dl>

        <button
          type="button"
          className="button button-primary"
          onClick={start}
          disabled={!selected?.invoiceFile || busy}
        >
          {busy ? (
            <>
              <span className="spinner" aria-hidden="true" />
              Đang đối soát…
            </>
          ) : (
            "Chạy đối soát"
          )}
        </button>
      </div>

      <div className="audit-history">
        <label className="audit-field">
          <span className="aside-label">Lần đối soát đã lưu ({formatNumber(history.length)})</span>
          <Select
            value={run && history.some((item) => item.id === run.id) ? run.id : ""}
            onChange={(event) => void reopen(event.target.value)}
            disabled={history.length === 0 || busy}
          >
            <option value="">{history.length === 0 ? "Chưa có lần nào" : "— Mở lại một lần trước —"}</option>
            {history.map((item) => (
              <option key={item.id} value={item.id}>
                {formatDateTime(item.startedAt)} · {item.errorCount} lỗi · còn mở {item.openCount} ·{" "}
                {item.invoiceFile === null ? USER_RULE_LABEL.toLowerCase() : `từ khóa v${item.keywordSetVersion ?? 1}`}
              </option>
            ))}
          </Select>
        </label>
        <KeywordSettings />
      </div>

      {error && (
        <div className="notice notice-error" role="alert">
          <span className="notice-kicker">Không chạy được đối soát</span>
          <span className="notice-body">{error}</span>
        </div>
      )}

      {!run && !error && (
        <ul className="audit-rules">
          {rules.map(([code, text]) => (
            <li key={code}>
              <code>{code}</code>
              <span>{text}</span>
            </li>
          ))}
        </ul>
      )}

      {run && (
        <>
          <div className="stat-strip">
            <div className="stat">
              <span className="stat-label">Lỗi cần xử lý</span>
              <span className={`stat-value${run.errorCount > 0 ? " is-danger" : ""}`}>
                {formatNumber(run.errorCount)}
              </span>
              <span className="stat-caption">
                ngày {formatDate(run.businessDate)} · {formatDateTime(run.startedAt)}
              </span>
            </div>
            <div className="stat">
              <span className="stat-label">Thông tin</span>
              <span className="stat-value">{formatNumber(run.infoCount)}</span>
              <span className="stat-caption">trả hàng, thiếu dữ liệu</span>
            </div>
            <div className="stat">
              <span className="stat-label">Bộ quy tắc</span>
              <span className="stat-value stat-value-small">{run.policyVersion}</span>
              <span className="stat-caption">
                {run.keywordSetVersion === null
                  ? USER_RULE_LABEL
                  : `BC01 · DG01 · DG06 · cặp đối soát v${run.reconcileProfileVersion} · từ khóa SALE v${run.keywordSetVersion}`}
                {run.keywordSetVersion !== null &&
                  run.findings.some((finding) => finding.origin === USER_DEFINED) &&
                  ` · ${USER_RULE_LABEL.toLowerCase()}`}
              </span>
            </div>
          </div>

          {earlierErrors > 0 && hasStep4 && (
            <p className="notice step-notice" role="note">
              Bước 1–2 còn {formatNumber(earlierErrors)} lỗi. Bước 4 (ghép đơn trả với đơn bán) vẫn
              chạy, nhưng nên sửa các lỗi đó trước vì kết quả bước 4 có thể thay đổi.
            </p>
          )}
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
                  {ruleStep(item.ruleCode) > 0 ? `B${ruleStep(item.ruleCode)} · ` : ""}
                  {item.ruleCode} ({formatNumber(item.total)})
                </button>
              ))}
            </div>
            <label className="audit-status-filter">
              <span className="sr-only">Lọc theo trạng thái xác minh</span>
              <Select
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
            </label>
          </div>

          <div className="table-frame">
            {visible.length === 0 ? (
              run.findings.length === 0 ? (
                <div className="empty-state empty-state-ok" role="status">
                  <p className="empty-title">✓ Không phát hiện sai sót</p>
                  <p className="empty-body">Đối soát xong, không có chênh lệch nào theo quy tắc đã cấu hình.</p>
                </div>
              ) : (
                <div className="empty-state">
                  <p className="empty-title">Không có kết quả cho bộ lọc này</p>
                  <p className="empty-body">Chọn bộ lọc khác để xem các kết quả còn lại.</p>
                </div>
              )
            ) : (
              <table>
                <caption className="sr-only">Kết quả đối soát ngày {formatDate(run.businessDate)}</caption>
                <thead>
                  <tr>
                    <th scope="col">Mức</th>
                    <th scope="col">Xác minh</th>
                    <th scope="col">Quy tắc</th>
                    <th scope="col">Mã hóa đơn</th>
                    <th scope="col">Dòng</th>
                    <th scope="col">Sản phẩm</th>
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
                      aria-label={`Mở chi tiết ${finding.ruleCode} ${finding.invoiceCode ?? ""}`}
                    >
                      <td>
                        <Badge tone={severityTone(finding.severity)}>
                          {severityLabels[finding.severity]}
                        </Badge>
                      </td>
                      <td>
                        <Badge tone={reviewStatusTone(finding.status)}>
                          {reviewStatusLabels[finding.status]}
                        </Badge>
                      </td>
                      <td className="nowrap" title={finding.title}>
                        <code>{finding.ruleCode}</code> {ruleLabel(finding.ruleCode, finding.title)}
                        {finding.origin === USER_DEFINED && <Badge tone="neutral">{USER_RULE_LABEL}</Badge>}
                      </td>
                      <td>
                        <span className="code">{finding.invoiceCode ?? "—"}</span>
                      </td>
                      <td className="nowrap">{finding.record ?? findingLocation(finding)}</td>
                      <td className="audit-product">{finding.productName ?? <span className="muted">—</span>}</td>
                      <td className="audit-message">{finding.message}</td>
                      <td className="numeric">
                        {finding.difference === null ? "—" : formatMoney(finding.difference)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
        </>
      )}

      {openFinding && (
        <FindingPanel
          findingId={openFinding}
          onClose={() => setOpenFinding(null)}
          onChanged={updateFinding}
        />
      )}
    </section>
  );
}
