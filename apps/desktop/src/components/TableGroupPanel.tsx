import { useEffect, useId, useState } from 'react';

import { errorMessage, listSourceSchemas } from '../api';
import { columnName } from '../lib/reconcileSet';
import { matchesSearch } from '../lib/search';
import { COLUMN_TYPES } from '../lib/sourceSchema';
import { columnsAfter, fileTableColumns, parseLines, tableSource } from '../lib/tableFilter';
import {
  MAX_GROUP_BY,
  choiceOf,
  groupOf,
  groupParams,
  groupProblems,
  groupedColumns,
  hasExtremes,
  hows,
  splitDraft,
  splitParam,
  splitProblems,
} from '../lib/tableGroup';
import type { ColumnChoice, DateUnit, GroupHow, SplitDraft } from '../lib/tableGroup';
import type { Definition } from '../lib/workflowEditor';
import type {
  DefinitionVersion,
  SchemaColumn,
  SourceSchemaDefinition,
} from '../types';
import { SearchBox } from './SearchBox';
import { Select } from './Select';
import { StepGuide } from './StepGuide';
import { Button } from './ui/button';
import { Checkbox } from './ui/checkbox';
import { Field, FieldLabel } from './ui/field';
import { Textarea } from './ui/textarea';
import { Dialog, DialogTitle } from "./ui/dialog";
import { ModalBody, ModalCloseButton, ModalContent, ModalFooter, ModalHeader } from "./Modal";
import { useToast } from '../lib/toast';

const HOW_LABELS: Record<GroupHow, string> = {
  drop: 'Bỏ',
  by: 'Nhóm theo',
  once: 'Lấy 1 lần',
  sum: 'Cộng dồn',
  join: 'Gộp chữ',
};

const UNIT_LABELS: Record<DateUnit, string> = {
  time: 'Đúng giờ trong tệp',
  day: 'Theo ngày',
  month: 'Theo tháng',
};

/**
 * CR-027: a "Gom nhóm" step in the inspector: what it groups by and takes,
 * in words, and a button to its dialog. The core groups the table when the
 * workflow runs; nothing is computed here.
 */
export function TableGroupPanel({
  definition,
  nodeId,
  technical,
  unlisted,
  onChange,
}: {
  definition: Definition;
  nodeId: string;
  technical: boolean;
  /** Values the last "Chạy thử" found outside the "Tách thành cột" list. */
  unlisted: string[];
  onChange: (params: Record<string, unknown>) => void;
}) {
  const [open, setOpen] = useState(false);
  const node = definition.nodes.find((n) => n.id === nodeId);
  const group = groupOf(node?.params ?? {});
  if (!tableSource(definition, nodeId, 'table')) {
    return (
      <p className='finding-sub'>
        Nối một Tệp Excel (hoặc một bước Lọc dòng / Gom dòng) vào bước này.
      </p>
    );
  }
  const taken =
    [group.once, group.sum, group.join, group.min, group.max].reduce((n, keys) => n + (keys?.length ?? 0), 0) +
    (group.split ? group.split.values.length + 1 : 0) +
    (group.count ? 1 : 0);
  return (
    <div className='mb-2.5'>
      <p className='finding-sub'>
        {group.group_by.length === 0
          ? 'Chưa chọn cột nhóm theo.'
          : `Nhóm theo ${group.group_by.join(' + ')}; lấy ${taken} cột.`}
      </p>
      <Button
        variant="outline"
        onClick={() => setOpen(true)}
      >
        Chọn cách gom…
      </Button>
      {open && (
        <TableGroupModal
          definition={definition}
          nodeId={nodeId}
          technical={technical}
          unlisted={unlisted}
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

/** The step's dialog: one line per input column with what the step does with it. Works on a copy. */
function TableGroupModal({
  definition,
  nodeId,
  technical,
  unlisted,
  onSave,
  onClose,
}: {
  definition: Definition;
  nodeId: string;
  technical: boolean;
  unlisted: string[];
  onSave: (params: Record<string, unknown>) => void;
  onClose: () => void;
}) {
  const node = definition.nodes.find((n) => n.id === nodeId);
  const upstream = tableSource(definition, nodeId, 'table');
  const [schemas, setSchemas] = useState<
    DefinitionVersion<SourceSchemaDefinition>[] | null
  >(null);
  const [error, setError] = useState<string | null>(null);
  useToast(error, 'error');
  const [choice, setChoice] = useState<Record<string, ColumnChoice>>({});
  const [query, setQuery] = useState('');
  const countId = useId();
  const splitId = useId();
  useEffect(() => {
    listSourceSchemas()
      .then(setSchemas)
      .catch((cause) => setError(errorMessage(cause)));
  }, []);

  const schemaKey =
    typeof upstream?.source.params.schema === 'string'
      ? upstream.source.params.schema
      : '';
  const pinned =
    typeof upstream?.source.params.schema_version === 'number'
      ? upstream.source.params.schema_version
      : null;
  const schema = schemas
    ?.filter((s) => s.key === schemaKey)
    .sort((a, b) => b.version - a.version)
    .find((s) => pinned === null || s.version === pinned);
  const columns: SchemaColumn[] =
    schema && upstream
      ? columnsAfter(
          fileTableColumns(schema, upstream.tableKey),
          upstream.steps,
          schemas ?? [],
        )
      : [];
  const saved = groupOf(node?.params ?? {});
  const [count, setCount] = useState(saved.count === 'lines');
  const [splits, setSplits] = useState(!!saved.split);
  const [split, setSplit] = useState<SplitDraft>(() => splitDraft(saved.split));
  const splitTo = (part: Partial<SplitDraft>) => setSplit((current) => ({ ...current, ...part }));
  const chosen = (key: string) => choice[key] ?? choiceOf(saved, key);
  const change = (key: string, part: Partial<ColumnChoice>) =>
    setChoice((current) => ({ ...current, [key]: { ...chosen(key), ...part } }));
  const params = {
    ...groupParams(
      Object.fromEntries(columns.map((c) => [c.key, chosen(c.key)])),
      columns.map((c) => c.key),
      count,
    ),
    ...(splits ? { split: splitParam(split, saved.split) } : {}),
  };
  const group = groupOf(params);
  const problems = [...groupProblems(group), ...(splits ? splitProblems(split) : [])];
  // Only the values of the column still being split.
  const offered =
    split.column === saved.split?.column
      ? unlisted.filter((v) => !parseLines(split.values).some((l) => l.toLowerCase() === v.toLowerCase()))
      : [];
  const output = groupedColumns(columns, group);
  // The search only hides rows; hidden columns keep their choice.
  const shown = columns.filter(
    (c) =>
      matchesSearch(query, [columnName(c), c.key]),
  );

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
    >
      <ModalContent className='sm:max-w-[900px]'>
        <ModalHeader>
          <div>
            <p className='eyebrow'>Gom dòng</p>
            <DialogTitle asChild>
              <h3 className='mt-0.5 mb-0'>
                Gom các dòng thành một dòng mỗi nhóm
              </h3>
            </DialogTitle>
          </div>
          <ModalCloseButton
            label='Đóng'
            guide={
              <StepGuide kind='table.group'>
                <ul>
                  <li>
                    <strong>Nhóm theo</strong>: các dòng cùng giá trị thành một dòng, ví dụ cùng Mã hóa đơn.
                  </li>
                  <li>
                    <strong>Lấy 1 lần</strong>: số ghi lặp trên mọi dòng của đơn, như Tổng tiền hàng.
                  </li>
                  <li>
                    <strong>Cộng dồn</strong>: cộng từng dòng, như Thành tiền.
                  </li>
                  <li>
                    <strong>Gộp chữ</strong>: nối các chữ khác nhau, như Tên hàng.
                  </li>
                  <li>
                    <strong>Tách thành cột</strong>: mỗi giá trị một cột, ví dụ TM, CK, Ví.
                  </li>
                </ul>
                <p>Có ô trống thì kết quả là chưa đủ dữ liệu, không tính là 0.</p>
              </StepGuide>
            }
          />
        </ModalHeader>
        <ModalBody>
          {!schemas && !error && (
            <p className='muted'>Đang đọc khai báo cột…</p>
          )}
          {schemas && !schema && (
            <p className='finding-sub'>
              Tệp Excel nối vào chưa có khai báo cột.
            </p>
          )}
          {schema && (
            <>
              <div className='table-tools'>
                <SearchBox
                  value={query}
                  onChange={setQuery}
                  label='Tìm cột'
                  placeholder='Tìm cột theo tên'
                />
                <span className='finding-sub'>
                  Nhóm theo {group.group_by.length}/{MAX_GROUP_BY} cột
                </span>
                <Field
                  orientation='horizontal'
                  className='w-auto'
                >
                  <Checkbox
                    id={countId}
                    checked={count}
                    onCheckedChange={(on) => setCount(on === true)}
                  />
                  <FieldLabel htmlFor={countId}>Đếm số dòng</FieldLabel>
                </Field>
              </div>
              <div className='table-frame'>
                <table aria-label='Cách gom từng cột'>
                  <thead>
                    <tr>
                      <th scope='col'>Cột</th>
                      <th scope='col'>Kiểu</th>
                      <th scope='col'>Cách lấy</th>
                    </tr>
                  </thead>
                  <tbody>
                    {shown.length === 0 && (
                      <tr>
                        <td
                          colSpan={3}
                          className='muted'
                        >
                          Không có cột nào khớp “{query.trim()}”.
                        </td>
                      </tr>
                    )}
                    {shown.map((column) => (
                      <tr key={column.key}>
                        <td>
                          {columnName(column)}
                          {technical && <code> {column.key}</code>}
                        </td>
                        <td>
                          {COLUMN_TYPES.find((t) => t.type === column.type)
                            ?.label ?? column.type}
                        </td>
                        <td>
                          <div className='group-how'>
                          <Select
                            aria-label={`Cách lấy cột ${columnName(column)}`}
                            value={chosen(column.key).how}
                            onChange={(event) =>
                              change(column.key, {
                                how: event.target.value as GroupHow,
                                // Day is what a newly chosen date is for; a saved step keeps its own.
                                ...(event.target.value === 'by' && column.type === 'DATE_TIME' ? { unit: 'day' } : {}),
                              })
                            }
                          >
                            {hows(column.type).map((h) => (
                              <option
                                key={h}
                                value={h}
                              >
                                {HOW_LABELS[h]}
                              </option>
                            ))}
                          </Select>
                          {column.type === 'DATE_TIME' && chosen(column.key).how === 'by' && (
                            <Select
                              aria-label={`Gom ${columnName(column)} theo`}
                              value={chosen(column.key).unit}
                              onChange={(event) => change(column.key, { unit: event.target.value as DateUnit })}
                            >
                              {Object.entries(UNIT_LABELS).map(([unit, label]) => (
                                <option
                                  key={unit}
                                  value={unit}
                                >
                                  {label}
                                </option>
                              ))}
                            </Select>
                          )}
                          {hasExtremes(column.type) &&
                            chosen(column.key).how !== 'by' &&
                            (
                              [
                                ['min', 'Nhỏ nhất'],
                                ['max', 'Lớn nhất'],
                              ] as const
                            ).map(([end, label]) => (
                              <label
                                key={end}
                                className='group-extreme'
                              >
                                <Checkbox
                                  aria-label={`${label} của ${columnName(column)}`}
                                  checked={chosen(column.key)[end]}
                                  onCheckedChange={(on) => change(column.key, { [end]: on === true })}
                                />
                                {label}
                              </label>
                            ))}
                          </div>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              <Field
                orientation='horizontal'
                className='mt-3 w-auto'
              >
                <Checkbox
                  id={splitId}
                  checked={splits}
                  onCheckedChange={(on) => setSplits(on === true)}
                />
                <FieldLabel htmlFor={splitId}>Tách thành cột</FieldLabel>
              </Field>
              {splits && (
                <section
                  className='group-split'
                  aria-label='Tách thành cột'
                >
                  <Field>
                    <FieldLabel htmlFor={`${splitId}-column`}>Cột cần tách</FieldLabel>
                    <Select
                      id={`${splitId}-column`}
                      value={split.column}
                      onChange={(event) => splitTo({ column: event.target.value })}
                    >
                      <option value=''>Chọn cột…</option>
                      {columns
                        .filter((c) => c.type === 'TEXT' || c.type === 'CODE')
                        .map((c) => (
                          <option
                            key={c.key}
                            value={c.key}
                          >
                            {columnName(c)}
                          </option>
                        ))}
                    </Select>
                  </Field>
                  <Field>
                    <FieldLabel htmlFor={`${splitId}-how`}>Mỗi cột ghi</FieldLabel>
                    <Select
                      id={`${splitId}-how`}
                      value={split.how === 'count' ? '#' : split.measure}
                      onChange={(event) =>
                        splitTo(
                          event.target.value === '#'
                            ? { how: 'count', measure: '' }
                            : { how: 'sum', measure: event.target.value },
                        )
                      }
                    >
                      <option value=''>Chọn…</option>
                      <option value='#'>Số dòng</option>
                      {columns
                        .filter((c) => c.type === 'MONEY' || c.type === 'QUANTITY')
                        .map((c) => (
                          <option
                            key={c.key}
                            value={c.key}
                          >
                            Cộng {columnName(c)}
                          </option>
                        ))}
                    </Select>
                  </Field>
                  <Field>
                    <FieldLabel htmlFor={`${splitId}-values`}>Các giá trị (mỗi dòng một giá trị)</FieldLabel>
                    <Textarea
                      id={`${splitId}-values`}
                      rows={4}
                      value={split.values}
                      placeholder={'TM\nCK'}
                      onChange={(event) => splitTo({ values: event.target.value })}
                    />
                  </Field>
                  {offered.length > 0 && (
                    <p className='group-split-found'>
                      Có trong lần chạy thử:{' '}
                      {offered.map((value) => (
                        <Button
                          key={value}
                          variant='outline'
                          size='sm'
                          aria-label={`Thêm giá trị ${value}`}
                          onClick={() => splitTo({ values: [split.values.trimEnd(), value].filter(Boolean).join('\n') })}
                        >
                          + {value}
                        </Button>
                      ))}
                    </p>
                  )}
                </section>
              )}
              <p className='finding-sub mt-2'>
                Bảng sau bước này: {output.map(columnName).join(' · ') || 'chưa có cột nào'}
              </p>
              {problems.length > 0 && (
                <ul className='finding-sub'>
                  {problems.map((p) => (
                    <li key={p}>{p}</li>
                  ))}
                </ul>
              )}
            </>
          )}
        </ModalBody>
        <ModalFooter>
          <Button
            variant="outline"
            onClick={onClose}
          >
            Hủy
          </Button>
          <Button
            variant="default"
            disabled={!schema || problems.length > 0}
            onClick={() => onSave(params)}
          >
            Lưu
          </Button>
        </ModalFooter>
      </ModalContent>
    </Dialog>
  );
}
