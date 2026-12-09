import type { ReactNode } from "react";

import type { Tone } from "../lib/format";
import { cn } from "@/lib/utils";

const tones: Record<Tone, string> = {
  neutral: "border-rule bg-[#ece7db] text-ink-soft",
  accent: "border-[#dfc3ba] bg-accent-wash text-accent-deep",
  teal: "border-[#c3d8d2] bg-teal-wash text-teal",
  amber: "border-[#e5d2a8] bg-amber-wash text-amber",
  danger: "border-[#e4c4be] bg-danger-wash text-danger",
  muted: "border-rule bg-transparent text-ink-faint",
};

interface BadgeProps {
  tone?: Tone;
  className?: string;
  title?: string;
  children: ReactNode;
}

/** A small status pill (CR-012, WF-117); replaces `.badge`. */
export function Badge({ tone = "neutral", className, title, children }: BadgeProps) {
  return (
    <span
      title={title}
      className={cn(
        "inline-flex shrink-0 items-center whitespace-nowrap rounded-full border px-2 py-px text-[10.5px] font-[650] leading-[1.7] tracking-[0.03em]",
        tones[tone],
        className,
      )}
    >
      {children}
    </span>
  );
}
