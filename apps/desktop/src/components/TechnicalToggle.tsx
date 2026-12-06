import { useCallback, useState } from "react";

import { canUseTechnicalView } from "../lib/plainWorkflow";

const STORAGE_KEY = "acc.workflow.technical";

function readStored(): boolean {
  try {
    return window.localStorage.getItem(STORAGE_KEY) === "1";
  } catch {
    return false;
  }
}

/**
 * Whether codes (step ids, port names, error and rule codes, hashes) are
 * shown in the Quy trình tab (WF-FR-007). Off by default; remembered on this
 * machine. Always off when the user may not use the technical view.
 */
export function useTechnicalView(): { allowed: boolean; on: boolean; setOn: (on: boolean) => void } {
  const allowed = canUseTechnicalView();
  const [stored, setStored] = useState(readStored);
  const setOn = useCallback((on: boolean) => {
    setStored(on);
    try {
      window.localStorage.setItem(STORAGE_KEY, on ? "1" : "0");
    } catch {
      // Not remembered; the choice still applies until the app closes.
    }
  }, []);
  return { allowed, on: allowed && stored, setOn };
}

/** The "Kỹ thuật" button; renders nothing when the view is not allowed. */
export function TechnicalToggle({
  allowed,
  on,
  onChange,
}: {
  allowed: boolean;
  on: boolean;
  onChange: (on: boolean) => void;
}) {
  if (!allowed) {
    return null;
  }
  return (
    <button
      type="button"
      className={`button button-secondary wf-tech-toggle${on ? " is-on" : ""}`}
      aria-pressed={on}
      onClick={() => onChange(!on)}
      title={on ? "Ẩn mã bước, mã lỗi và các ký hiệu" : "Hiện mã bước, tên cổng, mã lỗi và các ký hiệu"}
    >
      <span className="wf-tech-mark" aria-hidden="true">
        {"</>"}
      </span>
      Kỹ thuật{on ? ": bật" : ""}
    </button>
  );
}

/** Menu icon: hamburger (three equal lines) when closed, "fries" when open. */
export function MenuIcon({ open }: { open: boolean }) {
  const widths = open ? [16, 10, 13] : [16, 16, 16];
  return (
    <svg width="18" height="14" viewBox="0 0 18 14" aria-hidden="true" className="wf-menu-icon">
      {widths.map((width, index) => (
        <rect key={index} x="1" y={1 + index * 5} width={width} height="2" rx="1" />
      ))}
    </svg>
  );
}
