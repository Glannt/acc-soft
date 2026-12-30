import { useState } from "react";

import { formatNumber } from "../lib/format";
import { checkMark } from "../lib/resultTable";
import { matchesSearch } from "../lib/search";
import { PAGE_SIZE, pageLabel } from "../lib/sourceRows";
import { groupLines, groupName as nameOf } from "../lib/rowGroups";
import type { CheckRecordResult, CheckTable, SourceRecord } from "../types";
import { RowsTable } from "./FileDetailModal";
import { FilterMenu, FilterSwitch } from "./FilterMenu";
import { OrderCard } from "./OrderCard";
import { RowNumber, RowNumberHead } from "./RowNumber";
import { SearchBox } from "./SearchBox";
import { TablePager } from "./TablePager";
import { Button } from "./ui/button";

/** CR-044 §5.2: the groups a "Kiểm tra" step judged, and the lines of the one opened. */
export function CheckGroups({ check, head }: { check: CheckTable; head: Set<string> }) {
  const [card, setCard] = useState<SourceRecord | null>(null);
  const [query, setQuery] = useState("");
  const [openOnly, setOpenOnly] = useState(false);
  const [page, setPage] = useState(0);
  const [picked, setPicked] = useState<CheckRecordResult | null>(null);
  const notPassed = check.results.filter((r) => r.outcome !== "NO_MATCH");
  const found = (openOnly ? notPassed : check.results).filter((r) => matchesSearch(query, [nameOf(r)]));
  const shown = found.slice(page * PAGE_SIZE, (page + 1) * PAGE_SIZE);
  const rows = check.input?.rows ?? [];
  // Only the first lines of a long table come with the run.
  const { lines, missing } = picked ? groupLines(picked, rows) : { lines: [], missing: 0 };
  return (
    <section aria-label="Các nhóm đã kiểm tra">
      <h4 className="run-diagram-title">Các nhóm đã kiểm tra</h4>
      <p className="finding-sub">
        {check.input && `Tệp ${check.input.fileName} · `}
        {formatNumber(check.total)} nhóm từ {formatNumber(check.input?.total ?? 0)} dòng
        {check.total > check.results.length && ` · hiện ${formatNumber(check.results.length)} nhóm đầu`}
      </p>
      <div className="table-tools">
        <SearchBox
          value={query}
          onChange={(next) => {
            setQuery(next);
            setPage(0);
          }}
          label="Tìm nhóm"
          placeholder="Tìm giá trị nhóm…"
        />
        <FilterMenu active={openOnly ? 1 : 0}>
          <FilterSwitch
            label={`Chỉ nhóm chưa đạt (${formatNumber(notPassed.length)})`}
            checked={openOnly}
            onChange={(on) => {
              setOpenOnly(on);
              setPage(0);
            }}
          />
        </FilterMenu>
      </div>
      <div className="table-frame">
        <table>
          <caption className="sr-only">Kết quả của từng nhóm</caption>
          <thead>
            <tr>
              <RowNumberHead />
              <th scope="col">Kết quả</th>
              <th scope="col">Nhóm</th>
              <th scope="col">Dòng đạt</th>
              <th scope="col">Chưa đủ dữ liệu</th>
              <th scope="col">
                <span className="sr-only">Xem dòng</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {shown.map((result, index) => {
              const mark = checkMark(result.outcome, result.severity);
              const count = (outcome: string) => (result.lines ?? []).filter((l) => l.outcome === outcome).length;
              return (
                <tr key={index}>
                  <RowNumber value={page * PAGE_SIZE + index + 1} />
                  <td className={`result-cell result-${mark.tone}`}>
                    {mark.symbol} {mark.label}
                  </td>
                  <td>{nameOf(result)}</td>
                  <td>
                    {formatNumber(count("NO_MATCH"))}/{formatNumber(result.lines?.length ?? 0)}
                  </td>
                  <td>{formatNumber(count("INSUFFICIENT_DATA"))}</td>
                  <td>
                    <Button
                      variant="outline"
                      size="sm"
                      aria-pressed={picked === result}
                      aria-label={`Xem dòng của nhóm ${nameOf(result)}`}
                      onClick={() => setPicked(picked === result ? null : result)}
                    >
                      Xem dòng
                    </Button>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      <div className="table-pager">
        <span className="muted">{pageLabel(page * PAGE_SIZE, shown.length, found.length)}</span>
        <TablePager page={page} pageCount={Math.ceil(found.length / PAGE_SIZE)} onChange={setPage} label="Phân trang nhóm" />
      </div>
      {picked && check.input && (
        <section aria-label={`Dòng của nhóm ${nameOf(picked)}`}>
          <h4 className="run-diagram-title">Dòng của nhóm {nameOf(picked)}</h4>
          {missing > 0 && (
            <p className="finding-sub">
              {formatNumber(missing)} dòng nằm ngoài {formatNumber(rows.length)} dòng đầu nên không hiện ở đây.
            </p>
          )}
          {/* shortcut: every line of the group at once, page it when groups get long */}
          <RowsTable
            columns={check.input.columns}
            files={check.input.files}
            rows={lines.map((line) => line.record)}
            marks={lines.map((line) => checkMark(line.outcome, line.severity))}
            caption="Các dòng của nhóm và kết quả từng dòng"
            onOpen={check.input.parts?.length ? setCard : undefined}
          />
        </section>
      )}
      {card && check.input && <OrderCard table={check.input} record={card} head={head} onClose={() => setCard(null)} />}
    </section>
  );
}
