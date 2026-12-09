import { Popover as PopoverPrimitive } from "radix-ui";
import type { ComponentProps } from "react";
import { cn } from "../../lib/utils";

/**
 * shadcn/ui-style popover on Radix (CR-012, WF-121). Non-modal: the canvas
 * under it stays usable; Esc and a click outside close it, focus goes back to
 * the trigger. Not portalled, so it sits inside the stage it belongs to.
 */
export const Popover = PopoverPrimitive.Root;
export const PopoverTrigger = PopoverPrimitive.Trigger;
export const PopoverAnchor = PopoverPrimitive.Anchor;
export const PopoverClose = PopoverPrimitive.Close;

export function PopoverContent({ className, ...props }: ComponentProps<typeof PopoverPrimitive.Content>) {
  return (
    <PopoverPrimitive.Content
      sideOffset={8}
      collisionPadding={8}
      className={cn(
        "relative z-30 max-h-[min(520px,var(--radix-popover-content-available-height))] w-[min(420px,calc(100vw-48px))] overflow-y-auto rounded-md border border-rule-strong bg-paper-raised px-[18px] py-4 text-[13px] shadow-(--shadow)",
        className,
      )}
      {...props}
    />
  );
}
