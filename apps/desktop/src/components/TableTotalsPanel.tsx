import { useEffect, useState } from 'react';
import { Plus, X } from 'lucide-react';

import { errorMessage, listSourceSchemas } from '../api';
import { columnName } from '../lib/reconcileSet';
import { columnsAfter, fileTableColumns, tableSource } from '../lib/tableFilter';
import {
  MAX_TOTAL_COLUMNS,
  MAX_TOTALS,
  nextTotalId,
  summable,
  totalsOf,
  totalsProblems,
} from '../lib/tableTotals';
import type { TotalDraft, TotalSide } from '../lib/tableTotals';
import { useToast } from '../lib/toast';
import type { Definition } from '../lib/workflowEditor';
import type {
  DefinitionVersion,
  SchemaColumn,
  SourceSchemaDefinition,
} from '../types';
import { ModalBody, ModalCloseButton, ModalContent, ModalFooter, ModalHeader } from './Modal';
import { Select } from './Select';
import { Button } from './ui/button';
import { Dialog, DialogTitle } from './ui/dialog';
import { Input } from './ui/input';

type Schemas = DefinitionVersion<SourceSchemaDefinition>[];

/** One input of the step: its file's name and the columns that reach the step. */
interface Side {
  name: string;
  columns: SchemaColumn[];
}

/** The table reaching `port` of the step, through Lọc bảng / Gom nhóm steps. */
export function totalsSide(definition: Definition, nodeId: string, port: TotalSide, schemas: Schemas): Side | null {
  const upstream = tableSource(definition, nodeId, port);
  const key = upstream?.source.params.schema;
  const pinned = upstream?.source.params.schema_version;
  const schema = schemas
    .filter((s) => s.key === key)
    .sort((a, b) => b.version - a.version)
    .find((s) => typeof pinned !== 'number' || s.version === pinned);
  return upstream && schema
    ? {
        name: schema.definition.code || schema.definition.name,
        columns: columnsAfter(fileTableColumns(schema, upstream.tableKey), upstream.steps),
      }
    : null;
}

/**
 * CR-034: a "Tính tổng" step in the inspector: its totals in words and a
 * button to its dialog. The core sums the columns when the workflow runs;
 * nothing is computed here.
 */
export function TableTotalsPanel({
  definition,
  nodeId,
  onChange,
}: {
  definition: Definition;
  nodeId: string;
  onChange: (params: Record<string, unknown>) => void;
}) {
  const [open, setOpen] = useState(false);
  const node = definition.nodes.find((n) => n.id === nodeId);
  const totals = totalsOf(node?.params ?? {});
  if (!tableSource(definition, nodeId, 'left')) {
    return (
      <p className='finding-sub'>
        Nối một Tệp Excel (hoặc Lọc bảng / Gom nhóm) vào cổng trái; cổng phải không bắt buộc.
      </p>
    );
  }
  return (
    <div className='mb-2.5'>
      <p className='finding-sub'>
        {totals.length === 0
          ? 'Chưa có tổng nào.'
          : `${totals.length} tổng: ${totals.map((t) => t.name).join(', ')}.`}
      </p>
      <Button
        variant='outline'
        onClick={() => setOpen(true)}
      >
        Chọn các tổng…
      </Button>
      {open && (
        <TableTotalsModal
          definition={definition}
          nodeId={nodeId}
          onSave={(params) => {
            onChange(params);
            setOpen(false);
          }}
          onClose={() => setOpen(false)}
        />
      )}
    </div>
  );
}

/** The step's dialog: each total with its name and the columns it adds up. Works on a copy. */
export function TableTotalsModal({
  definition,
  nodeId,
  onSave,
  onClose,
}: {
  definition: Definition;
  nodeId: string;
  onSave: (params: Record<string, unknown>) => void;
  onClose: () => void;
}) {
  const node = definition.nodes.find((n) => n.id === nodeId);
  const [schemas, setSchemas] = useState<Schemas | null>(null);
  const [error, setError] = useState<string | null>(null);
  useToast(error, 'error', 'Không đọc được khai báo cột');
  const [totals, setTotals] = useState<TotalDraft[]>(() => {
    const saved = totalsOf(node?.params ?? {});
    return saved.length > 0 ? saved : [{ id: 't1', name: '', columns: [{ side: 'left', column: '' }] }];
  });
  useEffect(() => {
    listSourceSchemas()
      .then(setSchemas)
      .catch((cause) => setError(errorMessage(cause)));
  }, []);

  const left = schemas && totalsSide(definition, nodeId, 'left', schemas);
  const right = schemas && totalsSide(definition, nodeId, 'right', schemas);
  const problems = left ? totalsProblems(totals, left.columns, right?.columns ?? null) : [];
  const options = [
    ...(left ? left.columns.filter(summable).map((c) => ({ value: `left:${c.key}`, label: `${left.name} · ${columnName(c)}` })) : []),
    ...(right ? right.columns.filter(summable).map((c) => ({ value: `right:${c.key}`, label: `${right.name} · ${columnName(c)}` })) : []),
  ];
  const setTotal = (index: number, next: TotalDraft) =>
    setTotals((current) => current.map((t, i) => (i === index ? next : t)));

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
    >
      <ModalContent className='sm:max-w-[760px]'>
        <ModalHeader>
          <div>
            <p className='eyebrow'>Tính tổng</p>
            <DialogTitle asChild>
              <h3 className='mt-0.5 mb-0'>Cộng các cột của một hoặc hai bảng</h3>
            </DialogTitle>
          </div>
          <ModalCloseButton label='Đóng' />
        </ModalHeader>
        <ModalBody>
          {!schemas && !error && <p className='muted'>Đang đọc khai báo cột…</p>}
          {schemas && !left && <p className='finding-sub'>Tệp Excel nối vào cổng trái chưa có khai báo cột.</p>}
          {left && (
            <>
              <p className='finding-sub mt-0'>
                Mỗi tổng cộng mọi dòng của các cột đã chọn ({left.name}
                {right ? ` và ${right.name}` : ''}). Chỉ chọn được cột Tiền hoặc Số lượng. Ô trống hoặc không hợp lệ
                làm tổng đó chưa có giá trị, không tính là 0. Nối bước này vào Kiểm tra để so các tổng.
              </p>
              <ul className='m-0 grid list-none gap-3 p-0'>
                {totals.map((total, index) => (
                  <li
                    key={total.id}
                    className='grid gap-2 rounded-md border p-3'
                    aria-label={total.name || `Tổng ${index + 1}`}
                  >
                    <div className='flex items-center gap-2'>
                      <Input
                        aria-label={`Tên tổng ${index + 1}`}
                        value={total.name}
                        maxLength={80}
                        placeholder='Ví dụ: Tổng tiền hàng HDCT'
                        onChange={(event) => setTotal(index, { ...total, name: event.target.value })}
                      />
                      <Button
                        variant='ghost'
                        size='icon-sm'
                        aria-label={`Bỏ tổng ${index + 1}`}
                        title='Bỏ tổng'
                        onClick={() => setTotals(totals.filter((_, i) => i !== index))}
                      >
                        <X aria-hidden />
                      </Button>
                    </div>
                    {total.columns.map((c, at) => (
                      <div
                        key={at}
                        className='flex items-center gap-2 pl-4'
                      >
                        <span
                          className='w-4 text-muted-foreground'
                          aria-hidden
                        >
                          {at === 0 ? '' : '+'}
                        </span>
                        <Select
                          aria-label={`Cột ${at + 1} của tổng ${index + 1}`}
                          value={c.column ? `${c.side}:${c.column}` : ''}
                          onChange={(event) => {
                            const [side, column] = event.target.value.split(':') as [TotalSide, string];
                            setTotal(index, {
                              ...total,
                              columns: total.columns.map((x, i) => (i === at ? { side, column } : x)),
                            });
                          }}
                        >
                          <option value=''>Chọn cột</option>
                          {options.map((o) => (
                            <option
                              key={o.value}
                              value={o.value}
                            >
                              {o.label}
                            </option>
                          ))}
                        </Select>
                        {total.columns.length > 1 && (
                          <Button
                            variant='ghost'
                            size='icon-sm'
                            aria-label={`Bỏ cột ${at + 1} của tổng ${index + 1}`}
                            onClick={() => setTotal(index, { ...total, columns: total.columns.filter((_, i) => i !== at) })}
                          >
                            <X aria-hidden />
                          </Button>
                        )}
                      </div>
                    ))}
                    {total.columns.length < MAX_TOTAL_COLUMNS && (
                      <button
                        type='button'
                        className='link-button justify-self-start pl-10'
                        onClick={() => setTotal(index, { ...total, columns: [...total.columns, { side: 'left', column: '' }] })}
                      >
                        + cột
                      </button>
                    )}
                  </li>
                ))}
              </ul>
              {totals.length < MAX_TOTALS && (
                <Button
                  variant='outline'
                  className='mt-3'
                  onClick={() => setTotals([...totals, { id: nextTotalId(totals), name: '', columns: [{ side: 'left', column: '' }] }])}
                >
                  <Plus aria-hidden /> Thêm tổng
                </Button>
              )}
            </>
          )}
        </ModalBody>
        <ModalFooter>
          <Button
            variant='outline'
            onClick={onClose}
          >
            Hủy
          </Button>
          <span className='finding-sub dialog-foot-note'>{problems.join(' ')}</span>
          <Button
            disabled={!left || problems.length > 0}
            onClick={() =>
              onSave({
                totals: totals.map((t) => ({ id: t.id, name: t.name.trim(), columns: t.columns })),
              })
            }
          >
            Lưu
          </Button>
        </ModalFooter>
      </ModalContent>
    </Dialog>
  );
}
