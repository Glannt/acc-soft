import { CheckIcon, ClipboardIcon } from "lucide-react";
import { useEffect, useState } from "react";

import { toast } from "sonner";
import { InputGroupButton } from "./ui/input-group";

/** A code (mã đơn, mã phiếu) with a button that copies it. The row under it is often clickable, so the button keeps its events. */
export function CopyCode({ value }: { value: string }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) {
      return;
    }
    const timer = setTimeout(() => setCopied(false), 1500);
    return () => clearTimeout(timer);
  }, [copied]);
  // A record without a code is named by its row ("Dòng 12"): nothing to copy.
  if (!value || value === "—" || /^Dòng \d+$/.test(value)) {
    return <>{value}</>;
  }
  const label = copied ? `Đã sao chép ${value}` : `Sao chép ${value}`;
  return (
    <span className="inline-flex items-center gap-1 whitespace-nowrap">
      {value}
      <InputGroupButton
        size="icon-xs"
        className="text-muted-foreground"
        aria-label={label}
        title={label}
        onKeyDown={(event) => event.stopPropagation()}
        onClick={async (event) => {
          event.stopPropagation();
          try {
            await navigator.clipboard.writeText(value);
            setCopied(true);
          } catch {
            toast.error("Không sao chép được. Chọn mã rồi nhấn Ctrl+C.");
          }
        }}
      >
        {copied ? <CheckIcon aria-hidden className="text-in-text" /> : <ClipboardIcon aria-hidden />}
      </InputGroupButton>
    </span>
  );
}
