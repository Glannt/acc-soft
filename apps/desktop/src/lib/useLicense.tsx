import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";

import { LICENSE_DENIED_EVENT, licenseRefresh, licenseStatus, onLicenseChanged } from "../api";
import type { LicenseView } from "../types";
import { can as hasPerm, canAsOwner, licenseErrorText, pollLicense, type PermCode } from "./license";

interface LicenseApi {
  /** `null` until the first answer. */
  view: LicenseView | null;
  /** Why the status could not be read (shown with a retry); `null` when fine. */
  error: string | null;
  reload: () => void;
  can: (perm: PermCode) => boolean;
  refresh: () => Promise<void>;
}

const LicenseContext = createContext<LicenseApi | null>(null);

/**
 * Holds the session for the whole UI; the Rust gate still decides every command.
 * CR-039: no sign-in here. The PSH launcher signs in, switches account and signs
 * out; the app re-reads the session when its inbox changes it.
 */
export function LicenseProvider({ children }: { children: ReactNode }) {
  const [view, setView] = useState<LicenseView | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reread = useCallback(() => {
    return licenseStatus()
      .then((next) => {
        setView(next);
        setError(null);
      })
      .catch((cause) => setError(licenseErrorText(cause)));
  }, []);

  useEffect(() => {
    reread();
    // A refused command (LICENSE_REQUIRED, PERMISSION_DENIED) means the session changed.
    window.addEventListener(LICENSE_DENIED_EVENT, reread);
    const stopPolling = pollLicense(reread, window);
    const stopListening = onLicenseChanged(() => void reread());
    return () => {
      window.removeEventListener(LICENSE_DENIED_EVENT, reread);
      stopPolling();
      stopListening();
    };
  }, [reread]);

  const api = useMemo<LicenseApi>(
    () => ({
      view,
      error,
      reload: reread,
      can: (perm) => hasPerm(view, perm),
      refresh: async () => setView(await licenseRefresh()),
    }),
    [view, error, reread],
  );

  return <LicenseContext.Provider value={api}>{children}</LicenseContext.Provider>;
}

/** CR-042 §2: what is inside belongs to a workflow this account made when `owned`. */
export function OwnerLicense({ owned, children }: { owned: boolean; children: ReactNode }) {
  const api = useLicense();
  const own = useMemo<LicenseApi>(
    () => (owned ? { ...api, can: (perm) => canAsOwner(api.view, perm) } : api),
    [api, owned],
  );
  return <LicenseContext.Provider value={own}>{children}</LicenseContext.Provider>;
}

export function useLicense(): LicenseApi {
  const api = useContext(LicenseContext);
  if (!api) {
    throw new Error("useLicense needs a LicenseProvider");
  }
  return api;
}
