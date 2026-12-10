import { useVirtualizer } from "@tanstack/react-virtual";
import { useEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent } from "react";

import { loadRunResults } from "../api";
import { severityLabels, severityTone } from "../lib/audit";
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
  presenceLabel,
  shownComparisons,
  sourceLine,
  truthMark,
} from "../lib/resultTable";
import type { CheckItem, Mark, ReconcileFilter } from "../lib/resultTable";
import type { ReconcileTableData, RunResults } from "../types";
import { Badge } from "./Badge";
import { Select } from "./Select";

/**
 * Every row stays reachable but only those near the view of the scrolling
 * `.table-frame` are drawn (WF-120, replaces the 500-row cap). Each row and
 * its opened source row form one `<tbody>`, measured together.
 */
function useVirtualRows(count: number) {
  const frame = useRef<HTMLDivElement>(null);
  const virtualizer = useVirtualizer({
    count,
    getScrollElement: () => frame.current,
    estimateSize: () => 41,
    overscan: 10,
    // `.table-frame` is at most 520 px high; draw a first screen before it is measured.
    initialRect: { width: 0, height: 520 },
  });
  const items = virtualizer.getVirtualItems();
  return {
    frame,
    items,
    measure: virtualizer.measureElement,
    before: items[0]?.start ?? 0,
    after: virtualizer.getTotalSize() - (items.at(-1)?.end ?? 0),
  };
}

/** Keeps the scroll height of the rows not drawn. */
function Spacer({ height, span }: { height: number; span: number }) {
  return height > 0 ? (
    <tbody aria-hidden="true">
      <tr>
        <td colSpan={span} style={{ height, padding: 0, border: 0 }} />
      </tr>
    </tbody>
  ) : null;
}

/** A side of the table: its short code / name, file and sheet. */
export interface TableSide {
  code: string;
  fileName: string;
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

function Toggle({ on, label, onClick }: { on: boolean; label: string; onClick: () => void }) {
  return (
    <button type="button" className={on ? "is-active" : undefined} aria-pressed={on} onClick={onClick}>
      {label}
    </button>
  );
}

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
  const shownIds = filter.comparison === null ? ids : [filter.comparison];
  const rows = useMemo(() => filterRows(table.rows, filter), [table, filter]);
  const counts = {
    mismatch: table.rows.filter((row) => isMismatch(row, filter.comparison)).length,
    oneSided: table.rows.filter((row) => row.presence !== "BOTH").length,
    duplicates: table.rows.filter(isDuplicate).length,
  };
  const set = (change: Partial<ReconcileFilter>) => setFilter((current) => ({ ...current, ...change }));
  const width = 3 + shownIds.length * 3;
  const view = useVirtualRows(rows.length);

  return (
    <div className="result-table">
      <p className="finding-sub" data-testid="mismatch-count">
        Đơn lệch (có ít nhất một ✗{filter.comparison ? ` ở “${filter.comparison}”` : ""}):{" "}
        {formatNumber(counts.mismatch)} / {formatNumber(table.rows.length)} mã
      </p>
      {(table.keyless_left.length > 0 || table.keyless_right.length > 0) && (
        <p className="finding-sub">
          Dòng trống hoặc không hợp lệ ở cột khóa, không ghép: {left.code} {formatNumber(table.keyless_left.length)} ·{" "}
          {right.code} {formatNumber(table.keyless_right.length)}.
        </p>
      )}
      <div className="data-toolbar">
        <div className="segmented" role="group" aria-label="Lọc bảng kết quả">
          <Toggle
            on={filter.mismatchOnly}
            label={`Chỉ đơn lệch (${formatNumber(counts.mismatch)})`}
            onClick={() => set({ mismatchOnly: !filter.mismatchOnly })}
          />
          <Toggle
            on={filter.oneSided}
            label={`Chỉ có ở một tệp (${formatNumber(counts.oneSided)})`}
            onClick={() => set({ oneSided: !filter.oneSided })}
          />
          <Toggle
            on={filter.duplicates}
            label={`Mã trùng (${formatNumber(counts.duplicates)})`}
            onClick={() => set({ duplicates: !filter.duplicates })}
          />
        </div>
        {ids.length > 1 && (
          <Select
            aria-label="Phép so"
            value={filter.comparison ?? ""}
            onChange={(event) => set({ comparison: event.target.value || null })}
          >
            <option value="">Mọi phép so</option>
            {ids.map((id) => (
              <option key={id} value={id}>
                {id}
              </option>
            ))}
          </Select>
        )}
      </div>
      <div className="table-frame" ref={view.frame}>
        <table>
          <caption className="sr-only">Bảng kết quả đối soát, mỗi mã một dòng; bấm một dòng để xem dòng nguồn</caption>
          <thead>
            <tr>
              <th scope="col">Mã</th>
              <th scope="col">Có ở</th>
              {shownIds.map((id) => (
                <th key={id} scope="colgroup" colSpan={3}>
                  {id}
                </th>
              ))}
              <th scope="col">Kết quả</th>
            </tr>
            {shownIds.length > 0 && (
              <tr>
                <th />
                <th />
                {shownIds.map((id) => [
                  <th key={`${id}-l`} scope="col" className="numeric">
                    {left.code}
                  </th>,
                  <th key={`${id}-r`} scope="col" className="numeric">
                    {right.code}
                  </th>,
                  <th key={`${id}-d`} scope="col" className="numeric">
                    Chênh lệch
                  </th>,
                ])}
                <th />
              </tr>
            )}
          </thead>
          <Spacer height={view.before} span={width} />
          {view.items.map((item) => {
            const row = rows[item.index];
            const id = row.key.join("\u0001");
            const toggle = () => setOpen(open === id ? null : id);
            return (
              <tbody key={id} data-index={item.index} ref={view.measure}>
                <tr
                  className="is-clickable"
                  tabIndex={0}
                  aria-expanded={open === id}
                  data-testid="result-row"
                  onClick={toggle}
                  onKeyDown={onActivate(toggle)}
                >
                  <td>
                    {row.key.join(" · ")}
                    {isDuplicate(row) && (
                      <>
                        {" "}
                        <Badge tone="warn">mã lặp</Badge>
                      </>
                    )}
                  </td>
                  <td>{presenceLabel(row, left.code, right.code)}</td>
                  {shownComparisons(row, filter).map((c) => {
                    const mark = truthMark(c.truth);
                    const tone = `numeric result-cell result-${mark.tone}`;
                    return [
                      <td key={`${c.id}-l`} className={tone}>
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
                  <td>
                    <Badge tone={OUTCOME[row.outcome].tone}>{OUTCOME[row.outcome].label}</Badge>
                  </td>
                </tr>
                {open === id && (
                  <tr className="result-sources">
                    <td colSpan={width} data-testid="result-sources">
                      <ul>
                        <li>
                          {left.code}: {sourceLine({ fileName: left.fileName, sheet: left.sheet, rows: row.left_rows })}
                        </li>
                        <li>
                          {right.code}:{" "}
                          {sourceLine({ fileName: right.fileName, sheet: right.sheet, rows: row.right_rows })}
                        </li>
                      </ul>
                    </td>
                  </tr>
                )}
              </tbody>
            );
          })}
          <Spacer height={view.after} span={width} />
        </table>
        {rows.length === 0 && <p className="muted">Không có mã nào theo bộ lọc này.</p>}
      </div>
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
  const rows = flaggedOnly ? items.filter((item) => item.severity !== null) : items;
  const truthNames = items[0]?.truths?.map((t) => t.name) ?? [];
  const view = useVirtualRows(rows.length);
  return (
    <div className="result-table">
      <div className="data-toolbar">
        <div className="segmented" role="group" aria-label="Lọc kết quả kiểm tra">
          <Toggle
            on={flaggedOnly}
            label={`Chỉ đơn cần kiểm tra (${formatNumber(flagged)})`}
            onClick={() => setFlaggedOnly(!flaggedOnly)}
          />
        </div>
      </div>
      <div className="table-frame" ref={view.frame}>
        <table>
          <caption className="sr-only">Kết quả kiểm tra theo đơn; bấm một dòng để xem dòng nguồn</caption>
          <thead>
            <tr>
              <th scope="col">Đơn / dòng</th>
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
          <Spacer height={view.before} span={4 + truthNames.length} />
          {view.items.map(({ index }) => {
            const item = rows[index];
            const mark = checkMark(item.outcome, item.severity);
            const toggle = () => setOpen(open === index ? null : index);
            return (
              <tbody key={`${item.label}-${index}`} data-index={index} ref={view.measure}>
                <tr
                  className="is-clickable"
                  tabIndex={0}
                  aria-expanded={open === index}
                  data-testid="check-row"
                  onClick={toggle}
                  onKeyDown={onActivate(toggle)}
                >
                  <td>{item.label}</td>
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
                    <td colSpan={4 + truthNames.length} data-testid="result-sources">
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
          <Spacer height={view.after} span={4 + truthNames.length} />
        </table>
        {rows.length === 0 && <p className="muted">Không có đơn nào theo bộ lọc này.</p>}
      </div>
    </div>
  );
}

/**
 * A stored run's result tables (WF-093): each stored reconciliation table
 * and the user checks by order. A run stored before WF-093 has none; its
 * findings below still show.
 */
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
    return <p className="notice notice-error">{error}</p>;
  }
  return results ? <ResultTables results={results} step={step} /> : null;
}

/** CR-022: one step's share of the results: its table and its findings. */
export interface StepFilter {
  nodeId: string;
  ruleCodes: string[];
}

/**
 * The result tables of a run, stored or trial: every reconciliation table
 * and the checks by order, or only those of `step`.
 */
export function ResultTables({ results, step }: { results: RunResults; step?: StepFilter }) {
  const reconciles = step ? results.reconciles.filter((t) => t.nodeId === step.nodeId) : results.reconciles;
  const own = step ? results.checks.filter((c) => step.ruleCodes.includes(c.ruleCode)) : results.checks;
  const checks = useMemo(
    () =>
      groupChecks(
        own.map((check) => ({
          label: check.record ?? "—",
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

  if (reconciles.length === 0 && checks.length === 0) {
    return null;
  }
  return (
    <section className="run-results" aria-labelledby="run-results-title">
      <h3 id="run-results-title">Bảng kết quả theo đơn</h3>
      {reconciles.map((stored) => (
        <div key={stored.nodeId} data-testid="run-reconcile">
          <h4 className="reconcile-heading">
            Đối soát {stored.left.name} ↔ {stored.right.name} · {stored.setKey} v{stored.setVersion}
          </h4>
          <ReconcileResultTable
            table={stored.table}
            left={{ code: stored.left.name, fileName: stored.left.fileName, sheet: stored.left.sheet }}
            right={{ code: stored.right.name, fileName: stored.right.fileName, sheet: stored.right.sheet }}
          />
        </div>
      ))}
      {checks.length > 0 && (
        <div data-testid="run-checks">
          <h4 className="reconcile-heading">Kiểm tra: đơn cần kiểm tra</h4>
          <CheckResultTable items={checks} />
        </div>
      )}
    </section>
  );
}
