import { useState } from "react";

import { chooseWorkbook, errorMessage, importWorkbook, validateWorkbook } from "../api";
import {
  fileName,
  fileNameDate,
  formatDate,
  formatDateTime,
  formatNumber,
  shortId,
} from "../lib/format";
import type { ImportKind, ImportOutcome, ValidationReport } from "../types";
import { ValidationSummary } from "./ValidationSummary";

interface ImportTabProps {
  kind: ImportKind;
  onImported: (outcome: ImportOutcome) => Promise<void> | void;
  onOpenLedger: () => void;
}

interface ImportContent {
  eyebrow: string;
  title: string;
  description: string;
  fileHint: string;
  recordNoun: string;
  checks: string[];
  rules: string[];
}

const contentByKind: Record<ImportKind, ImportContent> = {
  daily: {
    eyebrow: "Nguồn 01 · báo cáo tổng hợp",
    title: "Báo cáo cuối ngày",
    description:
      "Nhập báo cáo bán hàng cuối ngày của KiotViet để giữ lại doanh thu, công nợ và các dòng tổng theo phương thức thanh toán.",
    fileHint: "BAO CAO CUOI NGAY · .xls hoặc .xlsx",
    recordNoun: "dòng tổng hợp",
    checks: [
      "Dòng chứng từ và dòng tổng phát sinh được giữ tách biệt.",
      "Dòng bị xuống hàng được cộng vào dòng phía trên.",
      "Ô khuyết vẫn là khuyết, không tự đổi thành số 0.",
    ],
    rules: [
      "Tiền lưu bằng đồng Việt Nam, đơn vị nguyên.",
      "Mỗi dòng giữ số dòng nguồn để truy vết.",
      "Số điện thoại khách hàng không được lưu.",
    ],
  },
  invoices: {
    eyebrow: "Nguồn 02 · chi tiết bán hàng",
    title: "Chi tiết hóa đơn",
    description:
      "Nhập danh sách hóa đơn để tách phần đầu hóa đơn, từng dòng sản phẩm và các phương thức thanh toán mà nguồn thực sự ghi nhận.",
    fileHint: "HOA DON NGAY · .xlsx",
    recordNoun: "hóa đơn",
    checks: [
      "Header lặp lại ở từng dòng được gộp theo mã hóa đơn.",
      "Phương thức thanh toán chỉ ghi khi nguồn có phát sinh.",
      "Công nợ chỉ tính khi có cả số phải trả và đã trả.",
    ],
    rules: [
      "Giá và giảm giá giữ đúng đơn vị tiền tệ của nguồn.",
      "Phần trăm giảm giá lưu dạng chữ, không qua số thực.",
      "Một hóa đơn có thể có nhiều dòng và nhiều phương thức.",
    ],
  },
};

function FileGlyph() {
  return (
    <svg viewBox="0 0 48 48" aria-hidden="true" focusable="false">
      <path
        d="M13 6h15l8 8v28H13z"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.8"
        strokeLinejoin="round"
      />
      <path d="M28 6v9h8" fill="none" stroke="currentColor" strokeWidth="1.8" />
      <path d="M18 24h13M18 30h13M18 36h8" stroke="currentColor" strokeWidth="1.6" />
    </svg>
  );
}

function fileDateLabel(path: string): string {
  const date = fileNameDate(path);
  return date
    ? `Ngày theo tên tệp: ${formatDate(date)}`
    : "Tên tệp không có ngày (d.m.yy) — ngày sẽ lấy từ nội dung tệp";
}

function businessDateLabel(outcome: ImportOutcome): string {
  const { periodFrom, periodTo, fileDate } = outcome;
  if (periodFrom && periodTo && periodFrom !== periodTo) {
    return `${formatDate(periodFrom)} – ${formatDate(periodTo)}`;
  }
  return formatDate(periodFrom ?? fileDate);
}

export function ImportTab({ kind, onImported, onOpenLedger }: ImportTabProps) {
  const content = contentByKind[kind];
  const [path, setPath] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [outcome, setOutcome] = useState<ImportOutcome | null>(null);
  const [report, setReport] = useState<ValidationReport | null>(null);
  const [checking, setChecking] = useState(false);

  const validate = async (selected: string) => {
    setChecking(true);
    setReport(null);
    try {
      setReport(await validateWorkbook(kind, selected));
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setChecking(false);
    }
  };

  const choose = async () => {
    setError(null);
    try {
      const selected = await chooseWorkbook(kind);
      if (selected) {
        setPath(selected);
        setOutcome(null);
        await validate(selected);
      }
    } catch (cause) {
      setError(errorMessage(cause));
    }
  };

  // Import only after the backend reported no blocking error.
  const canImport = Boolean(path) && !busy && !checking && report?.importable === true;

  const run = async () => {
    if (!path || !canImport) {
      return;
    }

    setBusy(true);
    setError(null);
    try {
      const result = await importWorkbook(kind, path);
      setOutcome(result);
      // The same file cannot be imported twice; choose a new file to continue.
      setReport(null);
      await onImported(result);
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="import-layout">
      <section className="panel import-panel" aria-labelledby={`${kind}-heading`}>
        <header className="panel-heading">
          <p className="eyebrow">{content.eyebrow}</p>
          <h2 id={`${kind}-heading`}>{content.title}</h2>
          <p className="panel-lede">{content.description}</p>
        </header>

        <button
          type="button"
          className={`dropzone${path ? " has-file" : ""}`}
          onClick={choose}
          disabled={busy}
        >
          <span className="dropzone-icon">
            <FileGlyph />
          </span>
          <span className="dropzone-title">
            {path ? "Đã chọn tệp nguồn" : "Chọn tệp Excel"}
          </span>
          <span className="dropzone-hint">{content.fileHint}</span>
        </button>

        {path && (
          <div className="selected-file">
            <span className="selected-file-mark" aria-hidden="true" />
            <span className="selected-file-copy">
              <span className="selected-file-label">Tệp sẽ nhập</span>
              <span className="selected-file-name">{fileName(path)}</span>
              <span className="selected-file-date" data-testid="file-date">
                {fileDateLabel(path)}
              </span>
            </span>
            <button
              type="button"
              className="link-button"
              onClick={choose}
              disabled={busy || checking}
            >
              Đổi tệp
            </button>
          </div>
        )}

        {checking && (
          <p className="validation-checking" role="status">
            <span className="spinner" aria-hidden="true" />
            Đang kiểm tra tệp…
          </p>
        )}
        {report && !outcome && <ValidationSummary report={report} />}

        <div className="import-actions">
          <button
            type="button"
            className="button button-primary"
            onClick={run}
            disabled={!canImport}
          >
            {busy ? (
              <>
                <span className="spinner" aria-hidden="true" />
                Đang đọc tệp…
              </>
            ) : (
              "Nhập vào sổ"
            )}
          </button>
          <button type="button" className="button button-secondary" onClick={onOpenLedger}>
            Xem dữ liệu đã nhập
          </button>
        </div>

        {error && (
          <div className="notice notice-error" role="alert">
            <span className="notice-kicker">Không nhập được tệp</span>
            <span className="notice-body">{error}</span>
          </div>
        )}

        {outcome && (
          <div className="notice notice-success" role="status">
            <div>
              <span className="notice-kicker">Đã ghi vào sổ</span>
              <span className="notice-value">
                {formatNumber(outcome.rowCount)} <small>{content.recordNoun}</small>
              </span>
              <span className="notice-meta">
                Ngày nghiệp vụ <strong>{businessDateLabel(outcome)}</strong> · UTC+7
              </span>
              <span className="notice-meta">
                {outcome.fileName} · {formatDateTime(outcome.completedAt)} · lô{" "}
                <code>{shortId(outcome.batchId)}</code>
              </span>
            </div>
            <button type="button" className="link-button" onClick={onOpenLedger}>
              Mở sổ →
            </button>
          </div>
        )}
      </section>

      <aside className="panel aside-panel" aria-label={`Ghi chú cho ${content.title}`}>
        <div className="aside-block">
          <p className="aside-label">Nguồn này chứa gì</p>
          <ul className="check-list">
            {content.checks.map((item) => (
              <li key={item}>{item}</li>
            ))}
          </ul>
        </div>
        <div className="aside-block">
          <p className="aside-label">Nguyên tắc ghi sổ</p>
          <ol className="rule-list">
            {content.rules.map((item, index) => (
              <li key={item}>
                <span className="rule-index">{String(index + 1).padStart(2, "0")}</span>
                <span>{item}</span>
              </li>
            ))}
          </ol>
        </div>
        <p className="aside-foot">
          Tệp gốc chỉ được đọc. Hệ thống lưu băm SHA-256, tên tệp và số dòng nguồn.
        </p>
      </aside>
    </div>
  );
}
