import { X } from "lucide-react";
import { Dialog as DialogPrimitive } from "radix-ui";
import { useRef, useState } from "react";
import type { ComponentProps, PointerEvent as ReactPointerEvent, ReactNode } from "react";

import { cn } from "@/lib/utils";

/**
 * shadcn/ui Dialog on Radix (CR-012), in the app's paper palette. Radix gives
 * the focus trap, Esc, focus return and `role="dialog"`; the title names it.
 */
export const Dialog = DialogPrimitive.Root;
export const DialogTitle = DialogPrimitive.Title;

/**
 * A page-wide modal: dimmed page, centred panel. A click outside never closes
 * it (an editor inside may hold unsaved changes); Esc closes it, or only an
 * open Select list (Radix closes the top layer first). Keys typed inside never reach the page behind: React
 * events cross the portal, and the diagram listens for arrows and Delete (WF-048).
 */
export function DialogContent({ className, children, onKeyDown, ...props }: ComponentProps<typeof DialogPrimitive.Content>) {
  return (
    <DialogPrimitive.Portal>
      <DialogPrimitive.Overlay className="fixed inset-0 z-60 flex items-center justify-center bg-navy/30 p-3">
        <DialogPrimitive.Content
          aria-describedby={undefined}
          onInteractOutside={(event) => event.preventDefault()}
          onKeyDown={(event) => {
            event.stopPropagation();
            onKeyDown?.(event);
          }}
          className={cn(
            "flex max-h-full w-full max-w-[920px] flex-col rounded-xl border border-line bg-surface shadow-paper",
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
      className={cn("flex items-start justify-between gap-3 border-b border-line px-[18px] pt-3.5 pb-2.5", className)}
      {...props}
    />
  );
}

/** The × button; `label` is its accessible name (e.g. "Đóng cài đặt"). */
export function DialogCloseButton({ label }: { label: string }) {
  return (
    <DialogPrimitive.Close
      aria-label={label}
      className="grid size-7 shrink-0 cursor-pointer place-items-center rounded-md border border-transparent bg-transparent text-navy-soft hover:bg-surface-sunken hover:text-navy focus-visible:text-navy"
    >
      <X size={16} aria-hidden="true" />
    </DialogPrimitive.Close>
  );
}

/** The scrolling middle of a dialog. */
export function DialogBody({ className, ...props }: ComponentProps<"div">) {
  return <div className={cn("min-h-0 flex-1 overflow-y-auto px-[18px] py-3", className)} {...props} />;
}

/** The bottom bar: status on the left, actions on the right. */
export function DialogFooter({ className, ...props }: ComponentProps<"footer">) {
  return (
    <footer
      className={cn("flex items-center justify-between gap-3 border-t border-line px-[18px] py-2.5", className)}
      {...props}
    />
  );
}

/**
 * A panel along the right edge over a dimmed page (shadcn/ui Sheet). Unlike
 * DialogContent, a click outside closes it: it holds no unsaved editor.
 */
export function SheetContent({ className, children, onKeyDown, ...props }: ComponentProps<typeof DialogPrimitive.Content>) {
  return (
    <DialogPrimitive.Portal>
      <DialogPrimitive.Overlay className="fixed inset-0 z-50 bg-navy/30" />
      <DialogPrimitive.Content
        aria-describedby={undefined}
        onKeyDown={(event) => {
          event.stopPropagation();
          onKeyDown?.(event);
        }}
        className={cn(
          "fixed inset-y-0 right-0 z-50 h-full w-[min(860px,100%)] overflow-y-auto bg-bg px-[26px] pt-[22px] pb-10 shadow-[-20px_0_40px_-30px_rgb(23_43_77/0.45)]",
          className,
        )}
        {...props}
      >
        {children}
      </DialogPrimitive.Content>
    </DialogPrimitive.Portal>
  );
}

export const DialogClose = DialogPrimitive.Close;

/**
 * The modal frame of an editor, or, when `embedded`, the same body and footer
 * inline in the settings dialog (CR-006).
 */
export function DialogFrame({
  embedded = false,
  eyebrow,
  eyebrowClassName,
  title,
  closeLabel,
  onClose,
  className,
  footer,
  status,
  preview,
  children,
}: {
  embedded?: boolean;
  eyebrow: string;
  eyebrowClassName?: string;
  title: ReactNode;
  closeLabel: string;
  onClose: () => void;
  className?: string;
  footer: ReactNode;
  /** WF-135: the check state by the title ("Hợp lệ" / "n lỗi"). */
  status?: ReactNode;
  /** WF-135: the preview on real files, always in view on the right. */
  preview?: ReactNode;
  children: ReactNode;
}) {
  if (embedded) {
    return (
      <div className="flex min-h-0 flex-1 flex-col border-t border-line">
        <DialogBody className="px-0">
          {children}
          {preview}
        </DialogBody>
        <DialogFooter className="px-0">{footer}</DialogFooter>
      </div>
    );
  }
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className={className}>
        <DialogHeader>
          <div>
            <p className={cn("eyebrow", eyebrowClassName)}>{eyebrow}</p>
            <div className="dialog-title-line">
              <DialogTitle asChild>
                <h3 className="mt-0.5 mb-0">{title}</h3>
              </DialogTitle>
              {status}
            </div>
          </div>
          <DialogCloseButton label={closeLabel} />
        </DialogHeader>
        {preview ? (
          <SplitPanes preview={preview}>{children}</SplitPanes>
        ) : (
          <DialogBody>{children}</DialogBody>
        )}
        <DialogFooter>{footer}</DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

const SPLIT_KEY = "dialog-split";

/** WF-135, CR-019: the form and the preview side by side; the line between them drags (or ← / →). */
function SplitPanes({ preview, children }: { preview: ReactNode; children: ReactNode }) {
  const [share, setShare] = useState(() => Number(localStorage.getItem(SPLIT_KEY)) || 50);
  const frame = useRef<HTMLDivElement>(null);
  const keep = (next: number) => {
    const clamped = Math.min(75, Math.max(25, Math.round(next)));
    setShare(clamped);
    localStorage.setItem(SPLIT_KEY, String(clamped));
  };
  const drag = (event: ReactPointerEvent<HTMLDivElement>) => {
    const box = frame.current?.getBoundingClientRect();
    if (!box || event.button !== 0) {
      return;
    }
    event.preventDefault();
    const move = (e: PointerEvent) => keep(((e.clientX - box.left) / box.width) * 100);
    const stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
  };
  return (
    <div ref={frame} className="dialog-split" style={{ gridTemplateColumns: `minmax(0, ${share}fr) 8px minmax(0, ${100 - share}fr)` }}>
      <DialogBody className="dialog-form">{children}</DialogBody>
      <div
        className="dialog-split-handle"
        role="separator"
        aria-orientation="vertical"
        aria-label="Kéo để đổi độ rộng hai khung"
        aria-valuenow={share}
        aria-valuemin={25}
        aria-valuemax={75}
        tabIndex={0}
        onPointerDown={drag}
        onDoubleClick={() => keep(50)}
        onKeyDown={(event) => {
          if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
            event.preventDefault();
            keep(share + (event.key === "ArrowLeft" ? -5 : 5));
          }
        }}
      />
      <section className="dialog-preview" aria-label="Xem trước trên tệp thật">
        {preview}
      </section>
    </div>
  );
}
