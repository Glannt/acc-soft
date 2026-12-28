import { useState } from "react";

import type { Picks, StepConflict } from "../lib/combine";
import { idOf, pickForRest, subjectName } from "../lib/combine";
import { formatDate, formatNumber } from "../lib/format";
import { ModalBody, ModalCloseButton, ModalContent, ModalFooter, ModalHeader } from "./Modal";
import { TablePager } from "./TablePager";
import { Button } from "./ui/button";
import { Dialog, DialogTitle } from "./ui/dialog";

/** Orders shown at a time. */
const PER_PAGE = 10;

/**
 * CMB-003 (CR-047 §2.4): an order is in several files with different content;
 * the user picks the file to use. No file is suggested or picked beforehand.
 */
export function ConflictModal({
  conflicts,
  picks: before,
  onRun,
  onClose,
}: {
  conflicts: StepConflict[];
  picks: Picks;
  onRun: (picks: Picks) => void;
  onClose: () => void;
}) {
  const [picks, setPicks] = useState(before);
  const [page, setPage] = useState(0);
  const done = conflicts.filter((c) => picks[idOf(c)]).length;
  const pages = Math.ceil(conflicts.length / PER_PAGE);
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <ModalContent className="sm:max-w-[1100px]">
        <ModalHeader>
          <div>
            <DialogTitle>Chọn tệp cho đơn trùng khác nội dung</DialogTitle>
            <p className="finding-sub">
              {formatNumber(conflicts.length)} đơn có ở nhiều tệp nhưng khác nội dung. Chọn tệp để dùng cho mỗi đơn.
            </p>
          </div>
          <ModalCloseButton label="Quay lại hộp chạy" />
        </ModalHeader>
        <ModalBody>
          {conflicts.slice(page * PER_PAGE, (page + 1) * PER_PAGE).map((conflict) => (
            <Order
              key={idOf(conflict)}
              conflict={conflict}
              picked={picks[idOf(conflict)]}
              onPick={(sha256) => setPicks((current) => ({ ...current, [idOf(conflict)]: sha256 }))}
              onRest={conflicts.length - done > 0 ? (sha256) => setPicks((current) => pickForRest(conflicts, current, sha256)) : undefined}
            />
          ))}
          {pages > 1 && <TablePager page={page} pageCount={pages} onChange={setPage} label="Phân trang đơn trùng" />}
        </ModalBody>
        <ModalFooter>
          <Button variant="outline" onClick={onClose}>
            Quay lại
          </Button>
          <span className="finding-sub dialog-foot-note" role="status">
            Đã chọn {formatNumber(done)}/{formatNumber(conflicts.length)}
          </span>
          <Button disabled={done < conflicts.length} onClick={() => onRun(picks)}>
            Dùng tệp đã chọn và chạy
          </Button>
        </ModalFooter>
      </ModalContent>
    </Dialog>
  );
}

function Order({
  conflict,
  picked,
  onPick,
  onRest,
}: {
  conflict: StepConflict;
  picked: string | undefined;
  onPick: (sha256: string) => void;
  onRest?: (sha256: string) => void;
}) {
  const [whole, setWhole] = useState(false);
  const name = subjectName(conflict.subject, conflict.key);
  const shown = conflict.columns.map((column, index) => ({ ...column, index })).filter((c) => whole || c.differs);
  return (
    <fieldset className="combine-order" aria-label={name}>
      <legend>
        <strong>{name}</strong>
        {conflict.subject === "ORDER" && conflict.day && <span className="muted"> · {formatDate(conflict.day)}</span>}
      </legend>
      <div className="combine-files">
        {conflict.files.map((file) => {
          const rows = file.rows.filter((row) => whole || !row.same);
          return (
            <div key={file.sha256} className={picked === file.sha256 ? "is-picked" : undefined}>
              <label>
                <input type="radio" name={idOf(conflict)} checked={picked === file.sha256} onChange={() => onPick(file.sha256)} />{" "}
                <strong>{file.fileName}</strong> <span className="muted">· {formatNumber(file.total)} dòng{file.rows.length > 0 && file.rows.length < file.total && `, hiện ${formatNumber(file.rows.length)}`}</span>
              </label>
              {conflict.columns.length > 0 && (
                <div className="table-frame">
                  <table>
                    <thead>
                      <tr>
                        <th scope="col">Dòng</th>
                        {shown.map((c) => (
                          <th key={c.index} scope="col">
                            {c.differs && "≠ "}
                            {c.label}
                          </th>
                        ))}
                      </tr>
                    </thead>
                    <tbody>
                      {rows.map((row) => (
                        <tr key={row.row}>
                          <td>{row.row}</td>
                          {shown.map((c) => (
                            <td key={c.index}>{row.cells[c.index] ?? "—"}</td>
                          ))}
                        </tr>
                      ))}
                      {rows.length === 0 && (
                        <tr>
                          <td colSpan={shown.length + 1}>Mọi dòng ở tệp này đều có ở tệp kia.</td>
                        </tr>
                      )}
                    </tbody>
                  </table>
                </div>
              )}
              {picked === file.sha256 && onRest && (
                <button type="button" className="link-button" onClick={() => onRest(file.sha256)}>
                  Dùng tệp này cho các đơn còn lại
                </button>
              )}
            </div>
          );
        })}
      </div>
      {conflict.columns.length > 0 && (
        <button type="button" className="link-button" aria-expanded={whole} onClick={() => setWhole(!whole)}>
          {whole ? "Chỉ xem chỗ khác nhau" : "Xem cả đơn"}
        </button>
      )}
    </fieldset>
  );
}
