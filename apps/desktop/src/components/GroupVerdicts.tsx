import { useState } from "react";

import { formatNumber } from "../lib/format";
import { checkMark } from "../lib/resultTable";
import type { GroupVerdict } from "../lib/rowGroups";
import { matchesSearch } from "../lib/search";
import { PAGE_SIZE, pageLabel } from "../lib/sourceRows";
import { CopyCode } from "./CopyCode";
import { FilterMenu, FilterSwitch } from "./FilterMenu";
import { SearchBox } from "./SearchBox";
import { TablePager } from "./TablePager";

/** The last result of a run: every group its checks judged, passed ones too. */
export function GroupVerdicts({
  verdicts,
  counts,
  stepName,
}: {
  verdicts: GroupVerdict[];
  /** Of the whole run; `verdicts` holds the first groups of each step. */
  counts: { passed: number; notPassed: number };
  stepName: (nodeId: string) => string;
}) {
  const [query, setQuery] = useState("");
  const [openOnly, setOpenOnly] = useState(false);
  const [page, setPage] = useState(0);
  const notPassed = verdicts.filter((v) => v.result.outcome !== "NO_MATCH");
  const found = (openOnly ? notPassed : verdicts).filter((v) => matchesSearch(query, [v.name, stepName(v.nodeId), ...v.messages]));
  const shown = found.slice(page * PAGE_SIZE, (page + 1) * PAGE_SIZE);
  return (
    <section aria-label="Kết quả từng nhóm">
      <h4 className="run-diagram-title">
        Kết quả từng nhóm: {formatNumber(counts.passed)} đạt · {formatNumber(counts.notPassed)} chưa đạt
      </h4>
      {counts.passed + counts.notPassed > verdicts.length && (
        <p className="finding-sub">
          Chỉ hiện {formatNumber(verdicts.length)}/{formatNumber(counts.passed + counts.notPassed)} nhóm, nhóm chưa đạt được chọn trước.
        </p>
      )}
      <div className="table-tools">
        <SearchBox
          value={query}
          onChange={(next) => {
            setQuery(next);
            setPage(0);
          }}
          label="Tìm trong kết quả cuối"
          placeholder="Tìm mã, bước, nội dung…"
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
          <caption className="sr-only">Kết quả của mọi nhóm đã kiểm tra</caption>
          <thead>
            <tr>
              <th scope="col">Kết quả</th>
              <th scope="col">Nhóm</th>
              <th scope="col">Bước kiểm tra</th>
              <th scope="col">Nội dung</th>
            </tr>
          </thead>
          <tbody>
            {shown.map((verdict, index) => {
              const mark = checkMark(verdict.result.outcome, verdict.result.severity);
              return (
                <tr key={index}>
                  <td className={`result-cell result-${mark.tone}`}>
                    {mark.symbol} {mark.label}
                  </td>
                  <td className="nowrap">
                    <CopyCode value={verdict.name} />
                  </td>
                  <td>{stepName(verdict.nodeId)}</td>
                  <td>{verdict.messages.join(" · ") || "—"}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      <div className="table-pager">
        <span className="muted">{pageLabel(page * PAGE_SIZE, shown.length, found.length)}</span>
        <TablePager page={page} pageCount={Math.ceil(found.length / PAGE_SIZE)} onChange={setPage} label="Phân trang kết quả cuối" />
      </div>
    </section>
  );
}
