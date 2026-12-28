import { formatNumber } from "../lib/format";
import { INSUFFICIENT_PORT, UNDECIDED_KEYS_PORT, unitOf } from "../lib/classify";
import type { RunBranch } from "../types";
import { Badge } from "./Badge";

/** CR-044 §5: how many rows each output of a "Phân loại" step got, or how the groups of a "Kiểm tra" step went, or the keys an "Đối soát" step could not compare; undecided ones marked. */
export function BranchCounts({ branches }: { branches?: RunBranch[] }) {
  if (!branches || branches.length === 0) {
    return null;
  }
  const unit = unitOf(branches);
  const title = { nhóm: "Kết quả theo nhóm", dòng: "Số dòng mỗi nhánh", mã: "Mã không so được" }[unit];
  return (
    <section aria-label={title}>
      <h4 className="run-diagram-title">{title}</h4>
      <ul className="wf-summary-list">
        {branches.map((branch) => (
          <li key={branch.port}>
            {branch.label}:{" "}
            {(branch.port === INSUFFICIENT_PORT || branch.port === UNDECIDED_KEYS_PORT) && branch.records > 0 ? (
              <Badge tone="warn">{formatNumber(branch.records)} {unit} cần kiểm tra</Badge>
            ) : (
              <strong>{formatNumber(branch.records)}</strong>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}
