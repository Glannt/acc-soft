import { CodeXml } from "lucide-react";
import { useCallback, useState } from "react";

import { canUseTechnicalView } from "../lib/plainWorkflow";
import { useLicense } from "../lib/useLicense";
import { Toggle } from "./ui/toggle";
import { Tooltip, TooltipContent, TooltipTrigger } from "./ui/tooltip";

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
  const allowed = canUseTechnicalView(useLicense().view);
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
    <Tooltip>
      <TooltipTrigger asChild>
      <Toggle variant="outline" pressed={on} onPressedChange={onChange}>
        <CodeXml size={15} aria-hidden />
        Kỹ thuật{on ? ": bật" : ""}
      </Toggle>
      </TooltipTrigger>
      <TooltipContent>{on ? "Ẩn mã bước, mã lỗi và các ký hiệu" : "Hiện mã bước, tên cổng, mã lỗi và các ký hiệu"}</TooltipContent>
    </Tooltip>
  );
}
