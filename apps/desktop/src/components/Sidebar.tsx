import { ChevronsUpDown, KeyRound, LogOut, PanelLeftClose, PanelLeftOpen, Settings, Workflow } from "lucide-react";
import { useState } from "react";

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
import {
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupContent,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  Sidebar as UiSidebar,
  useSidebar,
} from "./ui/sidebar";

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

/** Folds the bar to icons, or opens it again (chủ dự án 09/12/2026). */
export function SidebarToggle({ className }: { className?: string }) {
  const { state, isMobile, openMobile, toggleSidebar } = useSidebar();
  const open = isMobile ? openMobile : state === "expanded";
  const label = open ? "Thu gọn thanh bên" : "Mở rộng thanh bên";
  return (
    <Button
      variant="ghost"
      size="icon-sm"
      className={className}
      aria-label={label}
      aria-expanded={open}
      title={label}
      onClick={toggleSidebar}
    >
      {open ? <PanelLeftClose /> : <PanelLeftOpen />}
    </Button>
  );
}

/** The account button and its menu: name, license panel, settings, sign out (LIC-006). */
function AccountMenu({ onOpenSettings, onOpenLicense }: { onOpenSettings: () => void; onOpenLicense: () => void }) {
  const { view, logout } = useLicense();
  const { isMobile } = useSidebar();
  const [logoutError, setLogoutError] = useState<string | null>(null);
  const name = view?.displayName ?? view?.accountId ?? "Người dùng";
  const initials = name.trim().slice(0, 2).toUpperCase();

  return (
    <SidebarMenu className="m-0 list-none p-0">
      <SidebarMenuItem>
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <SidebarMenuButton size="lg" tooltip={name} className="data-[state=open]:bg-sidebar-accent">
              <span
                className="grid size-8 shrink-0 place-items-center rounded-full bg-blue-wash text-[11px] font-semibold text-navy"
                aria-hidden="true"
              >
                {initials}
              </span>
              <span className="truncate font-medium">{name}</span>
              <ChevronsUpDown className="ml-auto" aria-hidden />
            </SidebarMenuButton>
          </DropdownMenuTrigger>
          <DropdownMenuContent side={isMobile ? "top" : "right"} align="end" className="min-w-48">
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
      </SidebarMenuItem>
    </SidebarMenu>
  );
}

/**
 * WF-166 (CR-015 §5.4): the app's left bar, in place of the masthead: brand,
 * where to go, and at the foot the data file and the account menu. Stock
 * shadcn Sidebar since CR-032; it folds to icons, the names as tooltips.
 */
export function Sidebar({ status, onWorkflows, onOpenWorkflows, onOpenSettings, onOpenLicense }: SidebarProps) {
  const path = status?.databasePath ?? "Đang mở sổ cục bộ…";

  return (
    <UiSidebar collapsible="icon">
      <SidebarHeader className="gap-3 pt-3">
        <div className="flex items-center justify-between gap-2 group-data-[collapsible=icon]:flex-col-reverse">
          <div className="brand min-w-0">
            <span className="brand-mark group-data-[collapsible=icon]:size-8! group-data-[collapsible=icon]:px-2!" aria-hidden="true">
              <span />
              <span />
              <span />
            </span>
            <span className="brand-copy group-data-[collapsible=icon]:hidden">
              <span className="brand-kicker">KiotViet · đối soát nội bộ</span>
              <span className="brand-name">Rà soát hóa đơn</span>
            </span>
          </div>
          <SidebarToggle className="shrink-0" />
        </div>
      </SidebarHeader>

      <SidebarContent>
        <SidebarGroup>
          <SidebarGroupContent>
            <nav aria-label="Điều hướng chính">
              <SidebarMenu className="m-0 list-none p-0">
                <SidebarMenuItem>
                  <SidebarMenuButton
                    isActive={onWorkflows}
                    aria-current={onWorkflows ? "page" : undefined}
                    tooltip="Quy trình"
                    className="data-[active=true]:bg-blue-wash data-[active=true]:text-primary"
                    onClick={onOpenWorkflows}
                  >
                    <Workflow aria-hidden />
                    <span>Quy trình</span>
                  </SidebarMenuButton>
                </SidebarMenuItem>
                <SidebarMenuItem>
                  <SidebarMenuButton tooltip="Cài đặt" onClick={onOpenSettings}>
                    <Settings aria-hidden />
                    <span>Cài đặt</span>
                  </SidebarMenuButton>
                </SidebarMenuItem>
              </SidebarMenu>
            </nav>
          </SidebarGroupContent>
        </SidebarGroup>
      </SidebarContent>

      <SidebarFooter className="border-t border-sidebar-border">
        <div className="runtime flex-wrap px-2 group-data-[collapsible=icon]:justify-center group-data-[collapsible=icon]:px-0" title={path}>
          <span className={`runtime-dot ${isDesktop ? "is-local" : "is-preview"}`} aria-hidden="true" />
          <span className="runtime-label group-data-[collapsible=icon]:hidden">{isDesktop ? "SQLite cục bộ" : "Bản xem trước"}</span>
          <span className="runtime-path max-w-full group-data-[collapsible=icon]:hidden">
            {status ? compressPath(status.databasePath) : "đang mở…"}
          </span>
        </div>
        <AccountMenu onOpenSettings={onOpenSettings} onOpenLicense={onOpenLicense} />
      </SidebarFooter>
    </UiSidebar>
  );
}
