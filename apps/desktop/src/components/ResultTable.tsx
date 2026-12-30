import { useEffect, useId, useMemo, useState } from "react";
import type { KeyboardEvent } from "react";

import { loadRunResults } from "../api";
import { severityLabels, severityTone, splitRecord } from "../lib/audit";
import { errorMessage } from "../lib/errors";
import { formatNumber } from "../lib/format";
import { cellText, signedCellText } from "../lib/reconcileSet";
import {
  NO_FILTER,
  OUTCOME,
  checkMark,
  filterRows,
  groupChecks,
  isDuplicate,
  isMismatch,
  isOneSided,
  presenceLabel,
  shownComparisons,
  sourceLine,
  truthMark,
} from "../lib/resultTable";
import type { CheckItem, Mark, ReconcileFilter } from "../lib/resultTable";
import type { ReconcileTableData, RunResults } from "../types";
import { Badge } from "./Badge";
import { CopyCode } from "./CopyCode";
import { BlamedRows, RowNumber, RowNumberHead } from "./RowNumber";
import { Select } from "./Select";
import { TablePager } from "./TablePager";
import { SearchBox } from "./SearchBox";
import { FilterField, FilterMenu, FilterSwitch } from "./FilterMenu";
import { Field, FieldLabel } from "./ui/field";
import { matchesSearch } from "../lib/search";
import { Alert, AlertDescription } from "./ui/alert";

const PAGE_SIZES = [5, 10, 20, 50, 100];

/**
 * One page of rows at a time, the page size picked under the table, so a
 * long table never makes the panel around it scroll for ever. The rows are
 * only shown; nothing is computed here.
 */
export function usePagedRows(count: number) {
  const [size, setSize] = useState(10);
  const [page, setPage] = useState(0);
  const sizeId = useId();
  // A new filter starts again at the first page.
  useEffect(() => setPage(0), [count, size]);
  const pageCount = Math.max(1, Math.ceil(count / size));
  const current = Math.min(page, pageCount - 1);
  const start = current * size;
  const items = Array.from({ length: Math.max(0, Math.min(size, count - start)) }, (_, i) => ({ index: start + i }));
  const footer =
    count === 0 ? null : (
      <div className="table-pager">
        <span className="muted">
          {formatNumber(start + 1)}–{formatNumber(start + items.length)} / {formatNumber(count)}
        </span>
        <Field orientation="horizontal" className="w-auto">
          <FieldLabel htmlFor={sizeId}>Số dòng</FieldLabel>
          <Select
            id={sizeId}
            className="w-auto"
            aria-label="Số dòng mỗi trang"
            value={String(size)}
            onChange={(e) => setSize(Number(e.target.value))}
          >
            {PAGE_SIZES.map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </Select>
        </Field>
        <TablePager page={current} pageCount={pageCount} onChange={setPage} />
      </div>
    );
  return { items, footer };
}

/** A side of the table: its short code / name, file and sheet. */
export interface TableSide {
  code: string;
  fileName: string;
  /** Every file by its number in the rows, when there are several. */
  files?: string[];
  sheet: string;
}

/** The symbol is always shown; the words are for screen readers (colour is never the only signal). */
function MarkSymbol({ mark }: { mark: Mark }) {
  return (
    <span className="result-mark" title={mark.label}>
      <span aria-hidden="true">{mark.symbol}</span>
      <span className="sr-only">{mark.label}</span>
    </span>
  );
}

const onActivate = (action: () => void) => (event: KeyboardEvent) => {
  if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    action();
  }
};

interface ReconcileResultTableProps {
  table: ReconcileTableData;
  left: TableSide;
  right: TableSide;
}

/**
 * WF-093 (CR-004 §4.6): one row per key; Trái / Phải / Chênh lệch per
 * comparison, each cell ✓ / ✗ / ? with its colour; filters; a row opens the
 * source rows on both sides. Values are shown exactly as the core gave them.
 */
export function ReconcileResultTable({ table, left, right }: ReconcileResultTableProps) {
  const [filter, setFilter] = useState<ReconcileFilter>(NO_FILTER);
  const [open, setOpen] = useState<string | null>(null);
  const ids = table.rows[0]?.comparisons.map((c) => c.id) ?? [];
  const groups = table.groups ?? [];
  const nameOf = (id: string) => table.labels?.[id] ?? id;
  const shownIds = ids.filter(
    (id) =>
      (filter.comparison === null || id === filter.comparison) &&
      (!filter.group || filter.group.comparisons.includes(id)),
  );
  const shownGroups = filter.group ? groups.filter((g) => g.id === filter.group!.id) : groups;
  const [query, setQuery] = useState("");
  const rows = useMemo(
    () =>
      filterRows(table.rows, filter).filter((row) =>
        matchesSearch(query, [...row.key, ...row.comparisons.flatMap((c) => [cellText(c.left), cellText(c.right)])]),
      ),
    [table, filter, query],
  );
  const counts = {
    mismatch: table.rows.filter((row) => isMismatch(row, filter.comparison, filter.group)).length,
    oneSided: table.rows.filter(isOneSided).length,
    duplicates: table.rows.filter(isDuplicate).length,
  };
  const set = (change: Partial<ReconcileFilter>) => setFilter((current) => ({ ...current, ...change }));
  const width = 4 + shownIds.length * 3 + shownGroups.length;
  const view = usePagedRows(rows.length);

  return (
    <div className="result-table">
      <p className="finding-sub" data-testid="mismatch-count">
        Đơn lệch (có ít nhất một ✗
        {filter.comparison
          ? ` ở “${nameOf(filter.comparison)}”`
          : filter.group
            ? ` ở nhóm “${groups.find((g) => g.id === filter.group!.id)?.name ?? filter.group.id}”`
            : ""}
        ):{" "}
        {formatNumber(counts.mismatch)} / {formatNumber(table.rows.length)} mã
      </p>
      {(table.keyless_left.length > 0 || table.keyless_right.length > 0) && (
        <p className="finding-sub">
          Dòng trống hoặc không hợp lệ ở cột khóa, không ghép: {left.code} {formatNumber(table.keyless_left.length)} ·{" "}
          {right.code} {formatNumber(table.keyless_right.length)}.
        </p>
      )}
      <div className="table-tools">
        <SearchBox
          value={query}
          onChange={(next) => {
            setQuery(next);
            setOpen(null);
          }}
          label="Tìm trong bảng kết quả"
          placeholder="Tìm mã, giá trị…"
        />
        <FilterMenu
          active={
            [filter.mismatchOnly, filter.oneSided, filter.duplicates, filter.comparison !== null, Boolean(filter.group)].filter(
              Boolean,
            ).length
          }
        >
          <FilterSwitch
            label={`Chỉ đơn lệch (${formatNumber(counts.mismatch)})`}
            checked={filter.mismatchOnly}
            onChange={(on) => set({ mismatchOnly: on })}
          />
          <FilterSwitch
            label={`Chỉ có ở một tệp (${formatNumber(counts.oneSided)})`}
            checked={filter.oneSided}
            onChange={(on) => set({ oneSided: on })}
          />
          <FilterSwitch
            label={`Mã trùng (${formatNumber(counts.duplicates)})`}
            checked={filter.duplicates}
            onChange={(on) => set({ duplicates: on })}
          />
          {ids.length > 1 && (
            <FilterField label="Phép so">
              <Select
                aria-label="Phép so"
                value={filter.comparison ?? ""}
                onChange={(event) => set({ comparison: event.target.value || null })}
              >
                <option value="">Mọi phép so</option>
                {ids.map((id) => (
                  <option key={id} value={id}>
                    {nameOf(id)}
                  </option>
                ))}
              </Select>
            </FilterField>
          )}
          {groups.length > 0 && (
            <FilterField label="Nhóm phép so">
              <Select
                aria-label="Nhóm phép so"
                value={filter.group?.id ?? ""}
                onChange={(event) => {
                  const chosen = groups.find((g) => g.id === event.target.value);
                  set({ group: chosen ? { id: chosen.id, comparisons: chosen.comparisons } : null, comparison: null });
                }}
              >
                <option value="">Mọi nhóm</option>
                {groups.map((g) => (
                  <option key={g.id} value={g.id}>
                    {g.name}
                  </option>
                ))}
              </Select>
            </FilterField>
          )}
        </FilterMenu>
      </div>
      <div className="table-frame">
        <table>
          <caption className="sr-only">Bảng kết quả đối soát, mỗi mã một dòng; bấm một dòng để xem dòng nguồn</caption>
          <thead>
            <tr>
              <RowNumberHead />
              <th scope="col">Mã</th>
              <th scope="col">Có ở</th>
              {shownIds.map((id) => (
                <th key={id} scope="colgroup" colSpan={3} className="group-start text-center">
                  {nameOf(id)}
                </th>
              ))}
              <th scope="col" className="group-start">Kết quả</th>
              {shownGroups.map((g) => (
                <th key={`g-${g.id}`} scope="col">
                  Kết quả · {g.name}
                </th>
              ))}
            </tr>
            {shownIds.length > 0 && (
              <tr>
                <th className="row-number" />
                <th />
                <th />
                {shownIds.map((id) => [
                  <th key={`${id}-l`} scope="col" className="numeric group-start">
                    {left.code}
                  </th>,
                  <th key={`${id}-r`} scope="col" className="numeric">
                    {right.code}
                  </th>,
                  <th key={`${id}-d`} scope="col" className="numeric">
                    Chênh lệch
                  </th>,
                ])}
                <th className="group-start" />
                {shownGroups.map((g) => (
                  <th key={`g2-${g.id}`} />
                ))}
              </tr>
            )}
          </thead>
          {view.items.map((item) => {
            const row = rows[item.index];
            const id = row.key.join("\u0001");
            const toggle = () => setOpen(open === id ? null : id);
            return (
              <tbody key={id}>
                <tr
                  className="is-clickable"
                  tabIndex={0}
                  aria-expanded={open === id}
                  data-testid="result-row"
                  onClick={toggle}
                  onKeyDown={onActivate(toggle)}
                >
                  <RowNumber value={item.index + 1} />
                  <td>
                    <CopyCode value={row.key.join(" · ")} />
                    {isDuplicate(row) && (
                      <>
                        {" "}
                        <Badge tone="warn">mã lặp</Badge>
                      </>
                    )}
                  </td>
                  {/* One line: a narrow pane must not break the file name word by word. */}
                  <td className="whitespace-nowrap">{presenceLabel(row, left.code, right.code)}</td>
                  {shownComparisons(row, filter).map((c) => {
                    const mark = truthMark(c.truth);
                    const tone = `numeric result-cell result-${mark.tone}`;
                    return [
                      <td key={`${c.id}-l`} className={`${tone} group-start`}>
                        {cellText(c.left)}
                      </td>,
                      <td key={`${c.id}-r`} className={tone}>
                        {cellText(c.right)}
                      </td>,
                      <td key={`${c.id}-d`} className={tone} data-testid="result-mark">
                        <MarkSymbol mark={mark} /> {c.difference === null ? "" : signedCellText(c.difference).text}
                      </td>,
                    ];
                  })}
                  <td className="group-start">
                    <Badge tone={OUTCOME[row.outcome].tone}>{OUTCOME[row.outcome].label}</Badge>
                  </td>
                  {shownGroups.map((g) => {
                    const outcome = row.groups?.find((r) => r.id === g.id)?.outcome;
                    return (
                      <td key={`g-${g.id}`} data-testid="group-outcome">
                        {outcome ? <Badge tone={OUTCOME[outcome].tone}>{OUTCOME[outcome].label}</Badge> : "—"}
                      </td>
                    );
                  })}
                </tr>
                {open === id && (
                  <tr className="result-sources">
                    <td colSpan={width} data-testid="result-sources">
                      <ul>
                        <li>
                          {left.code}: {sourceLine({ fileName: left.fileName, files: left.files, sheet: left.sheet, rows: row.left_rows })}
                        </li>
                        <li>
                          {right.code}:{" "}
                          {sourceLine({ fileName: right.fileName, files: right.files, sheet: right.sheet, rows: row.right_rows })}
                        </li>
                      </ul>
                    </td>
                  </tr>
                )}
              </tbody>
            );
          })}
        </table>
        {rows.length === 0 && <p className="muted">Không có mã nào theo bộ lọc này.</p>}
      </div>
      {view.footer}
    </div>
  );
}

/**
 * WF-093: one row per order of a check: ✓ / ✗ / ?, the failing rules with
 * their messages, the severity; a row opens its source rows.
 */
export function CheckResultTable({ items }: { items: CheckItem[] }) {
  const [flaggedOnly, setFlaggedOnly] = useState(false);
  const [open, setOpen] = useState<number | null>(null);
  const flagged = items.filter((item) => item.severity !== null).length;
  const [query, setQuery] = useState("");
  const rows = (flaggedOnly ? items.filter((item) => item.severity !== null) : items).filter((item) =>
    matchesSearch(query, [item.label, ...item.failed.flatMap((f) => [f.name, f.message])]),
  );
  const truthNames = items[0]?.truths?.map((t) => t.name) ?? [];
  const view = usePagedRows(rows.length);
  return (
    <div className="result-table">
      <div className="table-tools">
        <SearchBox
          value={query}
          onChange={(next) => {
            setQuery(next);
            setOpen(null);
          }}
          label="Tìm trong bảng kết quả"
          placeholder="Tìm mã đơn, luật…"
        />
        <FilterMenu active={flaggedOnly ? 1 : 0}>
          <FilterSwitch
            label={`Chỉ đơn cần kiểm tra (${formatNumber(flagged)})`}
            checked={flaggedOnly}
            onChange={setFlaggedOnly}
          />
        </FilterMenu>
      </div>
      <div className="table-frame">
        <table>
          <caption className="sr-only">Kết quả kiểm tra theo đơn; bấm một dòng để xem dòng nguồn</caption>
          <thead>
            <tr>
              <RowNumberHead />
              <th scope="col">Mã chứng từ</th>
              <th scope="col">Dòng</th>
              {truthNames.map((name) => (
                <th key={name} scope="col">
                  {name}
                </th>
              ))}
              <th scope="col">Kết quả</th>
              <th scope="col">Luật không đạt</th>
              <th scope="col">Mức độ</th>
            </tr>
          </thead>
          {view.items.map(({ index }) => {
            const item = rows[index];
            const mark = checkMark(item.outcome, item.severity);
            const toggle = () => setOpen(open === index ? null : index);
            return (
              <tbody key={`${item.label}-${index}`}>
                <tr
                  className="is-clickable"
                  tabIndex={0}
                  aria-expanded={open === index}
                  data-testid="check-row"
                  onClick={toggle}
                  onKeyDown={onActivate(toggle)}
                >
                  <RowNumber value={index + 1} />
                  <td>
                    <CopyCode value={splitRecord(item.label).code ?? "—"} />
                  </td>
                  <BlamedRows record={item.label} rowsText={item.rowsText} />
                  {(item.truths ?? []).map((t) => (
                    <td key={t.name} className={t.mark ? `result-cell result-${t.mark.tone}` : undefined}>
                      {t.mark ? <MarkSymbol mark={t.mark} /> : t.text}
                    </td>
                  ))}
                  <td className={`result-cell result-${mark.tone}`}>
                    <MarkSymbol mark={mark} /> {mark.label}
                  </td>
                  <td>
                    {item.failed.length === 0 ? (
                      "—"
                    ) : (
                      <ul className="result-rules">
                        {item.failed.map((rule, i) => (
                          <li key={i}>
                            {rule.name && <strong>{rule.name}: </strong>}
                            {rule.message}
                          </li>
                        ))}
                      </ul>
                    )}
                  </td>
                  <td>
                    {item.severity ? (
                      <Badge tone={severityTone(item.severity)}>{severityLabels[item.severity]}</Badge>
                    ) : (
                      "—"
                    )}
                  </td>
                </tr>
                {open === index && (
                  <tr className="result-sources">
                    <td colSpan={6 + truthNames.length} data-testid="result-sources">
                      {item.sources.length === 0 ? (
                        "Không có dòng nguồn."
                      ) : (
                        <ul>
                          {item.sources.map((source, i) => (
                            <li key={i}>{sourceLine(source)}</li>
                          ))}
                        </ul>
                      )}
                    </td>
                  </tr>
                )}
              </tbody>
            );
          })}
        </table>
        {rows.length === 0 && <p className="muted">Không có đơn nào theo bộ lọc này.</p>}
      </div>
      {view.footer}
    </div>
  );
}

/** A stored run's reconciliation tables (WF-093), or those of `step`; none for a run stored before WF-093. */
export function RunResultTables({ runId, step }: { runId: string; step?: StepFilter }) {
  const [results, setResults] = useState<RunResults | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let cancelled = false;
    setResults(null);
    loadRunResults(runId)
      .then((next) => !cancelled && setResults(next))
      .catch((cause) => !cancelled && setError(errorMessage(cause)));
    return () => {
      cancelled = true;
    };
  }, [runId]);

  if (error) {
    return <Alert className="mt-4" variant="destructive"><AlertDescription>{error}</AlertDescription></Alert>;
  }
  // The findings have a table of their own; here only the reconciliation tables.
  return results ? <ResultTables results={{ ...results, checks: [] }} step={step} /> : null;
}

/** CR-022: one step's share of the results: its table and its findings. */
export interface StepFilter {
  nodeId: string;
  ruleCodes: string[];
}

/**
 * The result tables of a run, stored or trial: every reconciliation table
 * and the checks by order, or only those of `step`. With more than one table
 * a filter picks the ones shown; it hides them only, until the run is closed.
 */
export function ResultTables({
  results,
  step,
}: {
  results: RunResults;
  step?: StepFilter;
}) {
  const [hidden, setHidden] = useState<ReadonlySet<string>>(new Set());
  const reconciles = step ? results.reconciles.filter((t) => t.nodeId === step.nodeId) : results.reconciles;
  const own = step ? results.checks.filter((c) => step.ruleCodes.includes(c.ruleCode)) : results.checks;
  const checks = useMemo(
    () =>
      groupChecks(
        own.map((check) => ({
          label: check.record ?? "—",
          rowsText: check.rowsText,
          outcome: check.outcome,
          severity: check.severity,
          failed:
            check.failedRules.length > 0
              ? check.failedRules.map((rule) => ({ name: rule.name, message: rule.message }))
              : [{ name: check.title, message: check.message }],
          sources: check.sources,
        })),
      ),
    [own],
  );

  const tables = [
    ...reconciles.map((stored) => ({
      id: stored.nodeId,
      label: `Đối soát ${stored.left.name} ↔ ${stored.right.name} · ${stored.setKey}`,
    })),
    ...(checks.length > 0 ? [{ id: "checks", label: "Kiểm tra: đơn cần kiểm tra" }] : []),
  ];
  if (tables.length === 0) {
    return null;
  }
  const shows = (id: string) => !hidden.has(id);
  const hiddenCount = tables.filter((table) => hidden.has(table.id)).length;
  return (
    <section className="run-results" aria-labelledby="run-results-title">
      <div className="flex items-center justify-between gap-3">
        <h3 id="run-results-title">{results.checks.length > 0 ? "Bảng kết quả theo đơn" : "Bảng đối soát"}</h3>
        {tables.length > 1 && (
          <div className="flex items-center gap-2">
            {hiddenCount > 0 && <span className="muted">Đang ẩn {hiddenCount} bảng</span>}
            <FilterMenu
              label="Chọn bảng hiển thị"
              active={hiddenCount}
              className="w-[min(420px,calc(100vw-48px))]"
            >
              {tables.map((table) => (
                <FilterSwitch
                  key={table.id}
                  label={table.label}
                  checked={shows(table.id)}
                  onChange={(on) =>
                    setHidden((current) => {
                      const next = new Set(current);
                      if (on) {
                        next.delete(table.id);
                      } else {
                        next.add(table.id);
                      }
                      return next;
                    })
                  }
                />
              ))}
            </FilterMenu>
          </div>
        )}
      </div>
      {reconciles.filter((stored) => shows(stored.nodeId)).map((stored) => (
        <div key={stored.nodeId} data-testid="run-reconcile">
          <h4 className="reconcile-heading">
            Đối soát {stored.left.name} ↔ {stored.right.name} · {stored.setKey} v{stored.setVersion}
          </h4>
          <ReconcileResultTable
            table={stored.table}
            left={{ code: stored.left.name, fileName: stored.left.fileName, files: stored.left.files, sheet: stored.left.sheet }}
            right={{ code: stored.right.name, fileName: stored.right.fileName, files: stored.right.files, sheet: stored.right.sheet }}
          />
        </div>
      ))}
      {checks.length > 0 && shows("checks") && (
        <div data-testid="run-checks">
          <h4 className="reconcile-heading">Kiểm tra: đơn cần kiểm tra</h4>
          <CheckResultTable items={checks} />
        </div>
      )}
    </section>
  );
}
