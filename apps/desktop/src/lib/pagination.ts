/** A page number to show, or a gap ("…") between non-adjacent numbers. */
export type PageItem = number | "gap";

/**
 * The page numbers shown under a table (0-based): always the first and the
 * last, and `around` pages on each side of the current one; gaps elsewhere.
 * `[0, 1, 2, "gap", 9]` for page 1 of 10.
 */
export function pageItems(current: number, count: number, around = 1): PageItem[] {
  if (count <= 0) {
    return [];
  }
  const shown = new Set<number>([0, count - 1]);
  for (let page = current - around; page <= current + around; page += 1) {
    if (page >= 0 && page < count) {
      shown.add(page);
    }
  }
  const pages = [...shown].sort((a, b) => a - b);
  const items: PageItem[] = [];
  pages.forEach((page, index) => {
    const previous = pages[index - 1];
    if (previous !== undefined && page - previous === 2) {
      items.push(previous + 1); // a gap of one page shows the page itself
    } else if (previous !== undefined && page - previous > 2) {
      items.push("gap");
    }
    items.push(page);
  });
  return items;
}
