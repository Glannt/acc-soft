import { useId, useState, type ReactNode } from 'react';
import { Plus } from 'lucide-react';
import { formatNumber } from '../lib/format';
import { COLUMN_TYPES } from '../lib/sourceSchema';
import type {
  ReportSection,
  ReportTableCatalog,
  ReportTableSpec,
  RowGroup,
  TotalRowKind,
} from '../types';
import { Badge } from './Badge';
import { Button } from './ui/button';
import { Checkbox } from './ui/checkbox';
import { Input } from './ui/input';
import { Switch } from './ui/switch';
import { Tabs, TabsContent, TabsList, TabsTrigger } from './ui/tabs';

/** CR-038: most tables one report gives (Rust `MAX_TABLES`). */
export const MAX_TABLES = 8;

const KINDS: { kind: TotalRowKind; label: string }[] = [
  { kind: 'SECTION_TOTAL', label: 'Tổng phần' },
  { kind: 'PAYMENT_METHOD', label: 'Phương thức' },
  { kind: 'PAYMENT_ACCOUNT', label: 'Tài khoản' },
];
const SECTIONS: { section: ReportSection; label: string }[] = [
  { section: 'INVOICE', label: 'Hóa đơn' },
  { section: 'RETURN', label: 'Trả hàng' },
];

const typeLabel = (type: string) =>
  COLUMN_TYPES.find((t) => t.type === type)?.label ?? type;

const hasGroup = (
  rows: RowGroup[],
  kind: TotalRowKind,
  section: ReportSection,
) => rows.some((r) => r.kind === kind && r.section === section);

/** A table key not used yet: `totals_2`, `totals_3`… */
function freeKey(tables: ReportTableSpec[]): string {
  for (let n = 2; ; n += 1) {
    const key = `totals_${n}`;
    if (!tables.some((t) => t.key === key)) {
      return key;
    }
  }
}

/**
 * CR-038 §3.3: the end-of-day preset's tables, one tab each: "Dùng", name,
 * its row groups (total tables) and its columns. The user may add total
 * tables up to 8 and remove them; "Chứng từ" stays and holds the row filter.
 */
export function ReportTablesEditor({
  tables,
  catalog,
  counts,
  onChange,
  onRecount,
  documentsExtra,
}: {
  tables: ReportTableSpec[];
  catalog: ReportTableCatalog;
  /** Rows per table from "Đọc thử", by key. */
  counts: Record<string, number> | null;
  onChange: (tables: ReportTableSpec[]) => void;
  /** Reads the chosen sample file again with the tables as they are now. */
  onRecount?: () => void;
  /** Shown in the "Chứng từ" tab: the report's row filter is about documents only. */
  documentsExtra?: ReactNode;
}) {
  const uid = useId();
  const [active, setActive] = useState('documents');
  const shown = tables.some((t) => t.key === active) ? active : 'documents';
  const add = () => {
    const key = freeKey(tables);
    onChange([
      ...tables,
      { key, name: 'Bảng tổng mới', enabled: true, rows: [] },
    ]);
    setActive(key);
  };
  const set = (index: number, patch: Partial<ReportTableSpec>) =>
    onChange(tables.map((t, i) => (i === index ? { ...t, ...patch } : t)));

  return (
    <Tabs
      value={shown}
      onValueChange={setActive}
      className='report-tables'
    >
      <div className='report-tables-bar'>
        <TabsList aria-label='Các bảng của báo cáo'>
          {tables.map((t) => (
            <TabsTrigger
              key={t.key}
              value={t.key}
              className={t.enabled ? undefined : 'opacity-60'}
            >
              {t.name || '(chưa đặt tên)'}
              {counts?.[t.key] !== undefined && t.enabled && (
                <span className='finding-sub'>
                  {formatNumber(counts[t.key])}
                </span>
              )}
            </TabsTrigger>
          ))}
        </TabsList>
        <Button
          variant='ghost'
          size='icon'
          aria-label='Thêm bảng tổng'
          title={
            tables.length >= MAX_TABLES
              ? `Tối đa ${MAX_TABLES} bảng.`
              : 'Thêm bảng tổng'
          }
          disabled={tables.length >= MAX_TABLES}
          onClick={add}
        >
          <Plus />
        </Button>
        {onRecount && !counts && (
          <Button
            variant='outline'
            size='sm'
            className='ml-auto'
            onClick={onRecount}
          >
            Đếm lại số dòng
          </Button>
        )}
      </div>
      {tables.map((table, index) => {
        const documents = table.key === 'documents';
        const columns = documents ? catalog.documents : catalog.totals;
        const off = table.off ?? [];
        const rows = table.rows ?? [];
        const count = counts?.[table.key];
        return (
          <TabsContent
            key={table.key}
            value={table.key}
          >
            <section
              className={`report-table-card${table.enabled ? '' : ' is-muted'}`}
              aria-label={`Bảng ${table.name}`}
            >
              <header className='report-table-head'>
                <Switch
                  aria-label={`Dùng bảng ${table.name}`}
                  checked={table.enabled}
                  onCheckedChange={(enabled) => set(index, { enabled })}
                />
                <Input
                  type='text'
                  aria-label='Tên bảng'
                  value={table.name}
                  maxLength={80}
                  onChange={(event) => set(index, { name: event.target.value })}
                />
                {count !== undefined && table.enabled && (
                  <Badge tone='info'>{formatNumber(count)} dòng</Badge>
                )}
                {!documents && (
                  <Button
                    variant='ghost'
                    size='sm'
                    onClick={() => {
                      onChange(tables.filter((_, i) => i !== index));
                      setActive('documents');
                    }}
                  >
                    Bỏ bảng
                  </Button>
                )}
              </header>
              {documents && documentsExtra}
              {!documents && (
                <div
                  className='report-table-groups'
                  role='group'
                  aria-label='Nhóm dòng'
                >
                  <span className='aside-label'>Nhóm dòng</span>
                  {SECTIONS.map((s) =>
                    KINDS.map((k) => {
                      const id = `${uid}-${table.key}-${k.kind}-${s.section}`;
                      const on = hasGroup(rows, k.kind, s.section);
                      return (
                        <label
                          key={id}
                          htmlFor={id}
                          className='report-table-group'
                        >
                          <Checkbox
                            id={id}
                            checked={on}
                            onCheckedChange={(checked) =>
                              set(index, {
                                rows:
                                  checked === true
                                    ? [
                                        ...rows,
                                        { kind: k.kind, section: s.section },
                                      ]
                                    : rows.filter(
                                        (r) =>
                                          !(
                                            r.kind === k.kind &&
                                            r.section === s.section
                                          ),
                                      ),
                              })
                            }
                          />
                          {k.label} · {s.label}
                        </label>
                      );
                    }),
                  )}
                </div>
              )}
              <div className='table-frame mapping-table'>
                <table>
                  <thead>
                    <tr>
                      <th>Dùng</th>
                      <th>Tên cột</th>
                      <th>Kiểu</th>
                      <th>Mã</th>
                    </tr>
                  </thead>
                  <tbody>
                    {columns.map((c) => {
                      const used = !off.includes(c.key);
                      return (
                        <tr
                          key={c.key}
                          className={used ? undefined : 'is-muted'}
                        >
                          <td>
                            <Checkbox
                              aria-label={`Dùng cột ${c.label ?? c.key} của bảng ${table.name}`}
                              checked={used}
                              onCheckedChange={(on) =>
                                set(index, {
                                  off:
                                    on === true
                                      ? off.filter((k) => k !== c.key)
                                      : [...off, c.key],
                                })
                              }
                            />
                          </td>
                          <td>{c.label ?? c.key}</td>
                          <td>{typeLabel(c.type)}</td>
                          <td>
                            <code>{c.key}</code>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </section>
          </TabsContent>
        );
      })}
    </Tabs>
  );
}
