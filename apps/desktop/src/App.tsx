import { useEffect, useState } from "react";

import { errorMessage, getStatus, isDesktop } from "./api";
import { LicensePanel } from "./components/LicensePanel";
import { LoginScreen } from "./components/LoginScreen";
import { ReadOnlyBanner } from "./components/ReadOnlyBanner";
import { SettingsModal } from "./components/SettingsModal";
import { Sidebar } from "./components/Sidebar";
import { WorkflowList } from "./components/WorkflowList";
import { WorkflowTab } from "./components/WorkflowTab";
import { Button } from "./components/ui/button";
import { useLicense } from "./lib/useLicense";
import type { AppStatus } from "./types";

/**
 * CR-005 / WF-099: the app is the Workflow screen only. The old tabs (end-of-day
 * report, invoice detail, imported ledger, daily audit, mapping) are gone; the
 * data they imported stays in the database. Saved reconcile configurations and
 * criteria sets open from the account menu (CR-006).
 */
const SIDEBAR_KEY = "acc-soft.sidebar-collapsed";

export default function App() {
  const [status, setStatus] = useState<AppStatus | null>(null);
  const [fatal, setFatal] = useState<string | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [licenseOpen, setLicenseOpen] = useState(false);
  const { view, can, error: licenseError, reload } = useLicense();
  // WF-166 (CR-015 §5.3): the workflow list first; a card opens its workflow.
  const [page, setPage] = useState<
    { kind: "list" } | { kind: "workflow"; key: string; runId: string | null; creating: boolean }
  >({ kind: "list" });
  // Chủ dự án 09/12/2026: the bar folds to icons; remembered on this machine.
  const [sidebarCollapsed, setSidebarCollapsed] = useState(() => localStorage.getItem(SIDEBAR_KEY) === "1");
  const toggleSidebar = () =>
    setSidebarCollapsed((value) => {
      localStorage.setItem(SIDEBAR_KEY, value ? "0" : "1");
      return !value;
    });
  // Remounts the workflow screen on each opening, so it starts from what was asked.
  const [opening, setOpening] = useState(0);
  const openWorkflow = (key: string, runId: string | null = null, creating = false) => {
    setOpening((n) => n + 1);
    setPage({ kind: "workflow", key, runId, creating });
  };

  useEffect(() => {
    getStatus()
      .then(setStatus)
      .catch((cause) => setFatal(errorMessage(cause)));
  }, []);

  // LIC-006: no valid ticket, no app; the first answer is awaited so nothing flashes.
  if (!view) {
    return licenseError ? (
      <main className="grid min-h-screen place-items-center">
        <div className="grid max-w-[420px] gap-3">
          <div className="notice notice-error" role="alert">
            <span className="notice-kicker">Không đọc được trạng thái giấy phép</span>
            <span className="notice-body">{licenseError}</span>
          </div>
          <Button variant="primary" onClick={reload}>
            Thử lại
          </Button>
        </div>
      </main>
    ) : null;
  }
  if (!view.signedIn) {
    return <LoginScreen />;
  }

  return (
    <div className={`app-shell${sidebarCollapsed ? " is-collapsed" : ""}`}>
      <Sidebar
        status={status}
        onWorkflows
        onOpenWorkflows={() => setPage({ kind: "list" })}
        onOpenSettings={() => setSettingsOpen(true)}
        onOpenLicense={() => setLicenseOpen(true)}
        collapsed={sidebarCollapsed}
        onToggle={toggleSidebar}
      />

      <main className={page.kind === "workflow" ? "is-full" : undefined}>
        {!isDesktop && (
          <p className="preview-note">Bản xem trước trong trình duyệt dùng dữ liệu mẫu. Bản desktop mới ghi vào SQLite.</p>
        )}

        <ReadOnlyBanner />

        {fatal && (
          <div className="notice notice-error page-notice" role="alert">
            <span className="notice-kicker">Không mở được sổ dữ liệu</span>
            <span className="notice-body">{fatal}</span>
          </div>
        )}

        {!can("workflow.view") ? (
          <div className="notice page-notice" role="status">
            <span className="notice-body">Tài khoản chưa có quyền xem danh sách quy trình.</span>
          </div>
        ) : page.kind === "list" ? (
          <WorkflowList onOpen={(key) => openWorkflow(key)} onCreate={() => openWorkflow("", null, true)} />
        ) : (
          <WorkflowTab
            key={opening}
            onBack={() => setPage({ kind: "list" })}
            initialKey={page.key}
            initialRunId={page.runId}
            startCreating={page.creating}
          />
        )}

        {/* The workflow page gives the canvas the whole height. */}
        {page.kind === "list" && can("workflow.view") && (
          <footer className="app-footer">
            <span>Sổ cục bộ · dữ liệu không rời khỏi máy này</span>
            <span>UTC+7 · VND · hợp đồng giao diện 0.11.0</span>
          </footer>
        )}
      </main>

      {licenseOpen && <LicensePanel onClose={() => setLicenseOpen(false)} />}
      {settingsOpen && <SettingsModal onClose={() => setSettingsOpen(false)} />}
    </div>
  );
}
