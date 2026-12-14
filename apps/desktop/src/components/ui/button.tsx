import { cva } from "class-variance-authority";
import type { VariantProps } from "class-variance-authority";
import { Slot } from "radix-ui";
import type { ComponentProps } from "react";

import { cn } from "@/lib/utils";

/**
 * shadcn/ui button (cva) in the app's palette (CR-012, WF-117; CR-015, WF-131).
 * `primary` / `secondary` are the house variants (default `secondary`); the
 * other variants and sizes are shadcn's, for the generated ui/* components.
 */
const buttonVariants = cva(
  "inline-flex shrink-0 cursor-pointer items-center justify-center gap-2 rounded-md border font-[inherit] text-[13.5px] font-semibold whitespace-nowrap transition-[background-color,border-color,transform] duration-150 outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 enabled:active:translate-y-px disabled:cursor-not-allowed disabled:opacity-40 [&_svg]:pointer-events-none [&_svg]:shrink-0",
  {
    variants: {
      variant: {
        primary: "border-blue bg-blue text-white enabled:hover:border-blue-deep enabled:hover:bg-blue-deep",
        secondary:
          "border-line-strong bg-surface text-navy enabled:hover:border-neutral enabled:hover:bg-surface-sunken",
        default: "border-blue bg-blue text-white enabled:hover:border-blue-deep enabled:hover:bg-blue-deep",
        destructive: "border-out-text bg-out-text text-white enabled:hover:bg-out",
        outline: "border-line-strong bg-surface text-navy enabled:hover:bg-surface-sunken",
        ghost: "border-transparent bg-transparent text-navy enabled:hover:bg-surface-sunken",
        link: "border-transparent bg-transparent text-blue underline-offset-4 enabled:hover:underline",
      },
      size: {
        default: "px-4 py-2",
        xs: "h-6 gap-1 px-2 text-xs",
        sm: "h-8 gap-1.5 px-3",
        lg: "h-10 px-6",
        icon: "size-9 p-0",
        "icon-xs": "size-6 p-0",
        "icon-sm": "size-8 p-0",
        "icon-lg": "size-10 p-0",
      },
    },
    defaultVariants: { variant: "secondary", size: "default" },
  },
);

export function Button({
  variant,
  size,
  asChild = false,
  className,
  type = "button",
  ...props
}: ComponentProps<"button"> & VariantProps<typeof buttonVariants> & { asChild?: boolean }) {
  const Comp = asChild ? Slot.Root : "button";
  return (
    <Comp
      type={asChild ? undefined : type}
      data-slot="button"
      className={cn(buttonVariants({ variant, size }), className)}
      {...props}
    />
  );
}

export { buttonVariants };
