import type { ReactNode } from "react";

import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "./ui/alert-dialog";

/**
 * A question before a step that loses work (owner, 15/12/2026): a header, the
 * content, then the red confirm button and Đóng side by side at the end, Đóng
 * on the right. Đóng, Esc and a click outside keep things as they are.
 * `alternative` is a second way on that loses nothing (CR-045).
 */
export function ConfirmDialog({
  open,
  onOpenChange,
  title,
  children,
  confirmLabel,
  closeLabel = "Đóng",
  onConfirm,
  alternative,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  children: ReactNode;
  confirmLabel: string;
  closeLabel?: string;
  onConfirm: () => void;
  alternative?: { label: string; onClick: () => void };
}) {
  return (
    <AlertDialog open={open} onOpenChange={onOpenChange}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{title}</AlertDialogTitle>
          <AlertDialogDescription asChild>
            <div>{children}</div>
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter className="gap-2 sm:justify-end">
          <AlertDialogAction variant="destructive" onClick={onConfirm}>
            {confirmLabel}
          </AlertDialogAction>
          {alternative && <AlertDialogAction onClick={alternative.onClick}>{alternative.label}</AlertDialogAction>}
          <AlertDialogCancel>{closeLabel}</AlertDialogCancel>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
