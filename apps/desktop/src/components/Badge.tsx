import { CircleX } from "lucide-react";
import type { ReactNode } from "react";

import type { Tone } from "../lib/format";
import { cn } from "@/lib/utils";
import { Badge as UiBadge } from "./ui/badge";

// CR-015 §2.1: tones by meaning; text colours use the darker -text shade for 4.5:1.
const tones: Record<Tone, string> = {
  neutral: "border-line bg-surface-sunken text-navy-soft",
  info: "border-blue-line bg-blue-wash text-blue-deep",
  ok: "border-in-line bg-in-wash text-in-text",
  warn: "border-warn-line bg-warn-wash text-warn-text",
  error: "border-out-line bg-out-wash text-out-text",
  muted: "border-line bg-transparent text-neutral",
};

interface BadgeProps {
  tone?: Tone;
  className?: string;
  title?: string;
  children: ReactNode;
}

/** A status pill (CR-012, WF-117; CR-015, WF-131) on the stock shadcn Badge (CR-032): tones by meaning. */
export function Badge({ tone = "neutral", className, title, children }: BadgeProps) {
  return (
    <UiBadge variant="outline" title={title} className={cn("text-[11.5px] font-semibold", tones[tone], className)}>
      {/* CR-015 §2.1: an error is never told by red alone. */}
      {tone === "error" && <CircleX size={11} strokeWidth={2.5} aria-hidden className="shrink-0" />}
      {children}
    </UiBadge>
  );
}
