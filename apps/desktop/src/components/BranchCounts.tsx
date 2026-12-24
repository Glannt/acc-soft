import { formatNumber } from "../lib/format";
import { INSUFFICIENT_PORT } from "../lib/classify";
import type { RunBranch } from "../types";
import { Badge } from "./Badge";

/** CR-044 §5: how many rows each output of a "Phân loại" step got, undecided ones marked. */
export function BranchCounts({ branches }: { branches?: RunBranch[] }) {
  if (!branches || branches.length === 0) {
    return null;
  }
  return (
    <section aria-label="Số dòng mỗi nhánh">
      <h4 className="run-diagram-title">Số dòng mỗi nhánh</h4>
      <ul className="wf-summary-list">
        {branches.map((branch) => (
          <li key={branch.port}>
            {branch.label}:{" "}
            {branch.port === INSUFFICIENT_PORT && branch.records > 0 ? (
              <Badge tone="warn">{formatNumber(branch.records)} dòng cần kiểm tra</Badge>
            ) : (
              <strong>{formatNumber(branch.records)}</strong>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}
