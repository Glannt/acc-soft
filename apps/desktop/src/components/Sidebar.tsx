import { KeyRound, LogOut, PanelLeftClose, PanelLeftOpen, Settings, Workflow } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { errorMessage, isDesktop } from "../api";
import { useLicense } from "../lib/useLicense";
import type { AppStatus } from "../types";
import { Alert, AlertDescription } from "./ui/alert";

interface SidebarProps {
  status: AppStatus | null;
  /** The workflow list or a workflow is on screen. */
  onWorkflows: boolean;
  onOpenWorkflows: () => void;
  onOpenSettings: () => void;
  onOpenLicense: () => void;
  /** Icons only, to give the page more room (chủ dự án 09/12/2026). */
  collapsed: boolean;
  onToggle: () => void;
}

function compressPath(path: string): string {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts.length > 2 ? `…\\${parts.slice(-2).join("\\")}` : path;
}

/** The account button and its menu: name, license panel, settings, sign out (LIC-006). */
function AccountMenu({ onOpenSettings, onOpenLicense }: { onOpenSettings: () => void; onOpenLicense: () => void }) {
  const { view, logout } = useLicense();
  const [logoutError, setLogoutError] = useState<string | null>(null);
  const name = view?.displayName ?? view?.accountId ?? "Người dùng";
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const firstItem = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!open) {
      return;
    }
    firstItem.current?.focus();
    const outside = (event: MouseEvent) => {
      if (!root.current?.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    document.addEventListener("mousedown", outside);
    return () => document.removeEventListener("mousedown", outside);
  }, [open]);

  return (
    <div
      ref={root}
      className="account"
      onKeyDown={(event) => {
        if (event.key === "Escape" && open) {
          event.preventDefault();
          setOpen(false);
          button.current?.focus();
        }
      }}
    >
      <button
        ref={button}
        type="button"
        className="account-button"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((value) => !value)}
      >
        <span className="account-avatar" aria-hidden="true">
          {name.trim().slice(0, 2).toUpperCase()}
        </span>
        <span className="account-name">{name}</span>
        <span aria-hidden="true">{open ? "▴" : "▾"}</span>
      </button>
      {logoutError && (
        <Alert className="mt-4" variant="destructive" role="alert">
          <AlertDescription>{logoutError}</AlertDescription>
        </Alert>
      )}
      {open && (
        <div className="wf-new-menu-list account-menu" role="menu">
          <button
            ref={firstItem}
            type="button"
            role="menuitem"
            className="account-item"
            onClick={() => {
              setOpen(false);
              onOpenSettings();
            }}
          >
            <Settings size={16} aria-hidden />
            Cài đặt
          </button>
          <button
            type="button"
            role="menuitem"
            className="account-item"
            onClick={() => {
              setOpen(false);
              onOpenLicense();
            }}
          >
            <KeyRound size={16} aria-hidden />
            Giấy phép
          </button>
          <button
            type="button"
            role="menuitem"
            className="account-item"
            onClick={() => {
              setOpen(false);
              setLogoutError(null);
              void logout().catch((cause) => setLogoutError(errorMessage(cause)));
            }}
          >
            <LogOut size={16} aria-hidden />
            Đăng xuất
          </button>
        </div>
      )}
    </div>
  );
}

/**
 * WF-166 (CR-015 §5.4): the app's left bar, in place of the masthead: brand,
 * where to go, and at the foot the data file and the account menu.
 */
export function Sidebar({ status, onWorkflows, onOpenWorkflows, onOpenSettings, onOpenLicense, collapsed, onToggle }: SidebarProps) {
  const path = status?.databasePath ?? "Đang mở sổ cục bộ…";

  return (
    <aside className={`sidebar${collapsed ? " is-collapsed" : ""}`}>
      <button
        type="button"
        className="sidebar-toggle"
        aria-label={collapsed ? "Mở rộng thanh bên" : "Thu gọn thanh bên"}
        aria-expanded={!collapsed}
        title={collapsed ? "Mở rộng thanh bên" : "Thu gọn thanh bên"}
        onClick={onToggle}
      >
        {collapsed ? <PanelLeftOpen size={18} aria-hidden /> : <PanelLeftClose size={18} aria-hidden />}
      </button>
      <div className="brand">
        <span className="brand-mark" aria-hidden="true">
          <span />
          <span />
          <span />
        </span>
        <span className="brand-copy">
          <span className="brand-kicker">KiotViet · đối soát nội bộ</span>
          <span className="brand-name">Rà soát hóa đơn</span>
        </span>
      </div>

      <nav className="sidebar-nav" aria-label="Điều hướng chính">
        <button
          type="button"
          className="sidebar-link"
          aria-current={onWorkflows ? "page" : undefined}
          aria-label="Quy trình"
          title={collapsed ? "Quy trình" : undefined}
          onClick={onOpenWorkflows}
        >
          <Workflow size={17} aria-hidden />
          <span className="sidebar-label">Quy trình</span>
        </button>
        <button type="button" className="sidebar-link" aria-label="Cài đặt" title={collapsed ? "Cài đặt" : undefined} onClick={onOpenSettings}>
          <Settings size={17} aria-hidden />
          <span className="sidebar-label">Cài đặt</span>
        </button>
      </nav>

      <div className="sidebar-foot">
        <div className="runtime" title={path}>
          <span className={`runtime-dot ${isDesktop ? "is-local" : "is-preview"}`} aria-hidden="true" />
          <span className="runtime-label">{isDesktop ? "SQLite cục bộ" : "Bản xem trước"}</span>
          <span className="runtime-path">{status ? compressPath(status.databasePath) : "đang mở…"}</span>
        </div>
        <AccountMenu onOpenSettings={onOpenSettings} onOpenLicense={onOpenLicense} />
      </div>
    </aside>
  );
}
