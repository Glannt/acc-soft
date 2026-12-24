import {
  Archive,
  ArchiveRestore,
  Copy,
  Ellipsis,
  Pencil,
  Send,
  SquarePen,
} from 'lucide-react';
import { useState } from 'react';
import { alwaysSaves, setAlwaysSaves } from '../lib/alwaysSave';
import { Button } from './ui/button';
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from './ui/dropdown-menu';
import { Switch } from './ui/switch';
import { Tooltip, TooltipContent, TooltipTrigger } from './ui/tooltip';

/**
 * The "…" menu of the workflow on screen (WF-086, WF-FR-015; WF-161): edit the
 * version on screen, rename, copy into a new workflow, send, archive or bring
 * back; and whether every run is stored, which needs no edit right. Radix gives the menu roles, arrow keys, Esc and focus return.
 */
export function WorkflowMenu({
  disabled,
  archived,
  canEdit,
  canCopy,
  canSend,
  onEdit,
  onRename,
  onClone,
  onSend,
  onArchive,
  onRestore,
}: {
  disabled: boolean;
  archived: boolean;
  canEdit: boolean;
  canCopy: boolean;
  canSend: boolean;
  onEdit: () => void;
  onRename: () => void;
  onClone: () => void;
  onSend: () => void;
  onArchive: () => void;
  onRestore: () => void;
}) {
  const [saves, setSaves] = useState(alwaysSaves);
  return (
    <DropdownMenu>
      <Tooltip>
        <TooltipTrigger asChild>
          <DropdownMenuTrigger asChild>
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
          Lưu khi chạy, sửa, đổi tên, nhân bản, gửi, lưu trữ
        </TooltipContent>
      </Tooltip>
      <DropdownMenuContent
        align='end'
        className='min-w-48'
      >
        <DropdownMenuGroup>
          <DropdownMenuCheckboxItem
            className='justify-between pl-2 [&>span:first-child]:hidden'
            checked={saves}
            onCheckedChange={(on) => {
              setSaves(on);
              setAlwaysSaves(on);
            }}
            // Stay open, so the switch is seen to move.
            onSelect={(event) => event.preventDefault()}
          >
            Luôn lưu khi chạy
            {/* The menu item is the control; this only shows its state. */}
            <Switch
              checked={saves}
              tabIndex={-1}
              aria-hidden
              className='pointer-events-none'
            />
          </DropdownMenuCheckboxItem>
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuGroup>
          <DropdownMenuItem
            disabled={disabled || !canEdit}
            onSelect={onEdit}
          >
            <SquarePen /> Sửa
          </DropdownMenuItem>
          <DropdownMenuItem
            disabled={disabled}
            onSelect={onRename}
          >
            <Pencil /> Đổi tên…
          </DropdownMenuItem>
          <DropdownMenuItem
            disabled={disabled || !canCopy}
            onSelect={onClone}
          >
            <Copy /> Nhân bản thành quy trình mới…
          </DropdownMenuItem>
          <DropdownMenuItem
            disabled={disabled || !canSend}
            onSelect={onSend}
          >
            <Send /> Gửi cho người khác…
          </DropdownMenuItem>
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuGroup>
          {archived ? (
            <DropdownMenuItem
              disabled={disabled}
              onSelect={onRestore}
            >
              <ArchiveRestore /> Hiện lại
            </DropdownMenuItem>
          ) : (
            <DropdownMenuItem
              disabled={disabled}
              onSelect={onArchive}
            >
              <Archive /> Lưu trữ
            </DropdownMenuItem>
          )}
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
