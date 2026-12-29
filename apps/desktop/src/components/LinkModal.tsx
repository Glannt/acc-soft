import { useContext, useEffect, useState } from 'react';
import type { ReactNode } from 'react';
import { Plus, X } from 'lucide-react';

import { chooseWorkbook, listSourceSchemas, previewLink } from '../api';
import { fileName, formatNumber } from '../lib/format';
import { messageLines } from '../lib/mapping';
import { columnName } from '../lib/reconcileSet';
import { matchesSearch } from '../lib/search';
import { rowsLabel, sourceCellText } from '../lib/sourceRows';
import {
  everyStep,
  readsWorkbook,
  schemaOf,
  tableSource,
  upstreamColumns,
} from '../lib/tableFilter';
import {
  LINK_OPS,
  MAX_LINK_CONDITIONS,
  MAX_LINK_KEYS,
  comparable,
  linkDraft,
  linkParams,
  linkProblems,
  newLink,
  toggleColumn,
} from '../lib/tableLink';
import type { LinkDraft, LinkOp, LinkPair, LinkSide } from '../lib/tableLink';
import { useToast } from '../lib/toast';
import { stepCodeText } from '../lib/workflow';
import type { Definition } from '../lib/workflowEditor';
import type { LinkPreview, SchemaColumn, SourceRecord } from '../types';
import { Badge } from './Badge';
import { CheckState } from './CheckState';
import { FilterMenu, FilterSwitch } from './FilterMenu';
import { DialogFrame, ReadOnlyModal } from './Modal';
import { SearchBox } from './SearchBox';
import { Select } from './Select';
import { StepGuide } from './StepGuide';
import { Button } from './ui/button';
import { Checkbox } from './ui/checkbox';
import { Field, FieldLabel } from './ui/field';
import { Input } from './ui/input';

interface Side {
  name: string;
  columns: SchemaColumn[];
}

/** Cells shown of a record in the preview. */
const PREVIEW_CELLS = 6;

/**
 * CR-044 §4, §6: a "Ghép bảng" step as a sentence, with a try on sample files
 * that says which rows match and why the others do not. Works on a copy; the
 * core joins the tables.
 */
export function LinkModal({
  definition,
  nodeId,
  stepTitle,
  stepLabel,
  onSave,
  onClose,
}: {
  definition: Definition;
  nodeId: string;
  stepTitle: string;
  /** A file step in words, for its sample file. */
  stepLabel: (id: string) => string;
  onSave: (params: Record<string, unknown>) => void;
  onClose: () => void;
}) {
  const params = definition.nodes.find((n) => n.id === nodeId)?.params ?? {};
  const upstreams = {
    left: tableSource(definition, nodeId, 'left'),
    right: tableSource(definition, nodeId, 'right'),
  };
  const canEdit = useContext(ReadOnlyModal) === null;
  const [sides, setSides] = useState<{ left: Side; right: Side } | null>(null);
  const [draft, setDraft] = useState<LinkDraft | null>(null);
  const [query, setQuery] = useState('');
  const [takenOnly, setTakenOnly] = useState(false);
  const [paths, setPaths] = useState<Record<string, string>>({});
  const [search, setSearch] = useState('');
  const [preview, setPreview] = useState<LinkPreview | null>(null);
  const [busy, setBusy] = useState(false);
  const [errors, setErrors] = useState<string[] | null>(null);
  useToast(errors, 'error', 'Chưa làm được');

  useEffect(() => {
    listSourceSchemas()
      .then((schemas) => {
        const side = (port: LinkSide): Side => {
          const upstream = upstreams[port];
          const schema = upstream && schemaOf(upstream.source, schemas)?.definition;
          return {
            name: schema ? schema.code || schema.name : '',
            columns: upstream ? upstreamColumns(upstream, schemas) : [],
          };
        };
        const found = { left: side('left'), right: side('right') };
        setSides(found);
        setDraft(linkDraft(params) ?? newLink(definition, found.left.columns, found.right.columns));
      })
      .catch((cause) => setErrors(messageLines(cause)));
    // The dialog covers the canvas: the step cannot change under it.
  }, []);

  const left = sides?.left.columns ?? [];
  const right = sides?.right.columns ?? [];
  const ready = draft !== null && left.length > 0 && right.length > 0;
  const problems = ready ? linkProblems(draft, left, right) : [];
  const update = (patch: Partial<LinkDraft>) => {
    setDraft((current) => current && { ...current, ...patch });
    setPreview(null);
  };

  /** One side of a pair; only columns that can be compared with the other side. */
  const columnSelect = (
    side: LinkSide,
    label: string,
    pair: LinkPair,
    onChange: (key: string) => void,
    allowed: (column: SchemaColumn, other: SchemaColumn | undefined) => boolean,
  ) => {
    const own = side === 'left' ? left : right;
    const other =
      side === 'left'
        ? right.find((c) => c.key === pair.right)
        : left.find((c) => c.key === pair.left);
    const value = pair[side];
    const gone = value !== '' && !own.some((c) => c.key === value);
    return (
      <Select
        className='w-auto max-w-[240px]'
        aria-label={label}
        value={value}
        onChange={(event) => onChange(event.target.value)}
      >
        <option value=''>Chọn cột</option>
        {gone && <option value={value}>{`${value} (không còn)`}</option>}
        {own
          .filter((c) => c.key === value || allowed(c, other))
          .map((c) => (
            <option
              key={c.key}
              value={c.key}
            >
              {columnName(c)}
            </option>
          ))}
      </Select>
    );
  };
  const fits = (op: LinkOp) => (c: SchemaColumn, other: SchemaColumn | undefined) =>
    comparable(c, other ?? c, op);
  const isTime = (c: SchemaColumn) => c.type === 'DATE_TIME';

  const patchAt = <T,>(items: T[], index: number, patch: Partial<T>) =>
    items.map((item, i) => (i === index ? { ...item, ...patch } : item));

  const files = [
    ...new Map(
      [...everyStep(upstreams.left), ...everyStep(upstreams.right)]
        .filter((n) => readsWorkbook(n.type))
        .map((n) => [n.id, n]),
    ).keys(),
  ];
  const tryOut = async () => {
    if (!draft) {
      return;
    }
    setBusy(true);
    try {
      const nodes = definition.nodes.map((n) =>
        n.id === nodeId ? { ...n, params: linkParams(params, draft) } : n,
      );
      const picked = Object.fromEntries(files.map((id) => [id, [paths[id]!]]));
      setPreview(await previewLink({ ...definition, nodes }, nodeId, picked, search));
      setErrors(null);
    } catch (cause) {
      const { code, message } = cause as { code?: string; message?: string };
      setErrors(
        code === 'WORKFLOW_FAILED' && message
          ? [stepCodeText(message) ?? 'Một bước phía trước chưa chạy được trên các tệp mẫu.', `Mã lỗi ${message}`]
          : messageLines(cause),
      );
    } finally {
      setBusy(false);
    }
  };

  const section = (side: LinkSide) => {
    const own = side === 'left' ? left : right;
    const taken = draft?.columns.filter((c) => c.side === side) ?? [];
    const gone = taken
      .filter((t) => !own.some((c) => c.key === t.column))
      .map((t): SchemaColumn => ({ key: t.column, label: `${t.column} (không còn)`, type: 'TEXT', required: false }));
    return [...own, ...gone]
      .map((column) => ({ side, column, taken: taken.find((t) => t.column === column.key) }))
      .filter(
        (row) =>
          (!takenOnly || row.taken) &&
          matchesSearch(query, [columnName(row.column), row.taken?.name ?? null]),
      );
  };
  const rows = [...section('left'), ...section('right')];

  return (
    <DialogFrame
      eyebrow='Dò và ghép bảng'
      guide={<StepGuide kind='table.link' />}
      title={stepTitle}
      closeLabel='Đóng ghép bảng'
      onClose={onClose}
      className='max-w-[1180px] w-6xl'
      status={ready && <CheckState problems={problems.length} />}
      footer={
        <>
          <Button
            variant='outline'
            onClick={onClose}
          >
            Hủy
          </Button>
          <span className='finding-sub dialog-foot-note'>{problems.join(' ')}</span>
          <Button
            disabled={!ready || problems.length > 0}
            onClick={() => draft && onSave(linkParams(params, draft))}
          >
            Lưu
          </Button>
        </>
      }
      preview={
        ready && canEdit ? (
          <section aria-label='Thử trên tệp mẫu'>
            <h4 className='reconcile-heading'>Thử trên tệp mẫu</h4>
            <div className='flex flex-wrap items-center gap-2'>
              {files.map((id) => (
                <Button
                  key={id}
                  variant='outline'
                  onClick={async () => {
                    const path = await chooseWorkbook('excel');
                    if (path) {
                      setPaths((current) => ({ ...current, [id]: path }));
                      setPreview(null);
                    }
                  }}
                >
                  {stepLabel(id)}: {paths[id] ? fileName(paths[id]) : 'chọn tệp…'}
                </Button>
              ))}
            </div>
            <form
              className='table-tools'
              onSubmit={(event) => {
                event.preventDefault();
                void tryOut();
              }}
            >
              <SearchBox
                value={search}
                onChange={setSearch}
                label='Tìm dòng bảng trái'
                placeholder='Tìm mã, tên hàng, số tiền…'
              />
              <Button
                type='submit'
                variant='outline'
                disabled={busy || problems.length > 0 || files.some((id) => !paths[id])}
              >
                {busy ? 'Đang ghép…' : 'Ghép thử'}
              </Button>
            </form>
            {preview && <PreviewLines preview={preview} />}
          </section>
        ) : undefined
      }
    >
      {!sides && !errors && <p className='muted'>Đang đọc khai báo cột…</p>}
      {sides && !ready && (
        <p className='finding-sub'>Nối hai bảng đã khai báo cột vào cổng trái và cổng phải trước.</p>
      )}
      {ready && (
        <div className='flex flex-col gap-4'>
          <Field className='max-w-[420px]'>
            <FieldLabel htmlFor={`${nodeId}-link-name`}>Tên bảng ghép vào</FieldLabel>
            <Input
              id={`${nodeId}-link-name`}
              value={draft.name}
              maxLength={80}
              placeholder='Ví dụ: Đơn mua mới'
              onChange={(event) => update({ name: event.target.value })}
            />
          </Field>
          <div className='flex flex-col gap-2'>
            <p className='m-0'>
              Với mỗi dòng của bảng trái <strong>{sides!.left.name}</strong>, lấy mọi dòng của bảng phải{' '}
              <strong>{sides!.right.name}</strong> mà:
            </p>
            {draft.keys.map((pair, index) => (
              <Line
                key={`k${index}`}
                first={index === 0}
                remove={
                  draft.keys.length > 1
                    ? { label: `Bỏ cặp cột ${index + 1}`, act: () => update({ keys: draft.keys.filter((_, i) => i !== index) }) }
                    : undefined
                }
              >
                {columnSelect('left', `Cột trái ${index + 1}`, pair, (v) => update({ keys: patchAt(draft.keys, index, { left: v }) }), fits('EQ'))}
                <span>bằng</span>
                {columnSelect('right', `Cột phải ${index + 1}`, pair, (v) => update({ keys: patchAt(draft.keys, index, { right: v }) }), fits('EQ'))}
              </Line>
            ))}
            {draft.conditions.map((c, index) => (
              <Line
                key={`c${index}`}
                remove={{
                  label: `Bỏ điều kiện ${index + 1}`,
                  act: () => update({ conditions: draft.conditions.filter((_, i) => i !== index) }),
                }}
              >
                {columnSelect('left', `Cột trái của điều kiện ${index + 1}`, c, (v) => update({ conditions: patchAt(draft.conditions, index, { left: v }) }), fits(c.op))}
                <Select
                  className='w-auto'
                  aria-label={`Phép so của điều kiện ${index + 1}`}
                  value={c.op}
                  onChange={(event) => update({ conditions: patchAt(draft.conditions, index, { op: event.target.value as LinkOp }) })}
                >
                  {LINK_OPS.map(({ op, label }) => (
                    <option
                      key={op}
                      value={op}
                    >
                      {label}
                    </option>
                  ))}
                </Select>
                {columnSelect('right', `Cột phải của điều kiện ${index + 1}`, c, (v) => update({ conditions: patchAt(draft.conditions, index, { right: v }) }), fits(c.op))}
              </Line>
            ))}
            {draft.time && (
              <Line remove={{ label: 'Bỏ lệch giờ', act: () => update({ time: null }) }}>
                {columnSelect('right', 'Giờ của bảng phải', draft.time, (v) => update({ time: { ...draft.time!, right: v } }), isTime)}
                <span>từ</span>
                <Minutes
                  label='Số phút trước'
                  value={draft.time.before}
                  onChange={(before) => update({ time: { ...draft.time!, before } })}
                />
                <span>phút trước đến</span>
                <Minutes
                  label='Số phút sau'
                  value={draft.time.after}
                  onChange={(after) => update({ time: { ...draft.time!, after } })}
                />
                <span>phút sau</span>
                {columnSelect('left', 'Giờ của bảng trái', draft.time, (v) => update({ time: { ...draft.time!, left: v } }), isTime)}
                <span className='finding-sub'>Để trống: không giới hạn.</span>
              </Line>
            )}
            {canEdit && (
              <div className='flex flex-wrap gap-2'>
                {draft.keys.length < MAX_LINK_KEYS && (
                  <Button
                    variant='outline'
                    onClick={() => update({ keys: [...draft.keys, { left: '', right: '' }] })}
                  >
                    <Plus aria-hidden /> Cặp cột bằng nhau
                  </Button>
                )}
                {draft.conditions.length < MAX_LINK_CONDITIONS && (
                  <Button
                    variant='outline'
                    onClick={() => update({ conditions: [...draft.conditions, { left: '', op: 'NE', right: '' }] })}
                  >
                    <Plus aria-hidden /> Điều kiện
                  </Button>
                )}
                {!draft.time && (
                  <Button
                    variant='outline'
                    onClick={() => update({ time: { left: '', right: '', before: '', after: '' } })}
                  >
                    <Plus aria-hidden /> Lệch giờ
                  </Button>
                )}
              </div>
            )}
          </div>
          <p className='finding-sub m-0'>
            Dòng trái không ghép được vẫn được giữ. Dòng trái có nhiều dòng khớp thì lặp lại, mỗi dòng khớp một lần: cộng
            cột của bảng trái sau bước này sẽ bị nhân lên. Nếu tệp ghi một đơn trên nhiều dòng, hãy Gom dòng theo mã đơn
            trước khi ghép, nếu không tiền cũng bị nhân lên.
          </p>

          <section aria-label='Cột lấy ra'>
            <h4 className='reconcile-heading'>Cột lấy ra ({draft.columns.length})</h4>
            <div className='table-tools'>
              <SearchBox
                value={query}
                onChange={setQuery}
                label='Tìm cột'
                placeholder='Tìm cột theo tên'
              />
              <FilterMenu active={takenOnly ? 1 : 0}>
                <FilterSwitch
                  label='Chỉ cột đang lấy'
                  checked={takenOnly}
                  onChange={setTakenOnly}
                />
              </FilterMenu>
            </div>
            <div className='table-frame'>
              <table aria-label='Cột lấy ra của hai bảng'>
                <thead>
                  <tr>
                    <th scope='col'>Bảng</th>
                    <th scope='col'>Cột</th>
                    <th scope='col'>Tên sau khi ghép</th>
                  </tr>
                </thead>
                <tbody>
                  {rows.length === 0 && (
                    <tr>
                      <td
                        colSpan={3}
                        className='muted'
                      >
                        Không có cột nào khớp.
                      </td>
                    </tr>
                  )}
                  {rows.map(({ side, column, taken }) => {
                    const where = side === 'left' ? 'Trái' : 'Phải';
                    const name = `${columnName(column)} (bảng ${where.toLowerCase()})`;
                    return (
                      <tr key={`${side}:${column.key}`}>
                        <td>{where}</td>
                        <td>
                          <label className='flex items-center gap-2'>
                            <Checkbox
                              checked={taken !== undefined}
                              aria-label={`Lấy ${name}`}
                              onCheckedChange={(on) => update(toggleColumn(draft, side, column, on === true))}
                            />
                            {columnName(column)}
                          </label>
                        </td>
                        <td>
                          {taken && (
                            <Input
                              aria-label={`Tên mới của ${name}`}
                              className='h-8'
                              value={taken.name}
                              maxLength={80}
                              onChange={(event) =>
                                update({
                                  columns: draft.columns.map((c) => (c === taken ? { ...c, name: event.target.value } : c)),
                                })
                              }
                            />
                          )}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
            <p className='finding-sub'>
              Thêm ba cột: Kết quả ghép, Số dòng khớp, Số lần dùng (một dòng bảng phải khớp với bao nhiêu dòng bảng trái; bảng
              trái đã qua một bước ghép trước thì dòng lặp lại cũng được đếm).
            </p>
          </section>
        </div>
      )}
    </DialogFrame>
  );
}

/** One condition of the sentence, with its remove button. */
function Line({
  first = false,
  remove,
  children,
}: {
  first?: boolean;
  remove?: { label: string; act: () => void };
  children: ReactNode;
}) {
  return (
    <div className='flex flex-wrap items-center gap-2 pl-4'>
      {!first && <span>và</span>}
      {children}
      {remove && (
        <Button
          variant='ghost'
          size='icon-sm'
          aria-label={remove.label}
          title={remove.label}
          onClick={remove.act}
        >
          <X aria-hidden />
        </Button>
      )}
    </div>
  );
}

function Minutes({ label, value, onChange }: { label: string; value: string; onChange: (value: string) => void }) {
  return (
    <Input
      aria-label={label}
      inputMode='numeric'
      className='h-8 w-20'
      value={value}
      maxLength={6}
      onChange={(event) => onChange(event.target.value)}
    />
  );
}

/** The first cells with a value of a record, in words. */
const inWords = (record: SourceRecord, columns: SchemaColumn[]) =>
  columns
    .filter((c) => record.cells[c.key] && record.cells[c.key]!.value.kind !== 'MISSING')
    .slice(0, PREVIEW_CELLS)
    .map((c) => `${columnName(c)}: ${sourceCellText(record.cells[c.key])}`)
    .join(' · ');
const rowsOf = (record: SourceRecord) => rowsLabel(record.group_rows?.length ? record.group_rows : [record.row]);

/** Each left row with its candidates: those that match, and why the others do not. */
function PreviewLines({ preview }: { preview: LinkPreview }) {
  return (
    <>
      <p
        className='finding-sub'
        role='status'
      >
        {formatNumber(preview.total)} dòng bảng trái
        {preview.total > preview.lines.length && ` · hiện ${formatNumber(preview.lines.length)} dòng đầu, tìm để xem dòng khác`}
      </p>
      <ul className='m-0 grid list-none gap-3 p-0'>
        {preview.lines.map((line, index) => (
          <li
            key={index}
            className='rounded-md border bg-surface p-3'
          >
            <p className='m-0'>
              <Badge tone={line.matches > 0 ? 'ok' : 'warn'}>
                {line.result}
                {line.matches > 1 && ` ${formatNumber(line.matches)} dòng`}
              </Badge>{' '}
              Dòng {rowsOf(line.record)} · {inWords(line.record, preview.left_columns)}
            </p>
            {line.candidate_total === 0 ? (
              <p className='finding-sub mb-0'>Không có dòng bảng phải nào cùng giá trị ở các cột phải bằng nhau.</p>
            ) : (
              <ul className='mt-2 mb-0 grid gap-1 pl-4'>
                {line.candidates.map((c, at) => (
                  <li key={at}>
                    <strong>{c.matched ? 'Khớp' : 'Loại'}</strong>
                    {c.reasons.length > 0 && ` (${c.reasons.join('; ')})`} · dòng {rowsOf(c.record)} ·{' '}
                    {inWords(c.record, preview.right_columns)}
                  </li>
                ))}
                {line.candidate_total > line.candidates.length && (
                  <li className='muted'>Còn {formatNumber(line.candidate_total - line.candidates.length)} dòng nữa.</li>
                )}
              </ul>
            )}
          </li>
        ))}
      </ul>
    </>
  );
}
