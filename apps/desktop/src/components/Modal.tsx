import { PencilIcon, XIcon } from "lucide-react";
import { createContext, useContext } from "react";
import type { ComponentProps, ReactNode } from "react";

import { cn } from "../lib/utils";
import { Button } from "./ui/button";
import { Dialog, DialogClose, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "./ui/dialog";
import { useSplit } from "./ui/split";

/**
 * The app's editor modal, composed on the stock shadcn Dialog (CR-032).
 * A click outside never closes it (an editor inside may hold unsaved changes);
 * Esc does. Keys typed inside never reach the page behind: React events cross
 * the portal, and the diagram listens for arrows and Delete (WF-048).
 */
export function ModalContent({ className, onKeyDown, ...props }: ComponentProps<typeof DialogContent>) {
  return (
    <DialogContent
      aria-describedby={undefined}
      showCloseButton={false}
      onInteractOutside={(event) => event.preventDefault()}
      onKeyDown={(event) => {
        event.stopPropagation();
        onKeyDown?.(event);
      }}
      className={cn("flex max-h-[calc(100%-1.5rem)] flex-col gap-0 p-0 sm:max-w-[920px]", className)}
      {...props}
    />
  );
}

export function ModalHeader({ className, ...props }: ComponentProps<typeof DialogHeader>) {
  return (
    <DialogHeader
      className={cn("flex-row items-start justify-between gap-3 border-b px-5 pt-4 pb-3 text-left", className)}
      {...props}
    />
  );
}

/**
 * View mode of a workflow: a step's settings open as in the editor, but every
 * field is locked, the footer only closes, and the header has "Sửa", which
 * opens the editor on that step. Set around the modal by the view page.
 */
export const ReadOnlyModal = createContext<{ onEdit: () => void } | null>(null);

/** The × button; `label` is its accessible name (e.g. "Đóng cài đặt"). */
export function ModalCloseButton({
  label,
  guide,
  disabled,
}: {
  label: string;
  /** The step's "?" (CR-046 §7). */
  guide?: ReactNode;
  /** CR-048: a run goes on. */
  disabled?: boolean;
}) {
  const readOnly = useContext(ReadOnlyModal);
  return (
    <div className="flex items-center gap-1">
      {guide}
      {readOnly && (
        <Button variant="ghost" size="icon-sm" aria-label="Sửa" title="Sửa (mở trang sửa)" onClick={readOnly.onEdit}>
          <PencilIcon />
        </Button>
      )}
      <ModalClose label={label} disabled={disabled} />
    </div>
  );
}

function ModalClose({ label, disabled }: { label: string; disabled?: boolean }) {
  return (
    <DialogClose asChild>
      <Button variant="ghost" size="icon-sm" aria-label={label} disabled={disabled}>
        <XIcon />
      </Button>
    </DialogClose>
  );
}

/** The scrolling middle of a modal. */
export function ModalBody({ className, children, ...props }: ComponentProps<"div">) {
  const readOnly = useContext(ReadOnlyModal);
  return (
    <div className={cn("min-h-0 flex-1 overflow-y-auto px-5 py-3", className)} {...props}>
      {readOnly ? (
        <fieldset disabled aria-label="Chỉ xem" className="m-0 min-w-0 border-0 p-0">
          {children}
        </fieldset>
      ) : (
        children
      )}
    </div>
  );
}

/** The bottom bar: status on the left, actions on the right. */
export function ModalFooter({ className, children, ...props }: ComponentProps<typeof DialogFooter>) {
  const readOnly = useContext(ReadOnlyModal);
  if (readOnly) {
    return (
      <DialogFooter className={cn("items-center justify-between border-t px-5 py-3 sm:justify-between", className)}>
        <span className="muted text-sm">Chỉ xem. Bấm biểu tượng bút để sửa.</span>
        <DialogClose asChild>
          <Button variant="outline">Đóng</Button>
        </DialogClose>
      </DialogFooter>
    );
  }
  return (
    <DialogFooter className={cn("items-center justify-between border-t px-5 py-3 sm:justify-between", className)} {...props}>
      {children}
    </DialogFooter>
  );
}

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
  nav,
  guide,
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
  /** CR-036: step navigation above the body, outside the read-only lock so it stays usable. */
  nav?: ReactNode;
  /** The step's "?" in the header (CR-046 §7). */
  guide?: ReactNode;
  children: ReactNode;
}) {
  if (embedded) {
    return (
      <div className="flex min-h-0 flex-1 flex-col border-t">
        {nav}
        <ModalBody className="px-0">
          {children}
          {preview}
        </ModalBody>
        <ModalFooter className="px-0">{footer}</ModalFooter>
      </div>
    );
  }
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <ModalContent className={className}>
        <ModalHeader>
          <div>
            <p className={cn("eyebrow", eyebrowClassName)}>{eyebrow}</p>
            <div className="dialog-title-line">
              <DialogTitle>{title}</DialogTitle>
              {status}
            </div>
          </div>
          <ModalCloseButton label={closeLabel} guide={guide} />
        </ModalHeader>
        {nav}
        {preview ? <SplitPanes preview={preview}>{children}</SplitPanes> : <ModalBody>{children}</ModalBody>}
        <ModalFooter>{footer}</ModalFooter>
      </ModalContent>
    </Dialog>
  );
}

const SPLIT_KEY = "dialog-split";

/** WF-135, CR-019: the form and the preview side by side; the line between them drags (or ← / →). */
function SplitPanes({ preview, children }: { preview: ReactNode; children: ReactNode }) {
  const split = useSplit(SPLIT_KEY, 50);
  return (
    <div ref={split.frameRef} className="dialog-split" style={{ gridTemplateColumns: split.columns }}>
      <ModalBody className="dialog-form">{children}</ModalBody>
      <div {...split.handleProps} />
      <section className="dialog-preview" aria-label="Xem trước trên tệp thật">
        {preview}
      </section>
    </div>
  );
}
