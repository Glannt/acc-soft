import type { ComponentProps } from "react";

import { cn } from "@/lib/utils";

// shortcut: a two-entry map instead of class-variance-authority (CR-012 §3); add cva when a third axis appears.
const variants = {
  primary:
    "border-blue bg-blue text-white enabled:hover:border-blue-deep enabled:hover:bg-blue-deep",
  secondary: "border-line-strong bg-surface text-navy enabled:hover:border-neutral enabled:hover:bg-surface-sunken",
} as const;

/** shadcn/ui-style button in the app's palette (CR-012, WF-117; CR-015, WF-131); replaces `.button`. */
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
        "inline-flex cursor-pointer items-center justify-center gap-2 rounded-md border px-4 py-2 font-[inherit] text-[13.5px] font-semibold transition-[background-color,border-color,transform] duration-150 enabled:active:translate-y-px disabled:cursor-not-allowed disabled:opacity-40",
        variants[variant],
        className,
      )}
      {...props}
    />
  );
}
