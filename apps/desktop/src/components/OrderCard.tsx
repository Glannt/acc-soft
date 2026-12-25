import { useEffect, useState } from 'react';

import { readCardLines } from '../api';
import { errorMessage } from '../lib/errors';
import { fileName } from '../lib/format';
import { columnName } from '../lib/reconcileSet';
import { sourceCellText } from '../lib/sourceRows';
import { cardOf, cardParts, sameLeft } from '../lib/tableLink';
import type { CardLines, FilterTable, SchemaColumn, SourceRecord, SourceRow, TableFile } from '../types';
import { FilterMenu, FilterSwitch } from './FilterMenu';
import { ModalBody, ModalCloseButton, ModalContent, ModalHeader } from './Modal';
import { Dialog, DialogTitle } from './ui/dialog';

const hiddenKey = (schema: string) => `acc-soft.card.hidden.${schema}`;
const readHidden = (schema: string): string[] => {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(hiddenKey(schema)) ?? '[]');
    return Array.isArray(saved) ? saved.map(String) : [];
  } catch {
    return [];
  }
};

/**
 * CR-044 §6 "Thẻ đơn": one record of a joined table with every line of each
 * order on it, read again from the files of the run. The columns are the
 * user's own; which of them show is kept on this computer.
 */
export function OrderCard({
  table,
  record,
  head,
  onClose,
}: {
  table: FilterTable;
  record: SourceRecord;
  /** Columns the user's "Gom nhóm" steps take once per order. */
  head: Set<string>;
  onClose: () => void;
}) {
  const same = sameLeft(table.rows, record);
  const parts = cardParts(same, table.parts ?? []);
  const sources = table.sources ?? [];
  // The columns seen so far of each declaration, for the choice of what shows.
  const [columns, setColumns] = useState<Record<string, SchemaColumn[]>>({});
  const [hidden, setHidden] = useState<Record<string, string[]>>({});
  const hiddenOf = (schema: string) => hidden[schema] ?? readHidden(schema);
  const toggle = (schema: string, key: string, on: boolean) => {
    const next = on ? hiddenOf(schema).filter((k) => k !== key) : [...hiddenOf(schema), key];
    localStorage.setItem(hiddenKey(schema), JSON.stringify(next));
    setHidden((current) => ({ ...current, [schema]: next }));
  };
  const missing = (part: string) => {
    const column = table.columns.find((c) => c.label === `${part} · Kết quả ghép`);
    // A later step may have dropped or renamed the column: then the reason is not known here.
    if (!column) {
      return 'Không có dòng ghép: không tìm thấy trong các tệp đã nạp, hoặc dữ liệu chưa đủ để ghép.';
    }
    return sourceCellText(record.cells[column.key]) === 'Không ghép được'
      ? 'Dữ liệu chưa đủ để ghép.'
      : 'Không có trong các tệp đã nạp.';
  };
  const off = Object.keys(columns).reduce(
    (sum, schema) => sum + columns[schema]!.filter((c) => hiddenOf(schema).includes(c.key)).length,
    0,
  );
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
    >
      <ModalContent className='sm:max-w-[1180px]'>
        <ModalHeader>
          <div>
            <p className='eyebrow'>Thẻ đơn</p>
            <DialogTitle asChild>
              <h3 className='mt-0.5 mb-0'>{parts.map((p) => p.name).join(' · ')}</h3>
            </DialogTitle>
          </div>
          <div className='flex items-center gap-2'>
            <FilterMenu
              active={off}
              label='Cột hiện trên thẻ'
              className='max-h-[60vh] w-[min(320px,calc(100vw-48px))] overflow-y-auto'
            >
              {Object.entries(columns).map(([schema, all]) => (
                <div
                  key={schema}
                  className='grid gap-2'
                  role='group'
                  aria-label={schema}
                >
                  {all.map((c) => (
                    <FilterSwitch
                      key={c.key}
                      label={columnName(c)}
                      checked={!hiddenOf(schema).includes(c.key)}
                      onChange={(on) => toggle(schema, c.key, on)}
                    />
                  ))}
                </div>
              ))}
            </FilterMenu>
            <ModalCloseButton label='Đóng' />
          </div>
        </ModalHeader>
        <ModalBody>
          {table.filteredRows > 0 && (
            <p className='finding-sub'>Có dòng đã bị lọc khi đọc tệp hoặc ở bước Lọc bảng; đơn chỉ khớp ở dòng bị lọc không hiện trên thẻ.</p>
          )}
          {table.total > table.rows.length && (
            <p className='finding-sub'>
              Bảng chỉ hiện {table.rows.length} dòng đầu nên thẻ có thể thiếu dòng khớp nằm ngoài phần đó.
            </p>
          )}
          <div className='grid gap-4 lg:grid-cols-2'>
            {parts.map((part, index) => (
              <section
                key={index}
                aria-label={part.name}
                className='min-w-0'
              >
                <h4 className='run-diagram-title'>
                  {part.name}
                  {part.orders.length > 1 && ` (${part.orders.length})`}
                </h4>
                {part.orders.length === 0 && <p className='muted'>{missing(part.name)}</p>}
                {part.orders.map((rows) => (
                  <Order
                    key={JSON.stringify(rows)}
                    rows={rows}
                    sources={sources}
                    head={head}
                    hiddenOf={hiddenOf}
                    onColumns={(schema, all) => setColumns((current) => ({ ...current, [schema]: all }))}
                  />
                ))}
              </section>
            ))}
          </div>
        </ModalBody>
      </ModalContent>
    </Dialog>
  );
}

/** The lines of one order: what it says once, then a line per product. */
function Order({
  rows,
  sources,
  head,
  hiddenOf,
  onColumns,
}: {
  rows: SourceRow[];
  sources: TableFile[];
  head: Set<string>;
  hiddenOf: (schema: string) => string[];
  onColumns: (schema: string, columns: SchemaColumn[]) => void;
}) {
  const [read, setRead] = useState<{ source: TableFile; lines: CardLines }[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    const byFile = new Map<number, number[]>();
    for (const row of rows) {
      const [file, number] = typeof row === 'number' ? [0, row] : row;
      byFile.set(file, [...(byFile.get(file) ?? []), number]);
    }
    Promise.all(
      [...byFile].map(async ([file, numbers]) => {
        const source = sources[file];
        if (!source) {
          throw new Error('Không tìm thấy tệp của đơn này trong lần chạy.');
        }
        return { source, lines: await readCardLines(source, numbers) };
      }),
    )
      .then((found) => {
        if (live) {
          found.forEach(({ source, lines }) => onColumns(source.schema, lines.columns));
          setRead(found);
        }
      })
      .catch((cause) => live && setError(errorMessage(cause)));
    return () => {
      live = false;
    };
    // One order for the life of this block (its key is the rows).
  }, []);
  if (error) {
    return <p role='alert'>{error}</p>;
  }
  return (
    <div className='mb-3 rounded-md border p-3'>
      {!read && <p className='muted m-0'>Đang đọc tệp…</p>}
      {read?.map(({ source, lines }) => {
        const shown = cardOf(lines.columns, head, hiddenOf(source.schema));
        const texts = (key: string) => [...new Set(lines.rows.map((r) => sourceCellText(r.cells[key])))].join(' / ');
        return (
          <div key={source.path}>
            {shown.head.length > 0 && (
              <dl className='wf-facts'>
                {shown.head.map((c) => (
                  <div key={c.key}>
                    <dt>{columnName(c)}</dt>
                    <dd>{texts(c.key)}</dd>
                  </div>
                ))}
              </dl>
            )}
            {shown.line.length > 0 && (
              <div className='table-frame'>
                <table>
                  <caption className='sr-only'>Các dòng của đơn</caption>
                  <thead>
                    <tr>
                      <th scope='col'>Dòng</th>
                      {shown.line.map((c) => (
                        <th
                          key={c.key}
                          scope='col'
                        >
                          {columnName(c)}
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {lines.rows.map((r) => (
                      <tr key={String(r.row)}>
                        <td>{String(r.row)}</td>
                        {shown.line.map((c) => (
                          <td key={c.key}>{sourceCellText(r.cells[c.key])}</td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
            <p className='finding-sub mb-0'>
              {fileName(source.path)} · dòng {lines.rows.map((r) => r.row).join(', ')}
            </p>
          </div>
        );
      })}
    </div>
  );
}
