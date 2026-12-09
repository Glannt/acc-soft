import { Archive, ArchiveRestore, Ellipsis, Pencil } from "lucide-react";
import { DropdownMenu } from "radix-ui";
import { Button } from "./ui/button";
import { Tooltip } from "./ui/tooltip";

const item =
  "flex cursor-pointer items-center gap-2 rounded px-2.5 py-1.5 text-[13px] text-ink outline-none data-[highlighted]:bg-accent-wash";

/**
 * The "…" menu of the workflow on screen (WF-086, WF-FR-015): rename, archive
 * or bring back. Radix gives the menu roles, arrow keys, Esc and focus return.
 */
export function WorkflowMenu({
  disabled,
  archived,
  onRename,
  onArchive,
  onRestore,
}: {
  disabled: boolean;
  archived: boolean;
  onRename: () => void;
  onArchive: () => void;
  onRestore: () => void;
}) {
  return (
    <DropdownMenu.Root>
      <Tooltip content="Đổi tên, lưu trữ hoặc hiện lại quy trình">
        <DropdownMenu.Trigger asChild disabled={disabled}>
          <Button variant="secondary" className="self-end" aria-label="Thao tác với quy trình">
            <Ellipsis size={16} aria-hidden />
          </Button>
        </DropdownMenu.Trigger>
      </Tooltip>
      <DropdownMenu.Portal>
        <DropdownMenu.Content
          align="start"
          sideOffset={4}
          className="z-50 min-w-48 rounded-md border border-rule bg-paper-raised p-1 shadow-lg"
        >
          <DropdownMenu.Item className={item} onSelect={onRename}>
            <Pencil size={14} aria-hidden /> Đổi tên…
          </DropdownMenu.Item>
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
