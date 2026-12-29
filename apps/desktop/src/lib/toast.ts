import { useEffect } from "react";
import { toast } from "sonner";

/**
 * CR-036: an error or "đã lưu" message shows as a toast when it appears, in
 * place of a box in the page. The caller keeps its state: the message still
 * gates what the page shows; only where it is said changes.
 */
export function useToast(message: string | readonly string[] | null | undefined, kind: "error" | "success", title?: string) {
  const text = Array.isArray(message) ? message.join("\n") : (message as string | null | undefined);
  useEffect(() => {
    if (!text) {
      return;
    }
    // The action only closes the toast: a saved change is not undone from here.
    const close = { action: { label: "Đóng", onClick: () => {} } };
    if (title) {
      toast[kind](title, { description: text, ...close });
    } else {
      toast[kind](text, close);
    }
    // The same list set again is a new failure and is said again: a button
    // that fails twice alike must not look dead.
  }, [message, kind, title]);
}
