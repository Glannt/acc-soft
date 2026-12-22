import {
  Archive,
  ArchiveRestore,
  Copy,
  Ellipsis,
  GitBranchPlus,
  Pencil,
  Send,
  SquarePen,
} from 'lucide-react';
import { Button } from './ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from './ui/dropdown-menu';
import { Tooltip, TooltipContent, TooltipTrigger } from './ui/tooltip';

/**
 * The "…" menu of the workflow on screen (WF-086, WF-FR-015; WF-161): edit the
 * version on screen, rename, copy into a new workflow, new version, archive or
 * bring back. Radix gives the menu roles, arrow keys, Esc and focus return.
 */
export function WorkflowMenu({
  disabled,
  archived,
  canEdit,
  canCopy,
  canVersion,
  onEdit,
  onRename,
  onClone,
  onNewVersion,
  onSend,
  onArchive,
  onRestore,
}: {
  disabled: boolean;
  archived: boolean;
  canEdit: boolean;
  canCopy: boolean;
  canVersion: boolean;
  onEdit: () => void;
  onRename: () => void;
  onClone: () => void;
  onNewVersion: () => void;
  onSend: () => void;
  onArchive: () => void;
  onRestore: () => void;
}) {
  return (
    <DropdownMenu>
      <Tooltip>
        <TooltipTrigger asChild>
          <DropdownMenuTrigger
            asChild
            disabled={disabled}
          >
            <Button
              variant='outline'
              size='icon'
              aria-label='Thao tác với quy trình'
            >
              <Ellipsis />
            </Button>
          </DropdownMenuTrigger>
        </TooltipTrigger>
        <TooltipContent>
          Sửa, đổi tên, nhân bản, tạo phiên bản, gửi, lưu trữ
        </TooltipContent>
      </Tooltip>
      <DropdownMenuContent
        align='end'
        className='min-w-48'
      >
        <DropdownMenuGroup>
          <DropdownMenuItem
            disabled={!canEdit}
            onSelect={onEdit}
          >
            <SquarePen /> Sửa
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={onRename}>
            <Pencil /> Đổi tên…
          </DropdownMenuItem>
          <DropdownMenuItem
            disabled={!canCopy}
            onSelect={onClone}
          >
            <Copy /> Nhân bản thành quy trình mới…
          </DropdownMenuItem>
          <DropdownMenuItem
            disabled={!canVersion}
            onSelect={onNewVersion}
          >
            <GitBranchPlus /> Tạo phiên bản mới
          </DropdownMenuItem>
          <DropdownMenuItem
            disabled={!canVersion}
            onSelect={onSend}
          >
            <Send /> Gửi cho người khác…
          </DropdownMenuItem>
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuGroup>
          {archived ? (
            <DropdownMenuItem onSelect={onRestore}>
              <ArchiveRestore /> Hiện lại
            </DropdownMenuItem>
          ) : (
            <DropdownMenuItem onSelect={onArchive}>
              <Archive /> Lưu trữ
            </DropdownMenuItem>
          )}
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
