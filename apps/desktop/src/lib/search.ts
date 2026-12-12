/**
 * The search box of a table: a row is shown when one of its texts contains
 * what was typed, ignoring case. Display only; nothing is computed or kept.
 * Same rule as `read_source_rows` in the core, so a file's rows filter alike.
 */
export function matchesSearch(query: string, texts: (string | number | null | undefined)[]): boolean {
  const needle = query.trim().toLocaleLowerCase("vi");
  return (
    needle === "" ||
    texts.some((text) => text !== null && text !== undefined && String(text).toLocaleLowerCase("vi").includes(needle))
  );
}
