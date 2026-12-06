import { useCallback, useEffect, useState } from "react";

import { errorMessage, getFindingDetail, setFindingStatus } from "../api";
import {
  findingLocation,
  nextStatuses,
  reviewStatusLabels,
  reviewStatusTone,
  ruleLabel,
  severityLabels,
  severityTone,
  statusNeedsNote,
  USER_DEFINED,
  USER_RULE_LABEL,
} from "../lib/audit";
import { formatDate, formatDateTime, formatMoney } from "../lib/format";
import type { Finding, FindingDetail, ReviewStatus } from "../types";
import { Badge } from "./Badge";
import { Select } from "./Select";

interface FindingPanelProps {
  findingId: string;
  onClose: () => void;
  /** Called after the status changed, so the list can refresh. */
  onChanged: (finding: Finding) => void;
}

interface UserSource {
  file_name?: string;
  sheet?: string;
  rows?: number[];
}

interface DefinitionRef {
  key?: string;
  version?: number;
}

/** Where a user check's finding comes from (WF-078): files, sheets, rows and versions. */
function UserRuleSource({ evidence }: { evidence: Record<string, unknown> }) {
  const sources = Array.isArray(evidence.sources) ? (evidence.sources as UserSource[]) : [];
  const criteria = evidence.criteria_set as DefinitionRef | undefined;
  const reconcile = evidence.reconcile_set as DefinitionRef | null | undefined;
  return (
    <>
      <div>
        <dt>Quy tắc</dt>
        <dd>
          {USER_RULE_LABEL}: bộ tiêu chí “{criteria?.key}” bản {criteria?.version}
          {reconcile ? ` · đối soát “${reconcile.key}” bản ${reconcile.version}` : ""}
        </dd>
      </div>
      <div>
        <dt>Nguồn</dt>
        <dd>
          {sources.map((source, index) => (
            <span key={index} className="finding-source">
              {source.file_name} · trang {source.sheet} ·{" "}
              {source.rows && source.rows.length > 0 ? `dòng ${source.rows.join(", ")}` : "không có dòng"}
            </span>
          ))}
        </dd>
      </div>
    </>
  );
}

function evidenceText(evidence: Record<string, unknown>, key: string): string | null {
  const value = evidence[key];
  if (value === null || value === undefined) {
    return null;
  }
  return typeof value === "string" ? value : JSON.stringify(value);
}

/**
 * APP-010 finding detail and APP-011/012 review. The panel only shows what
 * the ledger holds; the status rules are enforced by the Rust core.
 */
export function FindingPanel({ findingId, onClose, onChanged }: FindingPanelProps) {
  const [detail, setDetail] = useState<FindingDetail | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [next, setNext] = useState<ReviewStatus | "">("");
  const [note, setNote] = useState("");
  const [saving, setSaving] = useState(false);

  const load = useCallback(async () => {
    try {
      setDetail(await getFindingDetail(findingId));
      setError(null);
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }, [findingId]);

  useEffect(() => {
    setDetail(null);
    setNext("");
    setNote("");
    void load();
  }, [load]);

  const save = async () => {
    if (!next || saving) {
      return;
    }
    setSaving(true);
    try {
      const updated = await setFindingStatus(findingId, next, note.trim() || null);
      onChanged(updated);
      setNext("");
      setNote("");
      await load();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setSaving(false);
    }
  };

  const finding = detail?.finding;
  const flagged = new Set(finding?.detailRows ?? []);
  const keyword = detail ? evidenceText(detail.evidence, "keyword") : null;
  const matched = detail ? evidenceText(detail.evidence, "matched_text") : null;
  const noteMissing = next !== "" && statusNeedsNote(next) && note.trim() === "";

  return (
    <div className="finding-overlay" role="presentation" onClick={onClose}>
      <aside
        className="finding-panel"
        role="dialog"
        aria-modal="true"
        aria-labelledby="finding-title"
        onClick={(event) => event.stopPropagation()}
      >
        <header className="finding-panel-head">
          <div>
            <p className="eyebrow">
              {finding ? `${finding.ruleCode} · ${detail?.run.policyVersion ?? ""}` : "Đang mở…"}
            </p>
            <h2 id="finding-title">{finding ? ruleLabel(finding.ruleCode, finding.title) : "Kết quả đối soát"}</h2>
          </div>
          <button type="button" className="link-button" onClick={onClose}>
            Đóng ✕
          </button>
        </header>

        {error && (
          <div className="notice notice-error" role="alert">
            <span className="notice-body">{error}</span>
          </div>
        )}

        {finding && detail && (
          <div className="finding-panel-body">
            <section className="finding-block">
              <div className="finding-badges">
                <Badge tone={severityTone(finding.severity)}>{severityLabels[finding.severity]}</Badge>
                <Badge tone={reviewStatusTone(finding.status)}>{reviewStatusLabels[finding.status]}</Badge>
                {finding.invoiceCode && <span className="code">{finding.invoiceCode}</span>}
              </div>
              <p className="finding-message">{finding.message}</p>
              <dl className="finding-facts">
                <div>
                  <dt>Vị trí</dt>
                  <dd>{findingLocation(finding)}</dd>
                </div>
                <div>
                  <dt>Ngày bán</dt>
                  <dd>{formatDate(detail.run.businessDate)}</dd>
                </div>
                {(finding.expected !== null || finding.actual !== null) && (
                  <>
                    <div>
                      <dt>Báo cáo cuối ngày</dt>
                      <dd>{formatMoney(finding.expected)}</dd>
                    </div>
                    <div>
                      <dt>Chi tiết hóa đơn</dt>
                      <dd>{formatMoney(finding.actual)}</dd>
                    </div>
                    <div>
                      <dt>Chênh lệch</dt>
                      <dd>{formatMoney(finding.difference)}</dd>
                    </div>
                  </>
                )}
                {keyword && (
                  <div>
                    <dt>Từ khóa khớp</dt>
                    <dd>
                      {keyword} (“{matched}”) · bộ từ khóa v
                      {evidenceText(detail.evidence, "keyword_set_version") ?? "1"}
                    </dd>
                  </div>
                )}
                {detail.evidence.origin === USER_DEFINED ? (
                  <UserRuleSource evidence={detail.evidence} />
                ) : (
                  <div>
                    <dt>Nguồn</dt>
                    <dd>
                      {detail.run.invoiceFile}
                      {detail.run.dailyFile ? ` · ${detail.run.dailyFile}` : ""}
                    </dd>
                  </div>
                )}
              </dl>
            </section>

            {detail.bill && (
              <section className="finding-block">
                <h3>
                  Bill {detail.bill.code} · tệp chi tiết, từ dòng {detail.bill.sourceRow}
                </h3>
                <p className="finding-sub">
                  Tổng tiền hàng {formatMoney(detail.bill.gross)} · Giảm giá hóa đơn{" "}
                  {formatMoney(detail.bill.discount)} · Khách cần trả {formatMoney(detail.bill.payable)} ·
                  Khách đã trả {formatMoney(detail.bill.paid)}
                  {detail.bill.status ? ` · ${detail.bill.status}` : ""}
                </p>
                <div className="table-frame">
                  <table>
                    <thead>
                      <tr>
                        <th scope="col">Dòng</th>
                        <th scope="col">Sản phẩm</th>
                        <th scope="col" className="numeric">SL</th>
                        <th scope="col" className="numeric">Đơn giá</th>
                        <th scope="col" className="numeric">Giảm %</th>
                        <th scope="col" className="numeric">Giảm giá</th>
                        <th scope="col" className="numeric">Thành tiền</th>
                      </tr>
                    </thead>
                    <tbody>
                      {detail.bill.lines.map((line) => (
                        <tr key={line.sourceRow} className={flagged.has(line.sourceRow) ? "is-flagged" : undefined}>
                          <td className="numeric">{line.sourceRow}</td>
                          <td>{line.productName}</td>
                          <td className="numeric">{line.quantity}</td>
                          <td className="numeric">{formatMoney(line.unitPrice)}</td>
                          <td className="numeric">{line.discountPercent ?? "—"}</td>
                          <td className="numeric">{formatMoney(line.unitDiscount)}</td>
                          <td className="numeric">{formatMoney(line.lineTotal)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </section>
            )}

            {detail.dailyRows.length > 0 && (
              <section className="finding-block">
                <h3>Báo cáo cuối ngày</h3>
                <div className="table-frame">
                  <table>
                    <thead>
                      <tr>
                        <th scope="col">Dòng</th>
                        <th scope="col" className="numeric">Tổng tiền hàng</th>
                        <th scope="col" className="numeric">Giảm giá</th>
                        <th scope="col" className="numeric">Doanh thu</th>
                        <th scope="col" className="numeric">Thu khác</th>
                        <th scope="col" className="numeric">Thực thu</th>
                      </tr>
                    </thead>
                    <tbody>
                      {detail.dailyRows.map((row) => (
                        <tr key={row.sourceRow}>
                          <td className="numeric">{row.sourceRow}</td>
                          <td className="numeric">{formatMoney(row.gross)}</td>
                          <td className="numeric">{formatMoney(row.discount)}</td>
                          <td className="numeric">{formatMoney(row.netRevenue)}</td>
                          <td className="numeric">{formatMoney(row.otherIncome)}</td>
                          <td className="numeric">{formatMoney(row.paid)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </section>
            )}

            <section className="finding-block">
              <h3>Xác minh</h3>
              <div className="review-form">
                <label>
                  <span className="aside-label">Chuyển trạng thái</span>
                  <Select value={next} onChange={(event) => setNext(event.target.value as ReviewStatus | "")}>
                    <option value="">— Giữ “{reviewStatusLabels[finding.status]}” —</option>
                    {nextStatuses(finding.status).map((status) => (
                      <option key={status} value={status}>
                        {reviewStatusLabels[status]}
                      </option>
                    ))}
                  </Select>
                </label>
                <label>
                  <span className="aside-label">
                    Ghi chú{next !== "" && statusNeedsNote(next) ? " (bắt buộc)" : ""}
                  </span>
                  <textarea
                    rows={3}
                    value={note}
                    onChange={(event) => setNote(event.target.value)}
                    placeholder="Lý do xác minh, kết quả xử lý trên KiotViet…"
                  />
                </label>
                <button
                  type="button"
                  className="button button-primary"
                  onClick={save}
                  disabled={next === "" || noteMissing || saving}
                >
                  {saving ? "Đang lưu…" : "Lưu xác minh"}
                </button>
              </div>

              {detail.events.length > 0 ? (
                <ol className="review-history">
                  {detail.events.map((event, index) => (
                    <li key={`${event.createdAt}-${index}`}>
                      <span className="review-when">{formatDateTime(event.createdAt)}</span>
                      <span>
                        {reviewStatusLabels[event.fromStatus]} → <strong>{reviewStatusLabels[event.toStatus]}</strong>
                      </span>
                      {event.note && <span className="review-note">{event.note}</span>}
                    </li>
                  ))}
                </ol>
              ) : (
                <p className="finding-sub">Chưa có lịch sử xác minh.</p>
              )}
            </section>
          </div>
        )}
      </aside>
    </div>
  );
}
