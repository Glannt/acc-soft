import { useMemo, useState } from "react";

import {
  batchStatusLabels,
  batchStatusTone,
  fileTypeLabels,
  formatDate,
  formatDateTime,
  formatMoney,
  formatNumber,
  invoiceStatusTone,
  paymentMethodLabels,
  recordTypeLabels,
  recordTypeTone,
} from "../lib/format";
import type { AppStatus, DailySummaryRow, ImportBatch, InvoiceRow } from "../types";
import { Badge } from "./Badge";

export type DataView = "invoices" | "daily" | "batches";

interface DataTabProps {
  status: AppStatus | null;
  dailyRows: DailySummaryRow[];
  invoices: InvoiceRow[];
  batches: ImportBatch[];
  loading: boolean;
  view: DataView;
  onViewChange: (view: DataView) => void;
}

const views: Array<{ id: DataView; label: string }> = [
  { id: "invoices", label: "Hóa đơn" },
  { id: "daily", label: "Tổng hợp" },
  { id: "batches", label: "Lịch sử nhập" },
];

function SearchGlyph() {
  return (
    <svg viewBox="0 0 20 20" aria-hidden="true" focusable="false">
      <circle cx="8.5" cy="8.5" r="5.5" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <path d="m13 13 4 4" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
    </svg>
  );
}

function EmptyState({ title, body }: { title: string; body: string }) {
  return (
    <div className="empty-state">
      <span className="ledger-lines" aria-hidden="true">
        <span />
        <span />
        <span />
      </span>
      <p className="empty-title">{title}</p>
      <p className="empty-body">{body}</p>
    </div>
  );
}

export function DataTab({
  status,
  dailyRows,
  invoices,
  batches,
  loading,
  view,
  onViewChange,
}: DataTabProps) {
  const [query, setQuery] = useState("");

  const term = query.trim().toLocaleLowerCase("vi");

  const visibleInvoices = useMemo(() => {
    if (!term) {
      return invoices;
    }
    return invoices.filter(
      (row) =>
        row.invoiceCode.toLocaleLowerCase("vi").includes(term) ||
        (row.customerName ?? "").toLocaleLowerCase("vi").includes(term),
    );
  }, [invoices, term]);

  const visibleDaily = useMemo(() => {
    if (!term) {
      return dailyRows;
    }
    return dailyRows.filter((row) =>
      (row.documentCode ?? "").toLocaleLowerCase("vi").includes(term),
    );
  }, [dailyRows, term]);

  const visibleCount =
    view === "invoices" ? visibleInvoices.length : view === "daily" ? visibleDaily.length : batches.length;

  const emptyTitle =
    view === "invoices"
      ? "Sổ chưa có hóa đơn"
      : view === "daily"
        ? "Sổ chưa có báo cáo tổng hợp"
        : "Chưa có lần nhập nào";
  const emptyBody =
    view === "invoices"
      ? "Chọn tệp chi tiết hóa đơn ở tab “Chi tiết hóa đơn” để bắt đầu ghi sổ."
      : view === "daily"
        ? "Chọn báo cáo cuối ngày ở tab “Báo cáo cuối ngày” để bắt đầu ghi sổ."
        : "Mỗi lần nhập sẽ xuất hiện ở đây kèm tệp nguồn và số bản ghi.";

  return (
    <section className="data-section" aria-labelledby="data-heading">
      <header className="data-heading">
        <div>
          <p className="eyebrow">Sổ đã nhập</p>
          <h2 id="data-heading">Dữ liệu trong máy</h2>
        </div>
        <p className="data-note" aria-live="polite">
          {loading
            ? "Đang đọc sổ…"
            : `${formatNumber(visibleCount)} dòng đang hiển thị · tối đa 200 dòng gần nhất`}
        </p>
      </header>

      <div className="stat-strip">
        <div className="stat">
          <span className="stat-label">Hóa đơn</span>
          <span className="stat-value">{status ? formatNumber(status.invoices) : "—"}</span>
          <span className="stat-caption">phần đầu hóa đơn trong sổ</span>
        </div>
        <div className="stat">
          <span className="stat-label">Dòng tổng hợp</span>
          <span className="stat-value">
            {status ? formatNumber(status.dailySummaryRows) : "—"}
          </span>
          <span className="stat-caption">chứng từ, tổng và phương thức</span>
        </div>
        <div className="stat">
          <span className="stat-label">Lần nhập</span>
          <span className="stat-value">{status ? formatNumber(status.importBatches) : "—"}</span>
          <span className="stat-caption">lô nhập đã ghi nhận</span>
        </div>
      </div>

      <div className="data-toolbar">
        <div className="segmented" role="group" aria-label="Chọn loại dữ liệu">
          {views.map((item) => (
            <button
              key={item.id}
              type="button"
              className={view === item.id ? "is-active" : undefined}
              aria-pressed={view === item.id}
              onClick={() => onViewChange(item.id)}
            >
              {item.label}
            </button>
          ))}
        </div>

        {view !== "batches" && (
          <label className="search-field">
            <SearchGlyph />
            <span className="sr-only">Tìm kiếm</span>
            <input
              type="search"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder={
                view === "invoices" ? "Tìm mã hóa đơn hoặc khách hàng" : "Tìm mã chứng từ"
              }
            />
          </label>
        )}
      </div>

      {loading && invoices.length === 0 && dailyRows.length === 0 ? (
        <div className="table-frame">
          <div className="loading-row">
            <span className="spinner" aria-hidden="true" />
            Đang mở sổ cục bộ…
          </div>
        </div>
      ) : visibleCount === 0 ? (
        <div className="table-frame">
          <EmptyState
            title={term ? "Không tìm thấy dòng phù hợp" : emptyTitle}
            body={term ? "Thử một mã khác hoặc xóa ô tìm kiếm." : emptyBody}
          />
        </div>
      ) : view === "invoices" ? (
        <div className="table-frame">
          <table>
            <caption className="sr-only">Danh sách hóa đơn đã nhập</caption>
            <thead>
              <tr>
                <th scope="col">Mã hóa đơn</th>
                <th scope="col">Thời gian</th>
                <th scope="col">Khách hàng</th>
                <th scope="col">Trạng thái</th>
                <th scope="col" className="numeric">
                  Phải trả
                </th>
                <th scope="col" className="numeric">
                  Đã trả
                </th>
                <th scope="col" className="numeric">
                  Còn nợ
                </th>
                <th scope="col" className="numeric">
                  Dòng
                </th>
              </tr>
            </thead>
            <tbody>
              {visibleInvoices.map((row) => (
                <tr key={row.id}>
                  <td>
                    <span className="code">{row.invoiceCode}</span>
                  </td>
                  <td className="nowrap">{formatDateTime(row.invoiceDate)}</td>
                  <td>{row.customerName ?? <span className="muted">Không có</span>}</td>
                  <td>
                    <Badge tone={invoiceStatusTone(row.status)}>{row.status ?? "Chưa rõ"}</Badge>
                  </td>
                  <td className="numeric">{formatMoney(row.payableAmount)}</td>
                  <td className="numeric">{formatMoney(row.paidAmount)}</td>
                  <td
                    className={`numeric${
                      row.debtAmount !== null && row.debtAmount > 0 ? " amount-debt" : ""
                    }`}
                  >
                    {formatMoney(row.debtAmount)}
                  </td>
                  <td className="numeric">{formatNumber(row.lineCount)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : view === "daily" ? (
        <div className="table-frame">
          <table>
            <caption className="sr-only">Các dòng báo cáo cuối ngày đã nhập</caption>
            <thead>
              <tr>
                <th scope="col">Mã chứng từ</th>
                <th scope="col">Loại</th>
                <th scope="col">Phương thức</th>
                <th scope="col">Ngày báo cáo</th>
                <th scope="col" className="numeric">
                  SL
                </th>
                <th scope="col" className="numeric">
                  Tổng tiền hàng
                </th>
                <th scope="col" className="numeric">
                  Thực thu
                </th>
                <th scope="col" className="numeric">
                  Ghi nợ
                </th>
                <th scope="col" className="numeric">
                  Dòng nguồn
                </th>
              </tr>
            </thead>
            <tbody>
              {visibleDaily.map((row) => (
                <tr key={row.id}>
                  <td>
                    <span className="code">{row.documentCode ?? "—"}</span>
                  </td>
                  <td>
                    <Badge tone={recordTypeTone(row.recordType)}>
                      {recordTypeLabels[row.recordType] ?? row.recordType}
                    </Badge>
                  </td>
                  <td className="nowrap">
                    {paymentMethodLabels[row.paymentMethod] ?? row.paymentMethod}
                  </td>
                  <td className="nowrap">{formatDate(row.reportDate)}</td>
                  <td className="numeric">{row.quantity ?? "—"}</td>
                  <td className="numeric">{formatMoney(row.grossAmount)}</td>
                  <td className="numeric">{formatMoney(row.paidAmount)}</td>
                  <td className="numeric">{formatMoney(row.debtAmount)}</td>
                  <td className="numeric">{row.sourceRow ?? "—"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        <div className="table-frame">
          <table>
            <caption className="sr-only">Lịch sử các lần nhập tệp</caption>
            <thead>
              <tr>
                <th scope="col">Tệp nguồn</th>
                <th scope="col">Trạng thái</th>
                <th scope="col">Kỳ dữ liệu</th>
                <th scope="col" className="numeric">
                  Bản ghi
                </th>
                <th scope="col">Thời điểm nhập</th>
                <th scope="col">Lô</th>
              </tr>
            </thead>
            <tbody>
              {batches.map((row) => (
                <tr key={row.id}>
                  <td>
                    <span className="file-cell">
                      <span className="file-cell-name">{row.fileName}</span>
                      <span className="file-cell-sub">
                        {fileTypeLabels[row.fileType] ?? row.fileType}
                      </span>
                    </span>
                  </td>
                  <td>
                    <Badge tone={batchStatusTone(row.status)}>
                      {batchStatusLabels[row.status] ?? row.status}
                    </Badge>
                  </td>
                  <td className="nowrap">
                    {formatDate(row.periodFrom)} – {formatDate(row.periodTo)}
                  </td>
                  <td className="numeric">{formatNumber(row.recordCount)}</td>
                  <td className="nowrap">{formatDateTime(row.importedAt)}</td>
                  <td>
                    <span className="code">{row.id.slice(0, 8)}</span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
