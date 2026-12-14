import { useState } from "react";

import { errorMessage } from "../api";
import { formatDateTime } from "../lib/format";
import { PERM_LABELS, readOnlyText, type PermCode } from "../lib/license";
import { useLicense } from "../lib/useLicense";
import { Button } from "./ui/button";
import { Dialog, DialogTitle } from "./ui/dialog";
import { ModalCloseButton, ModalContent, ModalHeader } from "./Modal";
import { Alert, AlertDescription } from "./ui/alert";

/** LIC-006: who is signed in, until when, and what the ticket allows. No ticket text is shown. */
export function LicensePanel({ onClose }: { onClose: () => void }) {
  const { view, refresh, logout } = useLicense();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const run = async (action: () => Promise<void>, closeAfter = false) => {
    setBusy(true);
    setError(null);
    try {
      await action();
      if (closeAfter) {
        onClose();
      }
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  };

  const granted = new Set(view?.perms ?? []);

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <ModalContent className="sm:max-w-[520px]">
        <ModalHeader>
          <div>
            <p className="eyebrow">Giấy phép</p>
            <DialogTitle asChild>
              <h3 className="mt-0.5 mb-0">{view?.displayName ?? view?.accountId ?? "Chưa đăng nhập"}</h3>
            </DialogTitle>
          </div>
          <ModalCloseButton label="Đóng giấy phép" />
        </ModalHeader>
        <div className="grid gap-3 overflow-y-auto px-[18px] py-3">
          {view?.mode === "READ_ONLY" && (
            <Alert className="mt-4" role="status">
              <AlertDescription>{readOnlyText(view.reason)}</AlertDescription>
            </Alert>
          )}
          {error && (
            <Alert className="mt-4" variant="destructive" role="alert">
              <AlertDescription>{error}</AlertDescription>
            </Alert>
          )}
          <p className="m-0">
            Tài khoản: <strong>{view?.accountId}</strong>
            <br />
            Hạn vé: <strong>{view?.expiresAt ? formatDateTime(view.expiresAt) : "chưa rõ"}</strong>
          </p>
          <ul className="m-0 grid list-none gap-1 p-0" aria-label="Quyền của tài khoản">
            {(Object.keys(PERM_LABELS) as PermCode[]).map((perm) => (
              <li key={perm} className={granted.has(perm) ? undefined : "opacity-50"}>
                {granted.has(perm) ? "✓" : "—"} {PERM_LABELS[perm]}
              </li>
            ))}
          </ul>
          <div className="flex justify-end gap-2">
            <Button variant="outline" disabled={busy} onClick={() => void run(refresh)}>
              Làm mới
            </Button>
            <Button variant="outline" disabled={busy} onClick={() => void run(logout, true)}>
              Đăng xuất
            </Button>
          </div>
        </div>
      </ModalContent>
    </Dialog>
  );
}
