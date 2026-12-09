import { Archive, ArchiveRestore, Copy, Ellipsis, GitBranchPlus, Pencil } from "lucide-react";
import { DropdownMenu } from "radix-ui";
import { Button } from "./ui/button";
import { Tooltip } from "./ui/tooltip";

const item =
  "flex cursor-pointer items-center gap-2 rounded px-2.5 py-1.5 text-[13px] text-ink outline-none data-[highlighted]:bg-accent-wash data-[disabled]:cursor-not-allowed data-[disabled]:opacity-40";

/**
 * The "…" menu of the workflow on screen (WF-086, WF-FR-015; WF-161): rename,
 * copy into a new workflow, new version, archive or bring back. Radix gives the
 * menu roles, arrow keys, Esc and focus return.
 */
export function WorkflowMenu({
  disabled,
  archived,
  canCopy,
  canVersion,
  onRename,
  onClone,
  onNewVersion,
  onArchive,
  onRestore,
}: {
  disabled: boolean;
  archived: boolean;
  canCopy: boolean;
  canVersion: boolean;
  onRename: () => void;
  onClone: () => void;
  onNewVersion: () => void;
  onArchive: () => void;
  onRestore: () => void;
}) {
  return (
    <DropdownMenu.Root>
      <Tooltip content="Đổi tên, nhân bản, tạo phiên bản, lưu trữ">
        <DropdownMenu.Trigger asChild disabled={disabled}>
          <Button variant="secondary" aria-label="Thao tác với quy trình">
            <Ellipsis size={16} aria-hidden />
          </Button>
        </DropdownMenu.Trigger>
      </Tooltip>
      <DropdownMenu.Portal>
        <DropdownMenu.Content
          sideOffset={4}
          align="end"
          className="z-50 min-w-48 rounded-md border border-rule bg-paper-raised p-1 shadow-lg"
        >
          <DropdownMenu.Item className={item} onSelect={onRename}>
            <Pencil size={14} aria-hidden /> Đổi tên…
          </DropdownMenu.Item>
          <DropdownMenu.Item className={item} disabled={!canCopy} onSelect={onClone}>
            <Copy size={14} aria-hidden /> Nhân bản thành quy trình mới…
          </DropdownMenu.Item>
          <DropdownMenu.Item className={item} disabled={!canVersion} onSelect={onNewVersion}>
            <GitBranchPlus size={14} aria-hidden /> Tạo phiên bản mới
          </DropdownMenu.Item>
          <DropdownMenu.Separator className="my-1 h-px bg-line" />
          {archived ? (
            <DropdownMenu.Item className={item} onSelect={onRestore}>
              <ArchiveRestore size={14} aria-hidden /> Hiện lại
            </DropdownMenu.Item>
          ) : (
            <DropdownMenu.Item className={item} onSelect={onArchive}>
              <Archive size={14} aria-hidden /> Lưu trữ
            </DropdownMenu.Item>
          )}
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}
