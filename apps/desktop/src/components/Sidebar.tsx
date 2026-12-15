import { KeyRound, LogOut, PanelLeftClose, PanelLeftOpen, Settings, Workflow } from "lucide-react";
import type { ReactNode } from "react";
import { createContext, useContext, useState } from "react";

import { cn } from "@/lib/utils";
import { errorMessage, isDesktop } from "../api";
import { useLicense } from "../lib/useLicense";
import type { AppStatus } from "../types";
import { Alert, AlertDescription } from "./ui/alert";
import { Button } from "./ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "./ui/dropdown-menu";
import { Sheet, SheetClose, SheetContent, SheetDescription, SheetTitle } from "./ui/sheet";
import { Tooltip, TooltipContent, TooltipTrigger } from "./ui/tooltip";

interface SidebarProps {
  status: AppStatus | null;
  /** The workflow list or a workflow is on screen. */
  onWorkflows: boolean;
  onOpenWorkflows: () => void;
  onOpenSettings: () => void;
  onOpenLicense: () => void;
}

function compressPath(path: string): string {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts.length > 2 ? `…\\${parts.slice(-2).join("\\")}` : path;
}

/** What the account menu opens; App provides it, so a page bar can show the menu too. */
export const AccountActions = createContext<{ onOpenSettings: () => void; onOpenLicense: () => void } | null>(null);

/** The account avatar and its menu, for a page that hides the side bar (owner, 15/12/2026). */
export function AccountButton() {
  const actions = useContext(AccountActions);
  return actions ? <AccountMenu compact {...actions} /> : null;
}

/** A rail button: the icon, its name as a tooltip on the right. */
function RailTip({ label, children }: { label: string; children: ReactNode }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>{children}</TooltipTrigger>
      <TooltipContent side="right">{label}</TooltipContent>
    </Tooltip>
  );
}

function BrandMark({ className }: { className?: string }) {
  return (
    <span className={cn("brand-mark", className)} aria-hidden="true">
      <span />
      <span />
      <span />
    </span>
  );
}

/** The account button and its menu: name, license panel, settings, sign out (LIC-006). */
function AccountMenu({
  compact,
  onOpenSettings,
  onOpenLicense,
}: {
  /** On the rail or a page bar: the initials only. */
  compact: boolean;
  onOpenSettings: () => void;
  onOpenLicense: () => void;
}) {
  const { view, logout } = useLicense();
  const [logoutError, setLogoutError] = useState<string | null>(null);
  const name = view?.displayName ?? view?.accountId ?? "Người dùng";
  const initials = (
    <span
      className="grid size-8 shrink-0 place-items-center rounded-full bg-blue-wash text-[11px] font-semibold text-navy"
      aria-hidden="true"
    >
      {name.trim().slice(0, 2).toUpperCase()}
    </span>
  );

  return (
    <div className={compact ? undefined : "w-full"}>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          {compact ? (
            <Button variant="ghost" size="icon" className="size-10 rounded-full" aria-label={name} title={name}>
              {initials}
            </Button>
          ) : (
            <Button variant="ghost" className="h-12 w-full justify-start gap-2 px-2" aria-label={name}>
              {initials}
              <span className="truncate font-medium">{name}</span>
            </Button>
          )}
        </DropdownMenuTrigger>
        {/* The items open dialogs: focus going back to the trigger would close a list opened in them. */}
        <DropdownMenuContent align="end" className="min-w-48" onCloseAutoFocus={(event) => event.preventDefault()}>
          <DropdownMenuLabel className="truncate">{name}</DropdownMenuLabel>
          <DropdownMenuSeparator />
          <DropdownMenuItem onSelect={onOpenSettings}>
            <Settings /> Cài đặt
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={onOpenLicense}>
            <KeyRound /> Giấy phép
          </DropdownMenuItem>
          <DropdownMenuItem
            onSelect={() => {
              setLogoutError(null);
              void logout().catch((cause) => setLogoutError(errorMessage(cause)));
            }}
          >
            <LogOut /> Đăng xuất
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {logoutError && (
        <Alert className="mt-2" variant="destructive" role="alert">
          <AlertDescription>{logoutError}</AlertDescription>
        </Alert>
      )}
    </div>
  );
}

/**
 * WF-166 (CR-015 §5.4): the app's left bar. Owner 14/12/2026 (CR-032): a
 * narrow rail of icons that is always there, and the full bar (brand, where
 * to go, data file, account) as a stock shadcn Sheet sliding in from the
 * left over the page; picking an item, Esc or a click outside closes it.
 */
export function Sidebar({ status, onWorkflows, onOpenWorkflows, onOpenSettings, onOpenLicense }: SidebarProps) {
  const [open, setOpen] = useState(false);
  const path = status?.databasePath ?? "Đang mở sổ cục bộ…";
  const runtime = isDesktop ? "SQLite cục bộ" : "Bản xem trước";
  const dot = <span className={`runtime-dot ${isDesktop ? "is-local" : "is-preview"}`} aria-hidden="true" />;
  // Picking from the sheet closes it first, so a dialog it opens gets the focus.
  const pick = (go: () => void) => () => {
    setOpen(false);
    go();
  };
  const workflowsLabel = "Quy trình";

  return (
    <>
      <aside
        data-slot="app-rail"
        className="sticky top-0 z-40 flex h-svh w-14 shrink-0 flex-col items-center gap-2 border-r border-sidebar-border bg-sidebar py-3"
      >
        <RailTip label="Mở thanh bên">
          <Button variant="ghost" size="icon" aria-label="Mở thanh bên" aria-expanded={open} onClick={() => setOpen(true)}>
            <PanelLeftOpen />
          </Button>
        </RailTip>
        <BrandMark className="my-1 size-8! px-2!" />
        <nav aria-label="Điều hướng chính" className="flex flex-col items-center gap-1">
          <RailTip label={workflowsLabel}>
            <Button
              variant="ghost"
              size="icon"
              aria-label={workflowsLabel}
              aria-current={onWorkflows ? "page" : undefined}
              className="aria-[current=page]:bg-blue-wash aria-[current=page]:text-primary"
              onClick={onOpenWorkflows}
            >
              <Workflow />
            </Button>
          </RailTip>
          <RailTip label="Cài đặt">
            <Button variant="ghost" size="icon" aria-label="Cài đặt" onClick={onOpenSettings}>
              <Settings />
            </Button>
          </RailTip>
        </nav>
        <div className="mt-auto flex flex-col items-center gap-3">
          <RailTip label={`${runtime} · ${path}`}>
            <span className="grid size-6 place-items-center" tabIndex={0} aria-label={`${runtime}: ${path}`}>
              {dot}
            </span>
          </RailTip>
          <AccountMenu compact onOpenSettings={onOpenSettings} onOpenLicense={onOpenLicense} />
        </div>
      </aside>

      <Sheet open={open} onOpenChange={setOpen}>
        <SheetContent side="left" showCloseButton={false} className="w-72 gap-0 bg-sidebar p-0 sm:max-w-72">
          <SheetTitle className="sr-only">Thanh bên</SheetTitle>
          <SheetDescription className="sr-only">Chuyển trang, xem sổ dữ liệu và tài khoản.</SheetDescription>
          <div className="flex items-center justify-between gap-2 border-b border-sidebar-border p-3">
            <div className="brand min-w-0">
              <BrandMark />
              <span className="brand-copy">
                <span className="brand-kicker">KiotViet · đối soát nội bộ</span>
                <span className="brand-name">Rà soát hóa đơn</span>
              </span>
            </div>
            <SheetClose asChild>
              <Button variant="ghost" size="icon-sm" aria-label="Thu gọn thanh bên" title="Thu gọn thanh bên">
                <PanelLeftClose />
              </Button>
            </SheetClose>
          </div>

          <nav aria-label="Điều hướng chính" className="flex flex-col gap-1 p-2">
            <Button
              variant="ghost"
              className="justify-start aria-[current=page]:bg-blue-wash aria-[current=page]:text-primary"
              aria-current={onWorkflows ? "page" : undefined}
              onClick={pick(onOpenWorkflows)}
            >
              <Workflow /> {workflowsLabel}
            </Button>
            <Button variant="ghost" className="justify-start" onClick={pick(onOpenSettings)}>
              <Settings /> Cài đặt
            </Button>
          </nav>

          <div className="mt-auto flex flex-col gap-3 border-t border-sidebar-border p-3">
            <div className="runtime flex-wrap" title={path}>
              {dot}
              <span className="runtime-label">{runtime}</span>
              <span className="runtime-path max-w-full">{status ? compressPath(status.databasePath) : "đang mở…"}</span>
            </div>
            <AccountMenu compact={false} onOpenSettings={pick(onOpenSettings)} onOpenLicense={pick(onOpenLicense)} />
          </div>
        </SheetContent>
      </Sheet>
    </>
  );
}
