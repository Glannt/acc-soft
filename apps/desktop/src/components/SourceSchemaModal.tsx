import { useEffect, useId, useState } from 'react';
import { ChevronLeft, ChevronRight } from 'lucide-react';

import {
  chooseWorkbook,
  inspectWorkbookColumns,
  isDesktop,
  listSourceSchemas,
  previewSourceTable,
  reportTableCatalog,
  saveSourceSchema,
} from '../api';
import { formatNumber } from '../lib/format';
import { messageLines } from '../lib/mapping';
import {
  COLUMN_TYPES,
  FILTER_KINDS,
  blankColumn,
  draftProblems,
  emptyDraft,
  filterColumns,
  fromDefinition,
  includedState,
  keyFromLabel,
  mergeInspection,
  methodsOf,
  setAllIncluded,
  toDefinition,
} from '../lib/sourceSchema';
import type {
  ColumnDraft,
  FilterDraft,
  ReadMode,
  SchemaDraft,
} from '../lib/sourceSchema';
import type {
  ColumnType,
  DefinitionVersion,
  ReconcilePreviewSide,
  ReportTableCatalog,
  SchemaColumn,
  SourceSchemaDefinition,
  WorkbookColumns,
} from '../types';
import { matchesSearch } from '../lib/search';
import { SearchBox } from './SearchBox';
import { FilterMenu, FilterSwitch } from './FilterMenu';
import { Select } from './Select';
import { CheckState } from './CheckState';
import { TableIssues } from './TableIssues';
import { ReportTablesEditor } from './ReportTablesEditor';
import { Badge } from './Badge';
import { StepGuide } from './StepGuide';
import { Button } from './ui/button';
import { Dialog, DialogTitle } from './ui/dialog';
import {
  ModalBody,
  ModalCloseButton,
  ModalContent,
  ModalFooter,
  ModalHeader,
} from './Modal';
import { Input } from './ui/input';
import { Checkbox } from './ui/checkbox';
import { RadioGroup, RadioGroupItem } from './ui/radio-group';
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSet,
} from './ui/field';
import { useToast } from '../lib/toast';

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
    hint: 'Cách đọc sẵn: bảng Chứng từ và các bảng tổng; chọn bảng, nhóm dòng và cột.',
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
  const [columnQuery, setColumnQuery] = useState('');
  const [keyTouched, setKeyTouched] = useState(false);
  /** Key of the stored schema being edited; null = a new one. */
  const [existingKey, setExistingKey] = useState<string | null>(null);
  const [found, setFound] = useState<WorkbookColumns | null>(null);
  // The end-of-day preset: what a chosen file gives (WF-087).
  const [checked, setChecked] = useState<ReconcilePreviewSide | null>(null);
  const [samplePath, setSamplePath] = useState<string | null>(null);
  const [busy, setBusy] = useState<'reading' | 'saving' | null>(null);
  // CR-038: columns of the preset's tables and its default tables.
  const [catalog, setCatalog] = useState<ReportTableCatalog | null>(null);
  // CR-038: the end-of-day preset's second page, its tables in tabs.
  const [page, setPage] = useState<'info' | 'tables'>('info');
  const [errors, setErrors] = useState<string[] | null>(null);
  useToast(errors, 'error', 'Chưa lưu được');
  const uid = useId();
  useEffect(() => {
    reportTableCatalog()
      .then(setCatalog)
      .catch((cause) => setErrors(messageLines(cause)));
  }, []);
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
  const onTables =
    draft.mode === 'KIOTVIET_DAILY_REPORT' &&
    page === 'tables' &&
    catalog !== null;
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

  // Fixed columns: read the file to show what each table keeps and what is left out (WF-087, CR-038).
  const checkPreset = async (path: string, from: SchemaDraft) => {
    setBusy('reading');
    try {
      const definition = toDefinition(from);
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
  };

  const chooseFile = async () => {
    const path = await chooseWorkbook('excel');
    if (!path) {
      return;
    }
    setSamplePath(path);
    setBusy('reading');
    if (draft.mode === 'KIOTVIET_DAILY_REPORT') {
      await checkPreset(path, draft);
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

  // CR-025 / owner 11/12/2026: the row filter sits in the funnel of the column table.
  const rowFilterMenu = (
    <FilterMenu
      active={draft.filter.on ? 1 : 0}
      className='w-[min(640px,calc(100vw-48px))]'
    >
      <RowFilterSection
        draft={draft}
        presetColumns={
          schemas?.find(
            (s) =>
              s.definition.layout.kind === 'KIOTVIET_DAILY_REPORT' && s.columns,
          )?.columns ?? []
        }
        samplePath={samplePath}
        onChange={(filter) => update({ filter })}
      />
    </FilterMenu>
  );

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
    >
      <ModalContent>
        <ModalHeader>
          <div>
            <p className='eyebrow'>Khai báo cột</p>
            <div className='dialog-title-line'>
              <DialogTitle asChild>
                <h3 className='mt-0.5 mb-0'>{stepTitle}</h3>
              </DialogTitle>
              {schemas && <CheckState problems={problems.length} />}
            </div>
          </div>
          <ModalCloseButton label='Đóng khai báo cột' guide={<StepGuide kind='source.excel' />} />
        </ModalHeader>

        <ModalBody>
          {!schemas && !errors && <p className='muted'>Đang tải…</p>}

          {schemas && (
            <>
              {onTables ? (
                <>
                  <div className='schema-steps'>
                    <Button
                      variant='ghost'
                      size='icon'
                      aria-label='Quay lại thông tin tệp'
                      title='Quay lại thông tin tệp'
                      onClick={() => setPage('info')}
                    >
                      <ChevronLeft />
                    </Button>
                    <span className='schema-steps-title'>
                      Bước 2/2 · Các bảng của báo cáo
                    </span>
                    <span className='finding-sub'>
                      {draft.name || 'Báo cáo cuối ngày KiotViet'}
                    </span>
                  </div>
                  <Field>
                    <FieldLabel htmlFor={`${uid}-methods`}>
                      Phương thức thanh toán
                    </FieldLabel>
                    <Input
                      // A new value when another schema is opened.
                      key={existingKey ?? 'new'}
                      id={`${uid}-methods`}
                      type='text'
                      defaultValue={(
                        draft.paymentMethods ?? catalog.payment_methods
                      ).join(', ')}
                      onBlur={(event) => {
                        const paymentMethods = methodsOf(
                          event.target.value,
                          catalog.payment_methods,
                        );
                        if (
                          JSON.stringify(paymentMethods) ===
                          JSON.stringify(draft.paymentMethods)
                        ) {
                          return;
                        }
                        const next = { ...draft, paymentMethods };
                        update({ paymentMethods });
                        setChecked(null);
                        // Scan the sample again so the tables follow the list.
                        if (samplePath) {
                          void checkPreset(samplePath, next);
                        }
                      }}
                    />
                    <FieldDescription>
                      Các nhãn KiotViet in ở cột mã, phía trên các chứng từ của
                      phương thức đó, cách nhau bằng dấu phẩy. Dòng có số liệu
                      với nhãn khác nằm dưới một phương thức là tài khoản của
                      phương thức đó.
                    </FieldDescription>
                  </Field>
                  <div className='mapping-file-bar'>
                    <Button
                      variant='outline'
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
                        ? `${checked.fileName} · ${formatNumber(checked.tables?.length ?? 1)} bảng`
                        : 'Đọc thử một báo cáo cuối ngày (mẫu “Mã chứng từ” hoặc “Mã giao dịch”): app đếm số dòng của từng bảng.'}
                    </span>
                    {!isDesktop && (
                      <span className='finding-sub'>
                        Bản xem trước trong trình duyệt dùng số liệu mẫu.
                      </span>
                    )}
                  </div>
                  {checked && (
                    <TableIssues
                      issues={checked.issues.map((issue) => ({
                        ...issue,
                        file: checked.fileName,
                      }))}
                    />
                  )}
                  <ReportTablesEditor
                    documentsExtra={
                      <div className='table-tools'>
                        <span className='aside-label'>
                          Lọc dòng của báo cáo
                        </span>
                        {rowFilterMenu}
                      </div>
                    }
                    tables={draft.tables ?? catalog.defaults}
                    catalog={catalog}
                    counts={
                      checked?.tables
                        ? Object.fromEntries(
                            checked.tables.map((t) => [t.key, t.records]),
                          )
                        : null
                    }
                    onChange={(tables) => {
                      update({ tables });
                      setChecked(null);
                    }}
                    onRecount={
                      samplePath && busy === null
                        ? () => void checkPreset(samplePath, draft)
                        : undefined
                    }
                  />
                </>
              ) : (
                <>
                  {draft.mode === 'KIOTVIET_DAILY_REPORT' && (
                    <div className='schema-steps'>
                      <span className='schema-steps-title'>
                        Bước 1/2 · Thông tin tệp
                      </span>
                      <Button
                        variant='ghost'
                        size='icon'
                        className='ml-auto'
                        aria-label='Tiếp: các bảng của báo cáo'
                        title='Tiếp: các bảng của báo cáo'
                        onClick={() => setPage('tables')}
                      >
                        <ChevronRight />
                      </Button>
                    </div>
                  )}
                  <Field>
                    <FieldLabel
                      htmlFor={`${uid}-schema`}
                      className='-mb-2 mt-2'
                    >
                      Khai báo
                    </FieldLabel>
                    <Select
                      id={`${uid}-schema`}
                      value={existingKey ?? ''}
                      onChange={(event) => pick(event.target.value)}
                    >
                      <option value=''>Tạo khai báo mới</option>
                      {schemas.map((s) => (
                        <option
                          key={s.key}
                          value={s.key}
                        >
                          {s.definition.name} ({s.definition.code}) · v
                          {s.version}
                        </option>
                      ))}
                    </Select>
                  </Field>

                  <FieldGroup className='mb-2 grid grid-cols-[2fr_1fr_1fr] gap-3'>
                    <Field>
                      <FieldLabel
                        htmlFor={`${uid}-name`}
                        className='-mb-2 mt-2'
                      >
                        Tên tệp
                      </FieldLabel>
                      <Input
                        id={`${uid}-name`}
                        type='text'
                        value={draft.name}
                        maxLength={80}
                        placeholder='Ví dụ: Hóa đơn chi tiết'
                        onChange={(event) => {
                          const name = event.target.value;
                          update(
                            keyTouched
                              ? { name }
                              : {
                                  name,
                                  key: keyFromLabel(name, new Set(), 64),
                                },
                          );
                        }}
                      />
                    </Field>
                    <Field>
                      <FieldLabel
                        htmlFor={`${uid}-code`}
                        className='-mb-2 mt-2'
                      >
                        Mã ngắn
                      </FieldLabel>
                      <Input
                        id={`${uid}-code`}
                        type='text'
                        value={draft.code}
                        maxLength={10}
                        placeholder='HDCT'
                        onChange={(event) =>
                          update({ code: event.target.value.toUpperCase() })
                        }
                      />
                    </Field>
                    <Field>
                      <FieldLabel
                        htmlFor={`${uid}-key`}
                        className='-mb-2 mt-2'
                      >
                        Mã lưu
                      </FieldLabel>
                      <Input
                        id={`${uid}-key`}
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
                    </Field>
                  </FieldGroup>

                  {draft.mode !== 'KIOTVIET_DAILY_REPORT' && (
                    <div className='mapping-file-bar'>
                      <Button
                        variant='outline'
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
                          App liệt kê các cột của tệp và gợi ý kiểu; giá trị ví
                          dụ chỉ để nhận ra cột, không được lưu.
                        </span>
                      )}
                      {!isDesktop && (
                        <span className='finding-sub'>
                          Bản xem trước trong trình duyệt không đọc được nội
                          dung tệp: danh sách cột là dữ liệu mẫu. Mở app desktop
                          để đọc cột thật của tệp.
                        </span>
                      )}
                      {draft.mode === 'POSITION' && (
                        <Button
                          variant='outline'
                          onClick={() =>
                            update({
                              columns: [...draft.columns, blankColumn()],
                            })
                          }
                        >
                          Thêm cột
                        </Button>
                      )}
                    </div>
                  )}

                  <FieldSet>
                    <FieldLegend variant='label'>Cách đọc tệp</FieldLegend>
                    <RadioGroup
                      value={draft.mode}
                      onValueChange={(mode) => {
                        update({ mode: mode as ReadMode });
                        setPage('info');
                      }}
                    >
                      {MODES.map((m) => (
                        <Field
                          key={m.mode}
                          orientation='horizontal'
                        >
                          <RadioGroupItem
                            id={`${uid}-mode-${m.mode}`}
                            value={m.mode}
                          />
                          <FieldContent>
                            <FieldLabel htmlFor={`${uid}-mode-${m.mode}`}>
                              {m.label}
                            </FieldLabel>
                            <FieldDescription>{m.hint}</FieldDescription>
                          </FieldContent>
                        </Field>
                      ))}
                    </RadioGroup>
                  </FieldSet>

                  {draft.mode !== 'KIOTVIET_DAILY_REPORT' && (
                    <>
                      {draft.mode === 'POSITION' && (
                        <Field className='max-w-[220px]'>
                          <FieldLabel htmlFor={`${uid}-first-row`}>
                            Số liệu bắt đầu từ dòng
                          </FieldLabel>
                          <Input
                            id={`${uid}-first-row`}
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
                        </Field>
                      )}

                      {draft.columns.length > 0 && (
                        <div className='table-tools'>
                          <SearchBox
                            value={columnQuery}
                            onChange={setColumnQuery}
                            label='Tìm cột'
                            placeholder='Tìm cột theo tên hoặc chữ cột'
                          />
                          {rowFilterMenu}
                        </div>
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
                                <th title='Ô trống ở cột này được báo'>
                                  Bắt buộc
                                </th>
                              </tr>
                            </thead>
                            <tbody>
                              {draft.columns.map((c, index) =>
                                !matchesSearch(columnQuery, [
                                  c.label,
                                  c.letter,
                                  c.key,
                                ]) ? null : (
                                  <tr
                                    key={index}
                                    className={
                                      c.include ? undefined : 'is-muted'
                                    }
                                  >
                                    <td>
                                      <Checkbox
                                        aria-label={`Dùng cột ${c.label || c.letter}`}
                                        checked={c.include}
                                        onCheckedChange={(on) =>
                                          setColumn(index, {
                                            include: on === true,
                                          })
                                        }
                                      />
                                    </td>
                                    <td>
                                      {draft.mode === 'POSITION' ? (
                                        <Input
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
                                        <Input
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
                                      <Input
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
                                      <Checkbox
                                        aria-label='Bắt buộc'
                                        checked={c.required}
                                        onCheckedChange={(on) =>
                                          setColumn(index, {
                                            required: on === true,
                                          })
                                        }
                                      />
                                    </td>
                                  </tr>
                                ),
                              )}
                            </tbody>
                          </table>
                          <p className='finding-sub'>
                            Gom các dòng cùng mã (ví dụ cùng mã hóa đơn) không
                            làm ở đây: thêm bước <strong>Gom dòng</strong> sau
                            tệp này trên sơ đồ.
                          </p>
                        </div>
                      )}
                    </>
                  )}
                </>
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
          <span className='finding-sub dialog-foot-note'>
            {problems.length > 0
              ? problems.join(' ')
              : 'Lưu sẽ ghi đè cấu hình này, không tạo phiên bản.'}
          </span>
          <Button
            variant='default'
            disabled={
              problems.length > 0 ||
              busy !== null ||
              schemas === null ||
              !draft.key.trim()
            }
            onClick={save}
          >
            {busy === 'saving' ? 'Đang lưu…' : 'Lưu'}
          </Button>
        </ModalFooter>
      </ModalContent>
    </Dialog>
  );
}

/**
 * WF-088: the row filter ("Bộ lọc dòng") — the core row filter, in its two
 * forms only. CR-025: a card with its state, an on/off button, a sentence a
 * reader can follow and a try-out on the sample file (counts and positions only).
 */
function RowFilterSection({
  draft,
  presetColumns,
  samplePath,
  onChange,
}: {
  draft: SchemaDraft;
  presetColumns: SchemaColumn[];
  /** The sample file picked above, if any. */
  samplePath: string | null;
  onChange: (filter: FilterDraft) => void;
}) {
  const f = draft.filter;
  const set = (patch: Partial<FilterDraft>) => {
    setTried(null);
    onChange({ ...f, ...patch });
  };
  const [tried, setTried] = useState<string | null>(null);
  const [trying, setTrying] = useState(false);
  const tryOnSample = async () => {
    if (!samplePath) {
      return;
    }
    setTrying(true);
    try {
      const definition = toDefinition(draft);
      const read = await previewSourceTable({
        path: samplePath,
        schema: {
          ...definition,
          name: definition.name || 'Tệp mẫu',
          code: definition.code || 'MAU',
        },
      });
      const left =
        read.issues.find((i) => i.code === 'ROW_FILTERED')?.rows ?? [];
      const shown = left.slice(0, 10).join(', ');
      setTried(
        left.length === 0
          ? `Tệp mẫu ${read.fileName}: không dòng nào bị bỏ.`
          : `Tệp mẫu ${read.fileName}: bỏ ${formatNumber(left.length)} dòng (dòng ${shown}${left.length > 10 ? ', …' : ''}).`,
      );
    } catch (cause) {
      setTried(`Chưa thử được: ${messageLines(cause).join(' ')}`);
    } finally {
      setTrying(false);
    }
  };
  return (
    <section
      className='filter-menu'
      aria-label='Bộ lọc dòng'
    >
      <FilterSwitch
        label='Chỉ giữ một loại dòng'
        checked={f.on}
        onChange={(on) => set({ on })}
      />
      {!f.on && (
        <p className='finding-sub'>
          Mọi dòng có số liệu của tệp đều được đọc. Bật bộ lọc khi chỉ muốn giữ
          một loại dòng, ví dụ chỉ hóa đơn (mã bắt đầu bằng HD) mà bỏ phiếu trả
          hàng (TH).
        </p>
      )}
      {f.on && (
        <>
          <div className='row-filter-sentence'>
            <span>Chỉ giữ những dòng có</span>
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
              <Input
                type='text'
                aria-label='Tiền tố cần giữ'
                value={f.prefixes}
                maxLength={500}
                placeholder='HD, CHHD'
                onChange={(event) => set({ prefixes: event.target.value })}
              />
            )}
          </div>
          <p className='finding-sub'>
            {f.kind === 'PREFIX_IN'
              ? 'Ví dụ “HD, CHHD”: giữ mã HD001, CHHD002; bỏ TH003. Không phân biệt hoa thường, cách nhau bằng dấu phẩy. '
              : 'Giữ dòng mà ô ở cột này có giá trị; dòng để trống bị bỏ. '}
            <strong>
              Dòng bị bỏ không được kiểm tra tiêu chí và không vào đối soát
            </strong>{' '}
            ở mọi quy trình dùng khai báo này. Khi đọc tệp, app liệt kê số dòng
            và vị trí các dòng bị bỏ.
          </p>
          <div className='mapping-file-bar'>
            <Button
              variant='outline'
              disabled={!samplePath || trying}
              title={
                samplePath ? undefined : 'Chọn tệp Excel mẫu ở trên trước.'
              }
              onClick={tryOnSample}
            >
              {trying ? 'Đang thử…' : 'Thử trên tệp mẫu'}
            </Button>
            <span
              className='finding-sub'
              role='status'
            >
              {tried ??
                (samplePath
                  ? 'Xem bộ lọc bỏ những dòng nào trước khi lưu.'
                  : 'Chọn tệp Excel mẫu ở trên để thử.')}
            </span>
          </div>
        </>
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
  return (
    <label
      className='schema-select-all'
      title='Chọn tất cả / bỏ chọn tất cả'
    >
      <Checkbox
        aria-label='Chọn tất cả cột'
        checked={
          state === 'all' ? true : state === 'some' ? 'indeterminate' : false
        }
        onCheckedChange={() => onChange(state !== 'all')}
      />
      Dùng
    </label>
  );
}
