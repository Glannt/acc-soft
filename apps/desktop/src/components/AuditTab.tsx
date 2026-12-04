import { useCallback, useEffect, useMemo, useState } from "react";

import { errorMessage, listBusinessDays, runAudit } from "../api";
import {
  findingLocation,
  ruleLabel,
  ruleSummary,
  severityLabels,
  severityTone,
} from "../lib/audit";
import { formatDate, formatDateTime, formatMoney, formatNumber } from "../lib/format";
import type { AuditRun, BusinessDay } from "../types";
import { Badge } from "./Badge";

interface AuditTabProps {
  /** Changes whenever an import finished, so the day list is reloaded. */
  refreshKey: number;
}

type Filter = "errors" | "all" | string;

const rules = [
  ["DG06", "Sản phẩm có chữ SALE không được giảm giá dòng."],
  ["DG01", "Mỗi bill chỉ giảm ở dòng sản phẩm hoặc ở tổng hóa đơn, không được cả hai."],
  ["BC01", "Mỗi hóa đơn phải có ở cả báo cáo cuối ngày và chi tiết hóa đơn."],
  ["BC02–BC05", "Tiền hàng, giảm giá hóa đơn, khách cần trả và thực thu phải khớp giữa hai tệp."],
] as const;

/**
 * Audit of one business day (CR-001): every finding with the invoice code and
 * the Excel rows to open in each file. All checks run in the Rust core.
 */
export function AuditTab({ refreshKey }: AuditTabProps) {
  const [days, setDays] = useState<BusinessDay[]>([]);
  const [date, setDate] = useState<string>("");
  const [run, setRun] = useState<AuditRun | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState<Filter>("errors");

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
      const result = await runAudit(date);
      setRun(result);
      setFilter(result.errorCount > 0 ? "errors" : "all");
    } catch (cause) {
      setRun(null);
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  };

  const summary = useMemo(() => ruleSummary(run?.findings ?? []), [run]);
  const visible = useMemo(() => {
    const findings = run?.findings ?? [];
    if (filter === "errors") {
      return findings.filter((finding) => finding.severity === "ERROR");
    }
    if (filter === "all") {
      return findings;
    }
    return findings.filter((finding) => finding.ruleCode === filter);
  }, [run, filter]);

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
          <select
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
          </select>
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
              <span className="stat-caption">BC01–BC05 · DG01 · DG06</span>
            </div>
          </div>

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
                  {item.ruleCode} ({formatNumber(item.total)})
                </button>
              ))}
            </div>
          </div>

          <div className="table-frame">
            {visible.length === 0 ? (
              <div className="empty-state">
                <p className="empty-title">
                  {run.errorCount === 0 ? "Không phát hiện lỗi" : "Không có kết quả cho bộ lọc này"}
                </p>
                <p className="empty-body">
                  {run.errorCount === 0
                    ? "Hai tệp khớp nhau và không bill nào vi phạm quy tắc giảm giá."
                    : "Chọn bộ lọc khác để xem các kết quả còn lại."}
                </p>
              </div>
            ) : (
              <table>
                <caption className="sr-only">Kết quả đối soát ngày {formatDate(run.businessDate)}</caption>
                <thead>
                  <tr>
                    <th scope="col">Mức</th>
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
                    <tr key={`${finding.ruleCode}-${finding.invoiceCode ?? ""}-${index}`}>
                      <td>
                        <Badge tone={severityTone(finding.severity)}>
                          {severityLabels[finding.severity]}
                        </Badge>
                      </td>
                      <td className="nowrap" title={finding.title}>
                        <code>{finding.ruleCode}</code> {ruleLabel(finding.ruleCode)}
                      </td>
                      <td>
                        <span className="code">{finding.invoiceCode ?? "—"}</span>
                      </td>
                      <td className="nowrap">{findingLocation(finding)}</td>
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
    </section>
  );
}
