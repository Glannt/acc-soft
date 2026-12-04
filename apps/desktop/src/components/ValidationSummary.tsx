import { formatDate, formatNumber, issueLocation, validationHeadline } from "../lib/format";
import type { ValidationReport } from "../types";

/** How many issues are listed before the rest are summarised. */
const VISIBLE_ISSUES = 20;

interface ValidationSummaryProps {
  report: ValidationReport;
}

/**
 * Validation summary shown before an import is confirmed (DATA-010, APP-003).
 * It only displays what the backend found; it never decides importability.
 */
export function ValidationSummary({ report }: ValidationSummaryProps) {
  const tone = !report.importable ? "is-error" : report.warningCount > 0 ? "is-warning" : "is-ok";
  const visible = report.issues.slice(0, VISIBLE_ISSUES);
  const hidden = report.issues.length - visible.length;

  return (
    <section className={`validation ${tone}`} aria-label="Kết quả kiểm tra trước khi nhập">
      <header className="validation-head">
        <span className="validation-kicker">Kiểm tra trước khi nhập</span>
        <strong className="validation-headline" role="status">
          {validationHeadline(report)}
        </strong>
        <span className="validation-meta">
          {report.sheet ?? "—"} · ngày tệp {formatDate(report.fileDate)} ·{" "}
          {formatNumber(report.blankRows)} dòng trống
        </span>
      </header>

      {visible.length > 0 && (
        <ol className="validation-issues">
          {visible.map((issue, index) => (
            <li
              key={`${issue.code}-${issue.row ?? "x"}-${issue.column ?? "x"}-${index}`}
              className={`validation-issue ${issue.severity === "ERROR" ? "is-error" : "is-warning"}`}
            >
              <span className="validation-badge">
                {issue.severity === "ERROR" ? "Lỗi" : "Cảnh báo"}
              </span>
              <span className="validation-where">{issueLocation(issue)}</span>
              <span className="validation-message">{issue.message}</span>
            </li>
          ))}
        </ol>
      )}

      {hidden > 0 && (
        <p className="validation-more">… và {formatNumber(hidden)} vấn đề khác.</p>
      )}

      {!report.importable && (
        <p className="validation-hint">
          {report.issues.some((issue) => issue.code === "DUPLICATE_FILE")
            ? "Dữ liệu của tệp này đã có trong sổ, không cần nhập lại. Mở “Sổ đã nhập” để xem."
            : "Sửa tệp gốc trong KiotViet rồi xuất lại, hoặc chọn đúng tệp của ngày cần nhập. Tệp có lỗi sẽ không được ghi vào sổ."}
        </p>
      )}
    </section>
  );
}
