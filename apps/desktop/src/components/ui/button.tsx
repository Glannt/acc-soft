import type { ComponentProps } from "react";

import { cn } from "@/lib/utils";

// shortcut: a two-entry map instead of class-variance-authority (CR-012 §3); add cva when a third axis appears.
const variants = {
  primary:
    "border-accent-deep bg-accent text-[#fff8ed] shadow-[inset_0_1px_0_rgba(255,255,255,0.18),0_12px_22px_-18px_var(--accent-deep)] enabled:hover:bg-accent-deep",
  secondary: "border-rule-strong bg-transparent text-ink enabled:hover:border-ink-faint enabled:hover:bg-paper",
} as const;

/** shadcn/ui-style button in the app's palette (CR-012, WF-117); replaces `.button`. */
export function Button({
  variant = "secondary",
  className,
  type = "button",
  ...props
}: ComponentProps<"button"> & { variant?: keyof typeof variants }) {
  return (
    <button
      type={type}
      className={cn(
        "inline-flex cursor-pointer items-center justify-center gap-2 rounded-[3px] border px-[18px] py-[11px] font-[inherit] text-[13.5px] font-[650] tracking-[0.01em] transition-[background-color,border-color,transform] duration-150 enabled:active:translate-y-px disabled:cursor-not-allowed disabled:opacity-40",
        variants[variant],
        className,
      )}
      {...props}
    />
  );
}
