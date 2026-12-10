import { useEffect, useRef, useState } from 'react';

import {
  chooseWorkbook,
  inspectWorkbookColumns,
  isDesktop,
  listSourceSchemas,
  previewSourceTable,
  saveSourceSchema,
} from '../api';
import { formatNumber } from '../lib/format';
import { messageLines } from '../lib/mapping';
import {
  COLUMN_TYPES,
  FILTER_KINDS,
  MAX_COLUMN_GROUPS,
  MAX_COMPUTED,
  MAX_FORMULA_COLUMNS,
  blankColumn,
  draftProblems,
  emptyDraft,
  filterColumns,
  fromDefinition,
  groupValueColumns,
  MAX_PAYMENT_LABEL_CHARS,
  withPaymentLabel,
  includedState,
  keyFromLabel,
  mergeInspection,
  newComputed,
  newGroup,
  setAllIncluded,
  sumColumns,
  toDefinition,
} from '../lib/sourceSchema';
import type {
  ColumnDraft,
  ComputedDraft,
  FilterDraft,
  GroupDraft,
  ReadMode,
  SchemaDraft,
} from '../lib/sourceSchema';
import type {
  ColumnType,
  DefinitionVersion,
  ReconcilePreviewSide,
  SchemaColumn,
  SourceSchemaDefinition,
  WorkbookColumns,
} from '../types';
import { Select } from './Select';
import { CheckState } from './CheckState';
import { TableIssues } from './TableIssues';
import { Badge } from './Badge';
import { Button } from './ui/button';
import {
  Dialog,
  DialogBody,
  DialogCloseButton,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from './ui/dialog';

type Saved = DefinitionVersion<SourceSchemaDefinition>;

const MODES: { mode: ReadMode; label: string; hint: string }[] = [
  {
    mode: 'HEADER',
    label: 'Theo tên cột',
    hint: 'Tệp có một dòng tiêu đề; mỗi cột tìm theo tên.',
  },
  {
    mode: 'POSITION',
    label: 'Theo chữ cột',
    hint: 'Tệp không có tiêu đề rõ; mỗi cột là một chữ A, B, C…',
  },
  {
    mode: 'KIOTVIET_DAILY_REPORT',
    label: 'Báo cáo cuối ngày KiotViet',
    hint: 'Cách đọc sẵn, 18 cột cố định; chỉ cần đặt tên và mã.',
  },
];

interface SourceSchemaModalProps {
  /** The step's name as shown on the canvas. */
  stepTitle: string;
  /** The schema key the step uses, if any. */
  schemaKey: string | null;
  onSaved: (saved: Saved) => void;
  onClose: () => void;
}

/**
 * WF-073, WF-083: declares the columns of an Excel file over the canvas.
 * Choosing a file lists its columns with a suggested type (CR-003); example
 * values are shown, never stored. Every save is a new version; on success the
 * parent closes the modal and confirms.
 */
export function SourceSchemaModal({
  stepTitle,
  schemaKey,
  onSaved,
  onClose,
}: SourceSchemaModalProps) {
  const [schemas, setSchemas] = useState<Saved[] | null>(null);
  const [draft, setDraft] = useState<SchemaDraft>(emptyDraft);
  const [keyTouched, setKeyTouched] = useState(false);
  /** Key of the stored schema being edited; null = a new one. */
  const [existingKey, setExistingKey] = useState<string | null>(null);
  const [found, setFound] = useState<WorkbookColumns | null>(null);
  // The end-of-day preset: what a chosen file gives (WF-087).
  const [checked, setChecked] = useState<ReconcilePreviewSide | null>(null);
  const [busy, setBusy] = useState<'reading' | 'saving' | null>(null);
  const [errors, setErrors] = useState<string[] | null>(null);
  useEffect(() => {
    listSourceSchemas()
      .then((all) => {
        setSchemas(all);
        const current = all.find((s) => s.key === schemaKey);
        if (current) {
          setDraft(fromDefinition(current.key, current.definition));
          setKeyTouched(true);
          setExistingKey(current.key);
        }
      })
      .catch((cause) => setErrors(messageLines(cause)));
  }, [schemaKey]);

  const editing = existingKey !== null;
  const problems = draftProblems(draft);
  const update = (patch: Partial<SchemaDraft>) => {
    setDraft((current) => ({ ...current, ...patch }));
  };
  const setColumn = (index: number, patch: Partial<ColumnDraft>) =>
    update({
      columns: draft.columns.map((c, i) =>
        i === index ? { ...c, ...patch } : c,
      ),
    });

  const pick = (key: string) => {
    const chosen = schemas?.find((s) => s.key === key);
    setFound(null);
    setChecked(null);
    setErrors(null);
    if (chosen) {
      setDraft(fromDefinition(chosen.key, chosen.definition));
      setKeyTouched(true);
      setExistingKey(chosen.key);
    } else {
      setDraft(emptyDraft());
      setKeyTouched(false);
      setExistingKey(null);
    }
  };

  const chooseFile = async () => {
    const path = await chooseWorkbook('excel');
    if (!path) {
      return;
    }
    setBusy('reading');
    if (draft.mode === 'KIOTVIET_DAILY_REPORT') {
      // Fixed columns: read the file to show what the preset keeps and leaves out (WF-087).
      try {
        const definition = toDefinition(draft);
        setChecked(
          await previewSourceTable({
            path,
            schema: {
              ...definition,
              name: definition.name || 'Báo cáo cuối ngày',
              code: definition.code || 'BC',
            },
          }),
        );
        setErrors(null);
      } catch (cause) {
        setChecked(null);
        setErrors(messageLines(cause));
      } finally {
        setBusy(null);
      }
      return;
    }
    try {
      const read = await inspectWorkbookColumns(path);
      setFound(read);
      update(mergeInspection(draft, read));
      setErrors(null);
    } catch (cause) {
      setErrors(messageLines(cause));
    } finally {
      setBusy(null);
    }
  };

  const save = async () => {
    setBusy('saving');
    try {
      const result = await saveSourceSchema(
        draft.key.trim(),
        toDefinition(draft),
        null,
      );
      setExistingKey(result.key);
      setErrors(null);
      setSchemas((all) => [
        ...(all ?? []).filter((s) => s.key !== result.key),
        result,
      ]);
      onSaved(result);
    } catch (cause) {
      setErrors(messageLines(cause));
    } finally {
      setBusy(null);
    }
  };

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
    >
      <DialogContent>
        <DialogHeader>
          <div>
            <p className='eyebrow'>Khai báo cột</p>
            <div className='dialog-title-line'>
              <DialogTitle asChild>
                <h3 className='mt-0.5 mb-0'>{stepTitle}</h3>
              </DialogTitle>
              {schemas && <CheckState problems={problems.length} />}
            </div>
          </div>
          <DialogCloseButton label='Đóng khai báo cột' />
        </DialogHeader>

        <DialogBody>
          {!schemas && !errors && <p className='muted'>Đang tải…</p>}

          {schemas && (
            <>
              <label className='audit-field'>
                <span className='aside-label'>Khai báo</span>
                <Select
                  value={existingKey ?? ''}
                  onChange={(event) => pick(event.target.value)}
                >
                  <option value=''>Tạo khai báo mới</option>
                  {schemas.map((s) => (
                    <option
                      key={s.key}
                      value={s.key}
                    >
                      {s.definition.name} ({s.definition.code}) · v{s.version}
                    </option>
                  ))}
                </Select>
              </label>

              <div className='schema-grid mb-2'>
                <label className='audit-field'>
                  <span className='aside-label'>Tên tệp</span>
                  <input
                    type='text'
                    value={draft.name}
                    maxLength={80}
                    placeholder='Ví dụ: Hóa đơn chi tiết'
                    onChange={(event) => {
                      const name = event.target.value;
                      update(
                        keyTouched
                          ? { name }
                          : { name, key: keyFromLabel(name, new Set(), 64) },
                      );
                    }}
                  />
                </label>
                <label className='audit-field'>
                  <span className='aside-label'>Mã ngắn</span>
                  <input
                    type='text'
                    value={draft.code}
                    maxLength={10}
                    placeholder='HDCT'
                    onChange={(event) =>
                      update({ code: event.target.value.toUpperCase() })
                    }
                  />
                </label>
                <label className='audit-field'>
                  <span className='aside-label'>Mã lưu</span>
                  <input
                    type='text'
                    value={draft.key}
                    maxLength={64}
                    disabled={editing}
                    title='Định danh của khai báo; không đổi sau khi lưu.'
                    onChange={(event) => {
                      setKeyTouched(true);
                      update({ key: event.target.value.toLowerCase() });
                    }}
                  />
                </label>
              </div>

              {draft.mode === 'KIOTVIET_DAILY_REPORT' ? (
                <div className='mapping-file-bar'>
                  <Button
                    variant='secondary'
                    onClick={chooseFile}
                    disabled={busy !== null}
                  >
                    {busy === 'reading'
                      ? 'Đang đọc tệp…'
                      : checked
                        ? 'Chọn tệp khác…'
                        : 'Chọn tệp Excel…'}
                  </Button>
                  <span className='finding-sub'>
                    {checked
                      ? `${checked.fileName} · ${formatNumber(checked.records)} chứng từ đưa vào đối soát`
                      : 'Đọc thử một báo cáo cuối ngày: chỉ dòng chứng từ (HD, TH, CHHD) vào đối soát, dòng tổng được liệt kê riêng.'}
                  </span>
                  {!isDesktop && (
                    <span className='finding-sub'>
                      Bản xem trước trong trình duyệt dùng số liệu mẫu.
                    </span>
                  )}
                </div>
              ) : (
                <div className='mapping-file-bar'>
                  <Button
                    variant='secondary'
                    onClick={chooseFile}
                    disabled={busy !== null}
                  >
                    {busy === 'reading'
                      ? 'Đang đọc tệp…'
                      : found
                        ? 'Chọn tệp khác…'
                        : 'Chọn tệp Excel…'}
                  </Button>
                  {found ? (
                    <span className='finding-sub'>
                      {found.fileName} ·{' '}
                      {found.headerRow === null
                        ? `không có dòng tiêu đề, đọc theo chữ cột từ dòng ${formatNumber(found.firstDataRow)}`
                        : `dòng tiêu đề ${formatNumber(found.headerRow)}`}{' '}
                      · {formatNumber(found.columns.length)} cột
                      {found.truncated
                        ? ' (tệp còn cột khác, chỉ hiện 200 cột đầu)'
                        : ''}
                    </span>
                  ) : (
                    <span className='finding-sub'>
                      App liệt kê các cột của tệp và gợi ý kiểu; giá trị ví dụ
                      chỉ để nhận ra cột, không được lưu.
                    </span>
                  )}
                  {!isDesktop && (
                    <span className='finding-sub'>
                      Bản xem trước trong trình duyệt không đọc được nội dung
                      tệp: danh sách cột là dữ liệu mẫu. Mở app desktop để đọc
                      cột thật của tệp.
                    </span>
                  )}
                  {draft.mode === 'POSITION' && (
                    <Button
                      variant='secondary'
                      onClick={() =>
                        update({ columns: [...draft.columns, blankColumn()] })
                      }
                    >
                      Thêm cột
                    </Button>
                  )}
                </div>
              )}

              <fieldset className='schema-modes'>
                <legend className='aside-label'>Cách đọc tệp</legend>
                {MODES.map((m) => (
                  <label
                    key={m.mode}
                    className='schema-mode'
                  >
                    <input
                      type='radio'
                      name='schema-mode'
                      checked={draft.mode === m.mode}
                      onChange={() => update({ mode: m.mode })}
                    />
                    <span>
                      <strong>{m.label}</strong>
                      <span className='finding-sub'>{m.hint}</span>
                    </span>
                  </label>
                ))}
              </fieldset>

              {draft.mode === 'KIOTVIET_DAILY_REPORT' && checked && (
                <TableIssues
                  issues={checked.issues.map((issue) => ({
                    ...issue,
                    file: checked.fileName,
                  }))}
                />
              )}

              {draft.mode !== 'KIOTVIET_DAILY_REPORT' && (
                <>
                  {draft.mode === 'POSITION' && (
                    <label className='audit-field schema-row-field'>
                      <span className='aside-label'>
                        Số liệu bắt đầu từ dòng
                      </span>
                      <input
                        type='number'
                        min={1}
                        value={draft.firstDataRow}
                        onChange={(event) =>
                          update({
                            firstDataRow: Math.max(
                              1,
                              Number(event.target.value) || 1,
                            ),
                          })
                        }
                      />
                    </label>
                  )}

                  {draft.columns.length > 0 && (
                    <div className='table-frame mapping-table'>
                      <table>
                        <thead>
                          <tr>
                            <th>
                              <SelectAll
                                state={includedState(draft.columns)}
                                onChange={(include) =>
                                  update({
                                    columns: setAllIncluded(
                                      draft.columns,
                                      include,
                                    ),
                                  })
                                }
                              />
                            </th>
                            <th>Cột</th>
                            <th>Tên cột</th>
                            <th>Khóa</th>
                            <th>Kiểu</th>
                            <th title='Ô trống ở cột này được báo'>Bắt buộc</th>
                            <th title='Các dòng cùng giá trị ở cột này là một nhóm, ví dụ cùng mã hóa đơn'>
                              Nhóm theo
                            </th>
                            <th title='Giá trị chung của cả nhóm, ví dụ giảm giá hóa đơn; phải giống nhau trên mọi dòng của nhóm'>
                              Giá trị của nhóm
                            </th>
                          </tr>
                        </thead>
                        <tbody>
                          {draft.columns.map((c, index) => (
                            <tr
                              key={index}
                              className={c.include ? undefined : 'is-muted'}
                            >
                              <td>
                                <input
                                  type='checkbox'
                                  aria-label={`Dùng cột ${c.label || c.letter}`}
                                  checked={c.include}
                                  onChange={(event) =>
                                    setColumn(index, {
                                      include: event.target.checked,
                                    })
                                  }
                                />
                              </td>
                              <td>
                                {draft.mode === 'POSITION' ? (
                                  <input
                                    type='text'
                                    className='column-input'
                                    aria-label='Chữ cột'
                                    value={c.letter}
                                    maxLength={3}
                                    onChange={(event) =>
                                      setColumn(index, {
                                        letter:
                                          event.target.value.toUpperCase(),
                                      })
                                    }
                                  />
                                ) : (
                                  c.letter
                                )}
                              </td>
                              <td>
                                {draft.mode === 'POSITION' ? (
                                  <input
                                    type='text'
                                    aria-label='Tên cột'
                                    value={c.label}
                                    maxLength={120}
                                    onChange={(event) =>
                                      setColumn(index, {
                                        label: event.target.value,
                                      })
                                    }
                                  />
                                ) : (
                                  c.label
                                )}
                                {c.examples.length > 0 && (
                                  <span className='finding-sub schema-examples'>
                                    Ví dụ: {c.examples.join(' · ')}
                                  </span>
                                )}
                              </td>
                              <td>
                                <input
                                  type='text'
                                  aria-label='Khóa cột'
                                  value={c.key}
                                  maxLength={40}
                                  onChange={(event) =>
                                    setColumn(index, {
                                      key: event.target.value.toLowerCase(),
                                    })
                                  }
                                />
                              </td>
                              <td>
                                <Select
                                  aria-label='Kiểu cột'
                                  value={c.type}
                                  className={
                                    c.include && !c.type
                                      ? 'is-invalid'
                                      : undefined
                                  }
                                  onChange={(event) =>
                                    setColumn(index, {
                                      type: event.target.value as
                                        ColumnType | '',
                                      suggested: false,
                                    })
                                  }
                                >
                                  {!c.type && (
                                    <option value=''>Chọn kiểu…</option>
                                  )}
                                  {COLUMN_TYPES.map((t) => (
                                    <option
                                      key={t.type}
                                      value={t.type}
                                    >
                                      {t.label}
                                    </option>
                                  ))}
                                </Select>
                                {c.suggested && (
                                  <Badge
                                    tone='warn'
                                    className='ml-1.5'
                                    title='App gợi ý theo tên cột và số liệu; đổi nếu sai'
                                  >
                                    Gợi ý
                                  </Badge>
                                )}
                              </td>
                              <td>
                                <input
                                  type='checkbox'
                                  aria-label='Bắt buộc'
                                  checked={c.required}
                                  onChange={(event) =>
                                    setColumn(index, {
                                      required: event.target.checked,
                                    })
                                  }
                                />
                              </td>
                              <td>
                                <input
                                  type='checkbox'
                                  aria-label='Nhóm theo cột này'
                                  checked={c.groupKey}
                                  onChange={(event) =>
                                    setColumn(index, {
                                      groupKey: event.target.checked,
                                    })
                                  }
                                />
                              </td>
                              <td>
                                <input
                                  type='checkbox'
                                  aria-label='Giá trị của nhóm'
                                  checked={c.groupValue}
                                  onChange={(event) =>
                                    setColumn(index, {
                                      groupValue: event.target.checked,
                                    })
                                  }
                                />
                              </td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  )}

                  {draft.columns.length > 0 && (
                    <ComputedColumns
                      draft={draft}
                      onChange={(computed) => update({ computed })}
                    />
                  )}
                  {draft.columns.length > 0 && (
                    <ColumnGroups
                      draft={draft}
                      onChange={(groups) => update({ groups })}
                    />
                  )}
                </>
              )}

              {(draft.mode === 'KIOTVIET_DAILY_REPORT' ||
                draft.columns.length > 0) && (
                <RowFilterSection
                  draft={draft}
                  presetColumns={
                    schemas.find(
                      (s) =>
                        s.definition.layout.kind === 'KIOTVIET_DAILY_REPORT' &&
                        s.columns,
                    )?.columns ?? []
                  }
                  onChange={(filter) => update({ filter })}
                />
              )}
            </>
          )}

          {errors && (
            <div
              className='notice notice-error'
              role='alert'
            >
              <span className='notice-kicker'>Chưa lưu được</span>
              <ul className='mapping-errors'>
                {errors.map((line) => (
                  <li key={line}>{line}</li>
                ))}
              </ul>
            </div>
          )}
        </DialogBody>
        <DialogFooter>
          <Button
            variant='secondary'
            onClick={onClose}
          >
            Hủy
          </Button>
          <span className='finding-sub dialog-foot-note'>
            {problems.length > 0
              ? problems.join(' ')
              : 'Mỗi lần lưu là một phiên bản mới.'}
          </span>
          <Button
            variant='primary'
            disabled={
              problems.length > 0 ||
              busy !== null ||
              schemas === null ||
              !draft.key.trim()
            }
            onClick={save}
          >
            {busy === 'saving' ? 'Đang lưu…' : 'Lưu phiên bản mới'}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

const columnLabel = (c: ColumnDraft) =>
  c.label.trim() || c.letter.trim() || c.key;

/**
 * WF-089: "Cột tính theo đơn" — columns computed once per group, built only
 * from the two allowlisted formulas by picking columns. The Rust core
 * computes the values when the file is read.
 */
function ComputedColumns({
  draft,
  onChange,
}: {
  draft: SchemaDraft;
  onChange: (computed: ComputedDraft[]) => void;
}) {
  const grouped = draft.columns.some((c) => c.include && c.groupKey);
  const set = (index: number, next: ComputedDraft) =>
    onChange(draft.computed.map((c, i) => (i === index ? next : c)));
  const lines = sumColumns(draft);
  const money = groupValueColumns(draft, 'MONEY');
  const canAdd = grouped && draft.computed.length < MAX_COMPUTED;
  return (
    <section
      className='schema-computed'
      aria-label='Cột tính theo đơn'
    >
      <div className='mapping-file-bar'>
        <span className='aside-label'>Cột tính theo đơn</span>
        <Button
          variant='secondary'
          disabled={!canAdd}
          onClick={() =>
            onChange([...draft.computed, newComputed(draft, 'GROUP_SUM')])
          }
        >
          Thêm tổng theo đơn
        </Button>
        <Button
          variant='secondary'
          disabled={!canAdd}
          onClick={() =>
            onChange([...draft.computed, newComputed(draft, 'PAYMENT_LABEL')])
          }
        >
          Thêm nhãn phương thức
        </Button>
      </div>
      <p className='finding-sub'>
        {grouped
          ? 'Mỗi mã là một dòng của bảng theo đơn; cột tính được tính một lần cho mỗi mã. Giá trị của nhóm khác nhau giữa các dòng hoặc ô không hợp lệ: chưa đủ dữ liệu.'
          : 'Chọn một cột ở “Nhóm theo” (ví dụ mã hóa đơn) để thêm cột tính theo đơn.'}
      </p>
      {draft.computed.map((c, index) => {
        const f = c.formula;
        const lineType =
          f.kind === 'GROUP_SUM'
            ? (draft.columns.find((x) => x.key === f.column)?.type ?? '')
            : '';
        const terms = groupValueColumns(draft, lineType);
        return (
          <div
            key={index}
            className='schema-computed-row'
            data-testid='computed-column'
          >
            <label className='audit-field'>
              <span className='aside-label'>
                {f.kind === 'GROUP_SUM' ? 'Tổng theo đơn' : 'Nhãn phương thức'}
              </span>
              <input
                type='text'
                aria-label='Tên cột tính'
                value={c.name}
                maxLength={120}
                onChange={(event) =>
                  set(index, { ...c, name: event.target.value })
                }
              />
            </label>
            {f.kind === 'GROUP_SUM' ? (
              <div className='reconcile-terms'>
                <span className='finding-sub'>Tổng của</span>
                <Select
                  aria-label='Cột cộng theo dòng'
                  value={f.column}
                  onChange={(event) =>
                    set(index, {
                      ...c,
                      formula: { ...f, column: event.target.value, terms: [] },
                    })
                  }
                >
                  <option value=''>Chọn cột</option>
                  {lines.map((x) => (
                    <option
                      key={x.key}
                      value={x.key}
                    >
                      {columnLabel(x)}
                    </option>
                  ))}
                </Select>
                {f.terms.map((term, t) => (
                  <span
                    key={t}
                    className='reconcile-term'
                  >
                    <Select
                      aria-label='Dấu'
                      value={term.negate ? '-' : '+'}
                      onChange={(event) =>
                        set(index, {
                          ...c,
                          formula: {
                            ...f,
                            terms: f.terms.map((x, i) =>
                              i === t
                                ? { ...x, negate: event.target.value === '-' }
                                : x,
                            ),
                          },
                        })
                      }
                    >
                      <option value='+'>+</option>
                      <option value='-'>−</option>
                    </Select>
                    <Select
                      aria-label='Cột giá trị của nhóm'
                      value={term.column}
                      onChange={(event) =>
                        set(index, {
                          ...c,
                          formula: {
                            ...f,
                            terms: f.terms.map((x, i) =>
                              i === t
                                ? { ...x, column: event.target.value }
                                : x,
                            ),
                          },
                        })
                      }
                    >
                      <option value=''>Chọn cột</option>
                      {terms.map((x) => (
                        <option
                          key={x.key}
                          value={x.key}
                        >
                          {columnLabel(x)}
                        </option>
                      ))}
                    </Select>
                    <button
                      type='button'
                      className='link-button'
                      onClick={() =>
                        set(index, {
                          ...c,
                          formula: {
                            ...f,
                            terms: f.terms.filter((_, i) => i !== t),
                          },
                        })
                      }
                    >
                      Bỏ
                    </button>
                  </span>
                ))}
                {f.terms.length < MAX_FORMULA_COLUMNS && terms.length > 0 && (
                  <button
                    type='button'
                    className='link-button'
                    onClick={() =>
                      set(index, {
                        ...c,
                        formula: {
                          ...f,
                          terms: [...f.terms, { column: '', negate: true }],
                        },
                      })
                    }
                  >
                    + cột giá trị của nhóm
                  </button>
                )}
                <label className='schema-mode'>
                  <input
                    type='checkbox'
                    checked={f.blank_as_zero}
                    onChange={(event) =>
                      set(index, {
                        ...c,
                        formula: { ...f, blank_as_zero: event.target.checked },
                      })
                    }
                  />
                  <span className='finding-sub'>Ô trống tính là 0</span>
                </label>
              </div>
            ) : (
              <div className='reconcile-terms'>
                <span className='finding-sub'>
                  Từ các cột tiền (giá trị của nhóm):
                </span>
                {money.length === 0 && (
                  <span className='finding-sub'>
                    chưa có cột Tiền nào đánh dấu “Giá trị của nhóm”.
                  </span>
                )}
                {money.map((x) => (
                  <span
                    key={x.key}
                    className='reconcile-term'
                  >
                    <label className='schema-mode'>
                      <input
                        type='checkbox'
                        aria-label={`Phương thức ${columnLabel(x)}`}
                        checked={f.columns.includes(x.key)}
                        onChange={(event) =>
                          set(index, {
                            ...c,
                            formula: {
                              ...f,
                              columns: event.target.checked
                                ? [...f.columns, x.key]
                                : f.columns.filter((k) => k !== x.key),
                            },
                          })
                        }
                      />
                      <span>{columnLabel(x)}</span>
                    </label>
                    {f.columns.includes(x.key) && (
                      <input
                        type='text'
                        aria-label={`Nhãn ${columnLabel(x)}`}
                        placeholder={columnLabel(x)}
                        value={f.labels?.[x.key] ?? ''}
                        maxLength={MAX_PAYMENT_LABEL_CHARS}
                        onChange={(event) =>
                          set(index, {
                            ...c,
                            formula: withPaymentLabel(
                              f,
                              x.key,
                              event.target.value,
                            ),
                          })
                        }
                      />
                    )}
                  </span>
                ))}
                <span className='finding-sub'>
                  Một cột khác 0 → nhãn của cột (để trống: tên cột); nhiều cột →
                  “Nhiều phương thức”; không cột nào → “Không có thanh toán”.
                </span>
              </div>
            )}
            <button
              type='button'
              className='link-button'
              aria-label={`Bỏ cột tính ${c.name}`}
              onClick={() =>
                onChange(draft.computed.filter((_, i) => i !== index))
              }
            >
              Bỏ cột tính
            </button>
          </div>
        );
      })}
    </section>
  );
}

/**
 * WF-090: "Nhóm cột" — named sets of the used columns (e.g. Giảm giá sản
 * phẩm = Giảm giá % + Giảm giá). A check can test a group with "có giá trị"
 * or "để trống" only.
 */
function ColumnGroups({
  draft,
  onChange,
}: {
  draft: SchemaDraft;
  onChange: (groups: GroupDraft[]) => void;
}) {
  const set = (index: number, next: GroupDraft) =>
    onChange(draft.groups.map((g, i) => (i === index ? next : g)));
  const used = draft.columns.filter((c) => c.include && c.key.trim());
  return (
    <section
      className='schema-computed'
      aria-label='Nhóm cột'
    >
      <div className='mapping-file-bar'>
        <span className='aside-label'>Nhóm cột</span>
        <Button
          variant='secondary'
          disabled={draft.groups.length >= MAX_COLUMN_GROUPS}
          onClick={() => onChange([...draft.groups, newGroup(draft)])}
        >
          Thêm nhóm cột
        </Button>
      </div>
      <p className='finding-sub'>
        Gom vài cột thành một nhóm để kiểm tra “có giá trị” (ít nhất một cột có
        giá trị, số khác 0) hoặc “để trống”. Ô không hợp lệ và không cột nào có
        giá trị: chưa biết.
      </p>
      {draft.groups.map((g, index) => (
        <div
          key={index}
          className='schema-computed-row'
          data-testid='column-group'
        >
          <label className='audit-field'>
            <span className='aside-label'>Tên nhóm</span>
            <input
              type='text'
              aria-label='Tên nhóm cột'
              value={g.name}
              maxLength={120}
              onChange={(event) =>
                set(index, { ...g, name: event.target.value })
              }
            />
          </label>
          <div className='reconcile-terms'>
            {used.map((c) => (
              <label
                key={c.key}
                className='schema-mode'
              >
                <input
                  type='checkbox'
                  aria-label={`Nhóm ${g.name}: cột ${columnLabel(c)}`}
                  checked={g.columns.includes(c.key)}
                  onChange={(event) =>
                    set(index, {
                      ...g,
                      columns: event.target.checked
                        ? [...g.columns, c.key]
                        : g.columns.filter((k) => k !== c.key),
                    })
                  }
                />
                <span>{columnLabel(c)}</span>
              </label>
            ))}
          </div>
          <button
            type='button'
            className='link-button'
            aria-label={`Bỏ nhóm cột ${g.name}`}
            onClick={() => onChange(draft.groups.filter((_, i) => i !== index))}
          >
            Bỏ nhóm
          </button>
        </div>
      ))}
    </section>
  );
}

/**
 * WF-088: "Chỉ giữ dòng" — the core row filter, in its two forms only. Rows
 * left out are listed with their positions when the file is read.
 */
function RowFilterSection({
  draft,
  presetColumns,
  onChange,
}: {
  draft: SchemaDraft;
  presetColumns: SchemaColumn[];
  onChange: (filter: FilterDraft) => void;
}) {
  const f = draft.filter;
  const set = (patch: Partial<FilterDraft>) => onChange({ ...f, ...patch });
  return (
    <section
      className='schema-computed'
      aria-label='Chỉ giữ dòng'
    >
      <div className='mapping-file-bar'>
        <label className='schema-mode'>
          <input
            type='checkbox'
            aria-label='Bật “Chỉ giữ dòng”'
            checked={f.on}
            onChange={(event) => set({ on: event.target.checked })}
          />
          <span className='aside-label'>Chỉ giữ dòng</span>
        </label>
      </div>
      <p className='finding-sub'>
        {f.on
          ? 'Dòng không thỏa điều kiện không đưa vào đối soát; khi đọc tệp, số dòng và vị trí các dòng đó được liệt kê.'
          : 'Đang tắt: mọi dòng có số liệu đều được đọc. Bật để chỉ giữ dòng thỏa một điều kiện, ví dụ loại dòng tổng.'}
      </p>
      {f.on && (
        <div className='reconcile-terms'>
          <span className='finding-sub'>Cột</span>
          <Select
            aria-label='Cột lọc dòng'
            value={f.column}
            onChange={(event) => set({ column: event.target.value })}
          >
            <option value=''>Chọn cột</option>
            {filterColumns(draft, presetColumns).map((c) => (
              <option
                key={c.key}
                value={c.key}
              >
                {c.label}
              </option>
            ))}
          </Select>
          <Select
            aria-label='Điều kiện lọc dòng'
            value={f.kind}
            onChange={(event) =>
              set({ kind: event.target.value as FilterDraft['kind'] })
            }
          >
            {FILTER_KINDS.map((k) => (
              <option
                key={k.kind}
                value={k.kind}
              >
                {k.label}
              </option>
            ))}
          </Select>
          {f.kind === 'PREFIX_IN' && (
            <input
              type='text'
              aria-label='Tiền tố cần giữ'
              value={f.prefixes}
              maxLength={500}
              placeholder='HD, CHHD'
              onChange={(event) => set({ prefixes: event.target.value })}
            />
          )}
          <span className='finding-sub'>
            {f.kind === 'PREFIX_IN'
              ? 'Không phân biệt hoa thường; nhiều tiền tố cách nhau bởi dấu phẩy.'
              : 'Giữ dòng mà ô ở cột này không trống.'}
          </span>
        </div>
      )}
    </section>
  );
}

/** The "Chọn tất cả" box of the "Dùng" column: ticked, empty or partly ticked. */
function SelectAll({
  state,
  onChange,
}: {
  state: 'all' | 'none' | 'some';
  onChange: (include: boolean) => void;
}) {
  const box = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (box.current) {
      box.current.indeterminate = state === 'some';
    }
  }, [state]);
  return (
    <label
      className='schema-select-all'
      title='Chọn tất cả / bỏ chọn tất cả'
    >
      <input
        ref={box}
        type='checkbox'
        aria-label='Chọn tất cả cột'
        checked={state === 'all'}
        onChange={() => onChange(state !== 'all')}
      />
      Dùng
    </label>
  );
}
