import { useEffect, useState } from "react";

import { errorMessage, getStatus, isDesktop } from "./api";
import { Masthead } from "./components/Masthead";
import { SettingsModal } from "./components/SettingsModal";
import { WorkflowTab } from "./components/WorkflowTab";
import type { AppStatus } from "./types";

/**
 * CR-005 / WF-099: the app is the Workflow screen only. The old tabs (end-of-day
 * report, invoice detail, imported ledger, daily audit, mapping) are gone; the
 * data they imported stays in the database. Saved reconcile configurations and
 * criteria sets open from the account menu (CR-006).
 */
export default function App() {
  const [status, setStatus] = useState<AppStatus | null>(null);
  const [fatal, setFatal] = useState<string | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);

  useEffect(() => {
    getStatus()
      .then(setStatus)
      .catch((cause) => setFatal(errorMessage(cause)));
  }, []);

  return (
    <div className="app-shell">
      <Masthead status={status} onOpenSettings={() => setSettingsOpen(true)} />

      <main>
        {!isDesktop && (
          <p className="preview-note">Bản xem trước trong trình duyệt dùng dữ liệu mẫu. Bản desktop mới ghi vào SQLite.</p>
        )}

        {fatal && (
          <div className="notice notice-error page-notice" role="alert">
            <span className="notice-kicker">Không mở được sổ dữ liệu</span>
            <span className="notice-body">{fatal}</span>
          </div>
        )}

        <WorkflowTab />
      </main>

      {settingsOpen && <SettingsModal onClose={() => setSettingsOpen(false)} />}

      <footer className="app-footer">
        <span>Sổ cục bộ · dữ liệu không rời khỏi máy này</span>
        <span>UTC+7 · VND · hợp đồng giao diện 0.11.0</span>
      </footer>
    </div>
  );
}
