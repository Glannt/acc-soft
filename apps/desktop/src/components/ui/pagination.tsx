import { ChevronLeft, ChevronRight } from "lucide-react";

import { pageItems } from "../../lib/pagination";

/**
 * Page numbers under a table, at its bottom right: ‹ 1 2 3 … 10 ›.
 * `page` is 0-based; the buttons say their page number to a screen reader.
 */
export function Pagination({
  page,
  pageCount,
  onChange,
  disabled = false,
  label = "Phân trang",
}: {
  page: number;
  pageCount: number;
  onChange: (page: number) => void;
  disabled?: boolean;
  label?: string;
}) {
  if (pageCount <= 1) {
    return null;
  }
  return (
    <nav className="pagination" aria-label={label}>
      <button
        type="button"
        className="pagination-step"
        disabled={disabled || page === 0}
        onClick={() => onChange(page - 1)}
        aria-label="Trang trước"
        title="Trang trước"
      >
        <ChevronLeft size={16} aria-hidden />
      </button>
      {pageItems(page, pageCount).map((item, index) =>
        item === "gap" ? (
          <span key={`gap-${index}`} className="pagination-gap" aria-hidden="true">
            …
          </span>
        ) : (
          <button
            key={item}
            type="button"
            className="pagination-page"
            disabled={disabled}
            aria-current={item === page ? "page" : undefined}
            aria-label={`Trang ${item + 1}`}
            onClick={() => item !== page && onChange(item)}
          >
            {item + 1}
          </button>
        ),
      )}
      <button
        type="button"
        className="pagination-step"
        disabled={disabled || page >= pageCount - 1}
        onClick={() => onChange(page + 1)}
        aria-label="Trang sau"
        title="Trang sau"
      >
        <ChevronRight size={16} aria-hidden />
      </button>
    </nav>
  );
}
