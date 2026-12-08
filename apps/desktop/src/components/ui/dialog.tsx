import { X } from "lucide-react";
import { Dialog as DialogPrimitive } from "radix-ui";
import type { ComponentProps } from "react";

import { cn } from "@/lib/utils";

/**
 * shadcn/ui Dialog on Radix (CR-012), in the app's paper palette. Radix gives
 * the focus trap, Esc, focus return and `role="dialog"`; the title names it.
 */
export const Dialog = DialogPrimitive.Root;
export const DialogTitle = DialogPrimitive.Title;

/** The house Select keeps focus on its trigger and marks it expanded while its list is open. */
const selectListOpen = () => document.activeElement?.getAttribute("aria-expanded") === "true";

/**
 * A page-wide modal: dimmed page, centred panel. A click outside never closes
 * it (an editor inside may hold unsaved changes, and the house Select's list
 * lives outside the panel); Esc closes it unless a Select list is open, which
 * Esc closes instead.
 */
export function DialogContent({ className, children, onEscapeKeyDown, ...props }: ComponentProps<typeof DialogPrimitive.Content>) {
  return (
    <DialogPrimitive.Portal>
      <DialogPrimitive.Overlay className="fixed inset-0 z-60 flex items-center justify-center bg-ink/12 p-3">
        <DialogPrimitive.Content
          aria-describedby={undefined}
          onInteractOutside={(event) => event.preventDefault()}
          onEscapeKeyDown={(event) => {
            if (selectListOpen()) {
              event.preventDefault();
              return;
            }
            onEscapeKeyDown?.(event);
          }}
          className={cn(
            "flex max-h-full w-full max-w-[920px] flex-col rounded-lg border border-rule-strong bg-paper-raised shadow-paper",
            className,
          )}
          {...props}
        >
          {children}
        </DialogPrimitive.Content>
      </DialogPrimitive.Overlay>
    </DialogPrimitive.Portal>
  );
}

export function DialogHeader({ className, ...props }: ComponentProps<"header">) {
  return (
    <header
      className={cn("flex items-start justify-between gap-3 border-b border-rule px-[18px] pt-3.5 pb-2.5", className)}
      {...props}
    />
  );
}

/** The × button; `label` is its accessible name (e.g. "Đóng cài đặt"). */
export function DialogCloseButton({ label }: { label: string }) {
  return (
    <DialogPrimitive.Close
      aria-label={label}
      className="grid size-7 shrink-0 cursor-pointer place-items-center rounded border border-transparent bg-transparent text-ink-soft hover:border-rule-strong hover:text-ink focus-visible:border-rule-strong focus-visible:text-ink"
    >
      <X size={16} aria-hidden="true" />
    </DialogPrimitive.Close>
  );
}
