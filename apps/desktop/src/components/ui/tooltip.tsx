import { Tooltip as TooltipPrimitive } from "radix-ui";
import type { ComponentProps, ReactNode } from "react";

import { cn } from "@/lib/utils";

export const TooltipProvider = TooltipPrimitive.Provider;
export const TooltipTrigger = TooltipPrimitive.Trigger;

/** shadcn/ui tooltip content in the app's palette. */
export function TooltipContent({ className, sideOffset = 6, ...props }: ComponentProps<typeof TooltipPrimitive.Content>) {
  return (
    <TooltipPrimitive.Portal>
      <TooltipPrimitive.Content
        sideOffset={sideOffset}
        className={cn("z-70 max-w-72 rounded-md bg-navy px-2.5 py-1.5 text-xs leading-snug text-white shadow-(--shadow)", className)}
        {...props}
      />
    </TooltipPrimitive.Portal>
  );
}

/**
 * shadcn/ui-style tooltip on Radix (CR-012, WF-117): shows on hover and on
 * keyboard focus, unlike `title`. With `content`, `children` is the trigger and
 * must be one element that takes a ref; without it, this is shadcn's Root.
 */
export function Tooltip({ content, children, ...props }: ComponentProps<typeof TooltipPrimitive.Root> & { content?: ReactNode }) {
  if (content === undefined) {
    return <TooltipPrimitive.Root {...props}>{children}</TooltipPrimitive.Root>;
  }
  return (
    <TooltipPrimitive.Provider delayDuration={400}>
      <TooltipPrimitive.Root {...props}>
        <TooltipPrimitive.Trigger asChild>{children}</TooltipPrimitive.Trigger>
        <TooltipContent>{content}</TooltipContent>
      </TooltipPrimitive.Root>
    </TooltipPrimitive.Provider>
  );
}
