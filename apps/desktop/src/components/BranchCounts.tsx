import { formatNumber } from "../lib/format";
import { INSUFFICIENT_PORT, countsGroups } from "../lib/classify";
import type { RunBranch } from "../types";
import { Badge } from "./Badge";

/** CR-044 §5: how many rows each output of a "Phân loại" step got, or how the groups of a "Kiểm tra" step went; undecided ones marked. */
export function BranchCounts({ branches }: { branches?: RunBranch[] }) {
  if (!branches || branches.length === 0) {
    return null;
  }
  const groups = countsGroups(branches);
  const title = groups ? "Kết quả theo nhóm" : "Số dòng mỗi nhánh";
  return (
    <section aria-label={title}>
      <h4 className="run-diagram-title">{title}</h4>
      <ul className="wf-summary-list">
        {branches.map((branch) => (
          <li key={branch.port}>
            {branch.label}:{" "}
            {branch.port === INSUFFICIENT_PORT && branch.records > 0 ? (
              <Badge tone="warn">{formatNumber(branch.records)} {groups ? "nhóm" : "dòng"} cần kiểm tra</Badge>
            ) : (
              <strong>{formatNumber(branch.records)}</strong>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}
