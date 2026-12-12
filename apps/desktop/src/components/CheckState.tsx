import { CircleAlert, CircleCheck } from "lucide-react";

import { formatNumber } from "../lib/format";

/** WF-135 (CR-015 §3.3): a dialog's check state by its title; icon and words, not color alone. */
export function CheckState({ problems }: { problems: number }) {
  return problems === 0 ? (
    <span className="check-state is-ok" role="status">
      <CircleCheck size={14} aria-hidden />
      Hợp lệ
    </span>
  ) : (
    <span className="check-state is-bad" role="status">
      <CircleAlert size={14} aria-hidden />
      {formatNumber(problems)} lỗi
    </span>
  );
}
