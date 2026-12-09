import { useEffect, useRef, useState } from "react";

import { isDesktop } from "../api";
import type { AppStatus } from "../types";

interface MastheadProps {
  status: AppStatus | null;
  onOpenSettings: () => void;
}

function compressPath(path: string): string {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts.length > 2 ? `…\\${parts.slice(-2).join("\\")}` : path;
}

function GearIcon() {
  return (
    <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.8">
      <circle cx="12" cy="12" r="3" />
      <path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" />
    </svg>
  );
}

/** The account button and its menu; the app has no sign-in, so it is the local user. */
function AccountMenu({ onOpenSettings }: { onOpenSettings: () => void }) {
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
          ND
        </span>
        <span className="account-name">Người dùng cục bộ</span>
        <span aria-hidden="true">{open ? "▴" : "▾"}</span>
      </button>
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
            <GearIcon />
            Cài đặt
          </button>
        </div>
      )}
    </div>
  );
}

export function Masthead({ status, onOpenSettings }: MastheadProps) {
  const path = status?.databasePath ?? "Đang mở sổ cục bộ…";

  return (
    <header className="masthead">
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

      <div className="masthead-end">
        <div className="runtime" title={path}>
          <span className={`runtime-dot ${isDesktop ? "is-local" : "is-preview"}`} aria-hidden="true" />
          <span className="runtime-label">{isDesktop ? "SQLite cục bộ" : "Bản xem trước"}</span>
          <span className="runtime-path">{status ? compressPath(status.databasePath) : "đang mở…"}</span>
        </div>
        <AccountMenu onOpenSettings={onOpenSettings} />
      </div>
    </header>
  );
}
