import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";

import { LICENSE_DENIED_EVENT, licenseLogin, licenseLogout, licenseRefresh, licenseStatus } from "../api";
import type { LicenseView } from "../types";
import { can as hasPerm, licenseErrorText, pollLicense, type PermCode } from "./license";

interface LicenseApi {
  /** `null` until the first answer. */
  view: LicenseView | null;
  /** Why the status could not be read (shown with a retry); `null` when fine. */
  error: string | null;
  reload: () => void;
  can: (perm: PermCode) => boolean;
  login: (accountId: string, password: string) => Promise<void>;
  logout: () => Promise<void>;
  refresh: () => Promise<void>;
}

const LicenseContext = createContext<LicenseApi | null>(null);

/** Holds the session for the whole UI; the Rust gate still decides every command. */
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
    return () => {
      window.removeEventListener(LICENSE_DENIED_EVENT, reread);
      stopPolling();
    };
  }, [reread]);

  const api = useMemo<LicenseApi>(
    () => ({
      view,
      error,
      reload: reread,
      can: (perm) => hasPerm(view, perm),
      login: async (accountId, password) => setView(await licenseLogin(accountId, password)),
      logout: async () => setView(await licenseLogout()),
      refresh: async () => setView(await licenseRefresh()),
    }),
    [view, error, reread],
  );

  return <LicenseContext.Provider value={api}>{children}</LicenseContext.Provider>;
}

export function useLicense(): LicenseApi {
  const api = useContext(LicenseContext);
  if (!api) {
    throw new Error("useLicense needs a LicenseProvider");
  }
  return api;
}
