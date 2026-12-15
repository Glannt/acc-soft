import { ChevronLeftIcon, ChevronRightIcon } from "lucide-react";

import { pageItems } from "../lib/pagination";
import { Button } from "./ui/button";
import { Pagination, PaginationContent, PaginationEllipsis, PaginationItem } from "./ui/pagination";

/**
 * Page numbers under a table, composed on the stock shadcn Pagination (CR-032):
 * ‹ 1 2 3 … 10 ›. `page` is 0-based; buttons say their page number to a screen reader.
 */
export function TablePager({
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
    <Pagination aria-label={label} className="mx-0 w-auto justify-end">
      <PaginationContent>
        <PaginationItem>
          <Button
            variant="ghost"
            size="icon-sm"
            disabled={disabled || page === 0}
            onClick={() => onChange(page - 1)}
            aria-label="Trang trước"
            title="Trang trước"
          >
            <ChevronLeftIcon />
          </Button>
        </PaginationItem>
        {pageItems(page, pageCount).map((item, index) =>
          item === "gap" ? (
            <PaginationItem key={`gap-${index}`}>
              <PaginationEllipsis />
            </PaginationItem>
          ) : (
            <PaginationItem key={item}>
              <Button
                variant={item === page ? "outline" : "ghost"}
                size="icon-sm"
                disabled={disabled}
                aria-current={item === page ? "page" : undefined}
                aria-label={`Trang ${item + 1}`}
                onClick={() => item !== page && onChange(item)}
              >
                {item + 1}
              </Button>
            </PaginationItem>
          ),
        )}
        <PaginationItem>
          <Button
            variant="ghost"
            size="icon-sm"
            disabled={disabled || page >= pageCount - 1}
            onClick={() => onChange(page + 1)}
            aria-label="Trang sau"
            title="Trang sau"
          >
            <ChevronRightIcon />
          </Button>
        </PaginationItem>
      </PaginationContent>
    </Pagination>
  );
}
