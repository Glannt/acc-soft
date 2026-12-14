import { useEffect, useState } from 'react';

import {
  chooseWorkbook,
  listReconcileSets,
  listSourceSchemas,
  previewReconcile,
  saveReconcileSet,
} from '../api';
import { severityLabels } from '../lib/audit';
import { fileName, formatNumber } from '../lib/format';
import { messageLines } from '../lib/mapping';
import {
  DEFAULT_MISSING_SEVERITY,
  MAX_COMPARISONS,
  MAX_KEYS,
  MAX_TERMS,
  amountColumns,
  missingColumnsHint,
  columnName,
  emptySetDraft,
  fromSetDefinition,
  newGroup,
  withComparisonId,
  withoutComparison,
  keyColumns,
  newComparison,
  newTextComparison,
  oneSidedCounts,
  setProblems,
  textColumns,
  toSetDefinition,
} from '../lib/reconcileSet';
import type {
  ComparisonDraft,
  KeyDraft,
  SetDraft,
  TermDraft,
} from '../lib/reconcileSet';
import { keyFromLabel, tableColumns } from '../lib/sourceSchema';
import { columnsAfter, previewGroup } from '../lib/tableFilter';
import { groupedOnKeys } from '../lib/tableGroup';
import type { Definition } from '../lib/workflowEditor';
import type {
  Aggregation,
  DefinitionVersion,
  FindingSeverity,
  MatchOutcome,
  ReconcilePreview,
  ReconcileSetDefinition,
  SchemaColumn,
  SourceSchemaDefinition,
} from '../types';
import { OUTCOME } from '../lib/resultTable';
import { Badge } from './Badge';
import { ReconcileResultTable } from './ResultTable';
import { Select } from './Select';
import { CheckState } from './CheckState';
import { useLicense } from '../lib/useLicense';
import { TableIssues } from './TableIssues';
import { Button } from './ui/button';
import {
  Dialog,
  DialogBody,
  DialogCloseButton,
  DialogContent,
  DialogFooter,
  DialogFrame,
  DialogHeader,
  DialogTitle,
} from './ui/dialog';
import type { GroupDraft } from '../lib/reconcileSet';
import { Separator } from 'radix-ui/separator';
import { Input } from "./ui/input";

type Saved = DefinitionVersion<ReconcileSetDefinition>;
type Schema = DefinitionVersion<SourceSchemaDefinition>;

interface TableReconcileModalProps {
  stepTitle: string;
  /** The reconcile set the step uses, if any. */
  setKey: string | null;
  /** Schema keys of the Excel files connected to the left and right inputs. */
  leftSchemaKey: string | null;
  rightSchemaKey: string | null;
  /** CR-027: the "Lọc bảng" / "Gom nhóm" steps between each file and the step. */
  leftSteps?: Definition['nodes'];
  rightSteps?: Definition['nodes'];
  onSaved: (saved: Saved) => void;
  /** Opens the column declaration of an Excel file (WF-084); absent in the settings dialog. */
  onOpenSchema?: (schemaKey: string) => void;
  onClose: () => void;
  /** Drawn inside the settings dialog instead of as its own dialog. */
  embedded?: boolean;
}

/**
 * WF-077: configures a reconcile step between two Excel files over the
 * canvas and shows the reconciliation table built from two sample files.
 * The preview is not stored; every save is a new draft version.
 */
export function TableReconcileModal({
  stepTitle,
  setKey,
  leftSchemaKey,
  rightSchemaKey,
  leftSteps = [],
  rightSteps = [],
  onSaved,
  onOpenSchema,
  onClose,
  embedded = false,
}: TableReconcileModalProps) {
  const { can } = useLicense();
  const [schemas, setSchemas] = useState<Schema[] | null>(null);
  const [sets, setSets] = useState<Saved[] | null>(null);
  const [draft, setDraft] = useState<SetDraft>(emptySetDraft);
  const [keyTouched, setKeyTouched] = useState(false);
  const [existingKey, setExistingKey] = useState<string | null>(null);
  const [paths, setPaths] = useState<{
    left: string | null;
    right: string | null;
  }>({ left: null, right: null });
  const [preview, setPreview] = useState<ReconcilePreview | null>(null);
  const [busy, setBusy] = useState<'preview' | 'saving' | null>(null);
  const [errors, setErrors] = useState<string[] | null>(null);
  // CR-029: the group being edited in its dialog (`index` null = new).
  const [editing, setEditing] = useState<{
    index: number | null;
    item: GroupDraft;
  } | null>(null);
  useEffect(() => {
    Promise.all([listSourceSchemas(), listReconcileSets()])
      .then(([allSchemas, allSets]) => {
        setSchemas(allSchemas);
        setSets(allSets);
        const current = allSets.find((s) => s.key === setKey);
        if (current) {
          setDraft(fromSetDefinition(current.key, current.definition));
          setKeyTouched(true);
          setExistingKey(current.key);
        }
      })
      .catch((cause) => setErrors(messageLines(cause)));
  }, [setKey]);

  const left = schemas?.find((s) => s.key === leftSchemaKey) ?? null;
  const right = schemas?.find((s) => s.key === rightSchemaKey) ?? null;
  // CR-027: each side reads its file's table after the steps between them.
  const leftColumns: SchemaColumn[] = left
    ? columnsAfter(tableColumns(left), leftSteps)
    : [];
  const rightColumns: SchemaColumn[] = right
    ? columnsAfter(tableColumns(right), rightSteps)
    : [];
  const definition = () => toSetDefinition(draft);
  const leftCode = left?.definition.code ?? 'trái';
  const leftName = left?.definition.name ?? leftCode;
  const rightName = right?.definition.name ?? 'phải';
  const rightCode = right?.definition.code ?? 'phải';
  const problems =
    left && right ? setProblems(draft, leftColumns, rightColumns) : [];
  const ready = Boolean(left && right);

  const update = (patch: Partial<SetDraft>) => {
    setDraft((current) => ({ ...current, ...patch }));
    setPreview(null);
  };
  const setKeyPair = (index: number, patch: Partial<KeyDraft>) =>
    update({
      keys: draft.keys.map((k, i) => (i === index ? { ...k, ...patch } : k)),
    });
  const setComparison = (index: number, patch: Partial<ComparisonDraft>) =>
    update({
      comparisons: draft.comparisons.map((c, i) =>
        i === index ? { ...c, ...patch } : c,
      ),
    });

  const pick = (key: string) => {
    const chosen = sets?.find((s) => s.key === key);
    setErrors(null);
    setPreview(null);
    if (chosen) {
      setDraft(fromSetDefinition(chosen.key, chosen.definition));
      setKeyTouched(true);
      setExistingKey(chosen.key);
    } else {
      setDraft(emptySetDraft());
      setKeyTouched(false);
      setExistingKey(null);
    }
  };

  const choose = async (side: 'left' | 'right') => {
    const path = await chooseWorkbook('excel');
    if (path) {
      setPaths((current) => ({ ...current, [side]: path }));
      setPreview(null);
    }
  };

  const runPreview = async () => {
    if (!left || !right || !paths.left || !paths.right) {
      return;
    }
    setBusy('preview');
    try {
      setPreview(
        await previewReconcile(
          {
            path: paths.left,
            schema: left.definition,
            group: previewGroup(leftSteps),
          },
          {
            path: paths.right,
            schema: right.definition,
            group: previewGroup(rightSteps),
          },
          definition(),
        ),
      );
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
      const result = await saveReconcileSet(
        draft.key.trim(),
        definition(),
        null,
      );
      setExistingKey(result.key);
      setErrors(null);
      setSets((all) => [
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

  // A side grouped on its key columns has one line per key: nothing to choose.
  const grouped = {
    left: groupedOnKeys(
      leftSteps,
      draft.keys.map((k) => k.left),
    ),
    right: groupedOnKeys(
      rightSteps,
      draft.keys.map((k) => k.right),
    ),
  };
  useEffect(() => {
    if (grouped.left && draft.leftAggregation !== 'NONE') {
      update({ leftAggregation: 'NONE' });
    }
    if (grouped.right && draft.rightAggregation !== 'NONE') {
      update({ rightAggregation: 'NONE' });
    }
  });

  const aggregationField = (side: 'left' | 'right', schema: Schema) => {
    const value =
      side === 'left' ? draft.leftAggregation : draft.rightAggregation;
    const by = grouped[side];
    if (by) {
      return (
        <fieldset className='reconcile-grain'>
          <legend>
            {schema.definition.name}{' '}
            <span className='finding-sub'>({schema.definition.code})</span>
          </legend>
          <p className='finding-sub m-0'>
            Đã gom theo{' '}
            <strong>
              {by
                .map((key) => {
                  const column = tableColumns(schema).find(
                    (c) => c.key === key,
                  );
                  return column ? columnName(column) : key;
                })
                .join(' + ')}
            </strong>{' '}
            ở bước Gom nhóm trước: mỗi mã một dòng, cột nào lấy 1 lần hay cộng
            dồn đã chọn ở bước đó. Ở đây không cần chọn gì.
          </p>
        </fieldset>
      );
    }
    const set = (next: Aggregation) =>
      update(
        side === 'left'
          ? { leftAggregation: next }
          : { rightAggregation: next },
      );
    const choice = (
      name: string,
      checked: boolean,
      onPick: () => void,
      label: string,
      hint: string,
    ) => (
      <label className='reconcile-choice'>
        <Input
          type='radio'
          name={name}
          checked={checked}
          onChange={onPick}
        />
        <span>
          {label}
          <span className='finding-sub'>{hint}</span>
        </span>
      </label>
    );
    return (
      <fieldset className='reconcile-grain'>
        <legend>
          {schema.definition.name}{' '}
          <span className='finding-sub'>({schema.definition.code})</span>
        </legend>
        <div className='reconcile-grain-question'>
          <span className='aside-label'>Khi một mã có nhiều dòng</span>
          {choice(
            `aggregation-${side}`,
            value === 'NONE',
            () => set('NONE'),
            'Báo mã lặp, không cộng',
            'Mỗi mã phải chỉ có một dòng; mã lặp lại được báo để kiểm tra.',
          )}
          <Separator />
          {choice(
            `aggregation-${side}`,
            value === 'SUM_BY_KEY',
            () => set('SUM_BY_KEY'),
            'Cộng các dòng cùng mã',
            'Cộng cột tiền / số lượng của các dòng cùng mã rồi mới so. Số của cả đơn lặp lại trên mọi dòng (tổng tiền hàng…) sẽ bị cộng nhiều lần: lấy nó một lần bằng bước Gom nhóm trước bước này, rồi chọn “Báo mã lặp, không cộng”.',
          )}
        </div>
      </fieldset>
    );
  };

  const termsField = (
    index: number,
    side: 'left' | 'right',
    terms: TermDraft[],
    columns: SchemaColumn[],
    code: string,
    text: boolean,
  ) => {
    const setTerms = (next: TermDraft[]) =>
      setComparison(index, { [side]: next });
    // A text comparison is one column per side, no sign (WF-092).
    const options = text ? textColumns(columns) : amountColumns(columns);
    return (
      <div className='reconcile-terms'>
        <span className='aside-label'>Bên {code}</span>
        {terms.map((term, t) => (
          <span
            key={t}
            className='reconcile-term'
          >
            {!text && (
              <Select
                aria-label='Dấu'
                value={term.negate ? '-' : '+'}
                onChange={(event) =>
                  setTerms(
                    terms.map((x, i) =>
                      i === t
                        ? { ...x, negate: event.target.value === '-' }
                        : x,
                    ),
                  )
                }
              >
                <option value='+'>+</option>
                <option value='-'>−</option>
              </Select>
            )}
            <Select
              className='reconcile-term-column'
              aria-label={`Cột ${code}`}
              value={term.column}
              onChange={(event) =>
                setTerms(
                  terms.map((x, i) =>
                    i === t ? { ...x, column: event.target.value } : x,
                  ),
                )
              }
            >
              <option value=''>Chọn cột</option>
              {options.map((c) => (
                <option
                  key={c.key}
                  value={c.key}
                >
                  {columnName(c)}
                </option>
              ))}
            </Select>
            {terms.length > 1 && (
              <button
                type='button'
                className='link-button'
                aria-label='Bỏ cột này'
                onClick={() => setTerms(terms.filter((_, i) => i !== t))}
              >
                Bỏ
              </button>
            )}
          </span>
        ))}
        {!text && terms.length < MAX_TERMS && (
          <button
            type='button'
            className='link-button'
            onClick={() => setTerms([...terms, { column: '', negate: false }])}
          >
            + cột
          </button>
        )}
      </div>
    );
  };

  const footer = (
    <>
      <Button
        variant='secondary'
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
        variant='primary'
        disabled={
          !can('config.reconcile.edit') ||
          !ready ||
          problems.length > 0 ||
          busy !== null ||
          sets === null ||
          !draft.key.trim()
        }
        onClick={save}
      >
        {busy === 'saving' ? 'Đang lưu…' : 'Lưu'}
      </Button>
    </>
  );

  // WF-135: the preview column of the dialog.
  const previewPart =
    sets && left && right ? (
      <>
        <h4 className='reconcile-heading'>Thử trên tệp mẫu</h4>
        <p className='finding-sub'>
          Chọn một tệp mẫu cho mỗi bên rồi bấm “Xem bảng đối soát”: bảng ghép
          theo cột khóa và kết quả từng phép so của cấu hình đang sửa hiện ở
          đây. Chỉ để thử, không lưu gì.
        </p>
        <div className='mapping-file-bar'>
          <Button
            variant='secondary'
            onClick={() => choose('left')}
          >
            {paths.left ? fileName(paths.left) : `Tệp mẫu ${leftCode}…`}
          </Button>
          <Button
            variant='secondary'
            onClick={() => choose('right')}
          >
            {paths.right ? fileName(paths.right) : `Tệp mẫu ${rightCode}…`}
          </Button>
          <Button
            variant='secondary'
            disabled={
              !paths.left ||
              !paths.right ||
              problems.length > 0 ||
              busy !== null
            }
            onClick={runPreview}
          >
            {busy === 'preview' ? 'Đang đối soát…' : 'Xem bảng đối soát'}
          </Button>
        </div>

        {preview && (
          <PreviewTable
            preview={preview}
            leftCode={leftCode}
            rightCode={rightCode}
          />
        )}
      </>
    ) : null;

  return (
    <DialogFrame
      embedded={embedded}
      eyebrow='Cấu hình đối soát'
      title={stepTitle}
      closeLabel='Đóng cấu hình đối soát'
      onClose={onClose}
      className='max-w-[1180px]'
      footer={footer}
      status={ready && <CheckState problems={problems.length} />}
      preview={previewPart}
    >
      {!schemas && !errors && <p className='muted'>Đang tải…</p>}

      {schemas && !ready && (
        <div
          className='notice'
          role='status'
        >
          Nối hai bước <strong>Tệp Excel</strong> đã khai báo cột vào bên trái
          và bên phải của bước này trước.
        </div>
      )}

      {sets && left && right && (
        <>
          <label className='audit-field'>
            <span className='aside-label'>Cấu hình</span>
            <Select
              value={existingKey ?? ''}
              onChange={(event) => pick(event.target.value)}
            >
              <option value=''>Tạo cấu hình mới</option>
              {sets.map((s) => (
                <option
                  key={s.key}
                  value={s.key}
                >
                  {s.definition.name} · v{s.version}
                </option>
              ))}
            </Select>
          </label>

          <div className='schema-grid'>
            <label className='audit-field'>
              <span className='aside-label'>Tên cấu hình</span>
              <Input
                type='text'
                value={draft.name}
                maxLength={80}
                placeholder={`Ví dụ: ${leftCode} ↔ ${rightCode}`}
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
              <span className='aside-label'>Mã lưu</span>
              <Input
                type='text'
                value={draft.key}
                maxLength={64}
                disabled={existingKey !== null}
                title='Định danh của cấu hình; không đổi sau khi lưu.'
                onChange={(event) => {
                  setKeyTouched(true);
                  update({ key: event.target.value.toLowerCase() });
                }}
              />
            </label>
          </div>

          {[
            { schema: left, columns: leftColumns },
            { schema: right, columns: rightColumns },
          ].map(({ schema, columns }, side) => {
            const hint = missingColumnsHint(schema.definition.code, columns);
            return (
              hint && (
                <div
                  key={side}
                  className='notice reconcile-missing'
                  role='status'
                >
                  <span className='notice-body'>{hint}</span>
                  {onOpenSchema && (
                    <Button
                      variant='secondary'
                      onClick={() => onOpenSchema(schema.key)}
                    >
                      Cột của tệp {schema.definition.code}…
                    </Button>
                  )}
                </div>
              )
            );
          })}

          <h4 className='reconcile-heading'>Cột khóa để ghép</h4>
          {draft.keys.map((pair, index) => (
            <div
              key={index}
              className='reconcile-key-row'
            >
              <Select
                aria-label={`Cột khóa ${leftCode}`}
                value={pair.left}
                onChange={(event) =>
                  setKeyPair(index, { left: event.target.value })
                }
              >
                <option value=''>Cột của {leftCode}</option>
                {keyColumns(leftColumns).map((c) => (
                  <option
                    key={c.key}
                    value={c.key}
                  >
                    {columnName(c)}
                  </option>
                ))}
              </Select>
              <span aria-hidden='true'>↔</span>
              <Select
                aria-label={`Cột khóa ${rightCode}`}
                value={pair.right}
                onChange={(event) =>
                  setKeyPair(index, { right: event.target.value })
                }
              >
                <option value=''>Cột của {rightCode}</option>
                {keyColumns(rightColumns).map((c) => (
                  <option
                    key={c.key}
                    value={c.key}
                  >
                    {columnName(c)}
                  </option>
                ))}
              </Select>
              <label className='reconcile-check'>
                <Input
                  type='checkbox'
                  checked={pair.trim}
                  onChange={(event) =>
                    setKeyPair(index, { trim: event.target.checked })
                  }
                />
                Bỏ khoảng trắng hai đầu
              </label>
              <label className='reconcile-check'>
                <Input
                  type='checkbox'
                  checked={pair.ignoreCase}
                  onChange={(event) =>
                    setKeyPair(index, { ignoreCase: event.target.checked })
                  }
                />
                Không phân biệt hoa thường
              </label>
              {draft.keys.length > 1 && (
                <button
                  type='button'
                  className='link-button'
                  onClick={() =>
                    update({ keys: draft.keys.filter((_, i) => i !== index) })
                  }
                >
                  Bỏ
                </button>
              )}
            </div>
          ))}
          {draft.keys.length < MAX_KEYS && (
            <button
              type='button'
              className='link-button'
              onClick={() =>
                update({
                  keys: [
                    ...draft.keys,
                    { left: '', right: '', trim: true, ignoreCase: false },
                  ],
                })
              }
            >
              + cặp cột khóa
            </button>
          )}

          <h4 className='reconcile-heading'>Mỗi tệp đem ra so thế nào</h4>
          <p className='finding-sub'>
            “Dòng” là một dòng trong tệp Excel; “mã” là giá trị ở cột khóa để
            ghép.
          </p>
          <div className='reconcile-sides'>
            {aggregationField('left', left)}
            {aggregationField('right', right)}
          </div>

          <h4 className='reconcile-heading'>Phép so</h4>
          <p className='finding-sub'>
            Mỗi phép so: tổng các cột bên {leftCode} so với tổng các cột bên{' '}
            {rightCode}, phải bằng nhau đúng từng đồng (chênh lệch cho phép: 0).
            Chênh lệch = {leftCode} − {rightCode}. Phép so chữ: một cột Chữ / Mã
            mỗi bên, Trái = Phải; ô trống hoặc không hợp lệ là chưa biết.
          </p>
          {draft.comparisons.map((c, index) => (
            <div
              key={index}
              className='reconcile-comparison'
              data-testid='reconcile-comparison'
            >
              <div className='reconcile-comparison-head'>
                <label className='reconcile-comparison-id'>
                  <span className='aside-label'>Mã phép so</span>
                  <Input
                    type='text'
                    value={c.id}
                    maxLength={20}
                    onChange={(event) =>
                      update(
                        withComparisonId(
                          draft,
                          index,
                          event.target.value.toLowerCase(),
                        ),
                      )
                    }
                  />
                </label>
                <label className='reconcile-comparison-id'>
                  <span className='aside-label'>Tên phép so</span>
                  <Input
                    type='text'
                    value={c.label}
                    maxLength={80}
                    placeholder={c.id}
                    onChange={(event) =>
                      setComparison(index, { label: event.target.value })
                    }
                  />
                </label>
                <span className='finding-sub'>
                  {c.text
                    ? 'Phép so chữ: Trái = Phải'
                    : 'Phép so tiền: tổng bên trái = tổng bên phải'}
                </span>
                <button
                  type='button'
                  className='link-button'
                  onClick={() => update(withoutComparison(draft, index))}
                >
                  Xóa phép so
                </button>
              </div>
              <div className='reconcile-equation'>
                {termsField(
                  index,
                  'left',
                  c.left,
                  leftColumns,
                  leftCode,
                  c.text !== null,
                )}
                <span
                  className='reconcile-equals'
                  aria-hidden='true'
                >
                  =
                </span>
                {termsField(
                  index,
                  'right',
                  c.right,
                  rightColumns,
                  rightCode,
                  c.text !== null,
                )}
              </div>
              <div className='reconcile-comparison-options'>
                {c.text ? (
                  <>
                    <label className='reconcile-check'>
                      <Input
                        type='checkbox'
                        checked={c.text.trim}
                        onChange={(event) =>
                          setComparison(index, {
                            text: { ...c.text!, trim: event.target.checked },
                          })
                        }
                      />
                      Bỏ khoảng trắng hai đầu
                    </label>
                    <label className='reconcile-check'>
                      <Input
                        type='checkbox'
                        checked={c.text.ignoreCase}
                        onChange={(event) =>
                          setComparison(index, {
                            text: {
                              ...c.text!,
                              ignoreCase: event.target.checked,
                            },
                          })
                        }
                      />
                      Không phân biệt hoa thường
                    </label>
                  </>
                ) : (
                  <label className='reconcile-check'>
                    <Input
                      type='checkbox'
                      checked={c.blankAsZero}
                      onChange={(event) =>
                        setComparison(index, {
                          blankAsZero: event.target.checked,
                        })
                      }
                    />
                    Ô trống tính là 0
                  </label>
                )}
                <label className='reconcile-check'>
                  <Input
                    type='checkbox'
                    checked={c.report !== null}
                    onChange={(event) =>
                      setComparison(index, {
                        report: event.target.checked
                          ? DEFAULT_MISSING_SEVERITY
                          : null,
                      })
                    }
                  />
                  Khi không khớp thì báo
                </label>
                {c.report && (
                  <Select
                    aria-label={`Mức độ khi phép so ${c.id} không khớp`}
                    value={c.report}
                    onChange={(event) =>
                      setComparison(index, {
                        report: event.target.value as FindingSeverity,
                      })
                    }
                  >
                    {(Object.keys(severityLabels) as FindingSeverity[]).map(
                      (level) => (
                        <option
                          key={level}
                          value={level}
                        >
                          {severityLabels[level]}
                        </option>
                      ),
                    )}
                  </Select>
                )}
              </div>
            </div>
          ))}
          {draft.comparisons.length < MAX_COMPARISONS && (
            <div className='mapping-file-bar'>
              <Button
                variant='secondary'
                onClick={() =>
                  update({
                    comparisons: [
                      ...draft.comparisons,
                      newComparison(draft, leftColumns, rightColumns),
                    ],
                  })
                }
              >
                Thêm phép so
              </Button>
              <Button
                variant='secondary'
                onClick={() =>
                  update({
                    comparisons: [
                      ...draft.comparisons,
                      newTextComparison(draft, leftColumns, rightColumns),
                    ],
                  })
                }
              >
                Thêm phép so chữ
              </Button>
            </div>
          )}

          <h4 className='reconcile-heading'>Nhóm phép so</h4>
          <p className='finding-sub'>
            Gom các phép so cùng một mục đích để có kết quả riêng cho từng nhóm,
            ví dụ nhóm kiểm tra người bán gồm phép so người bán và phép so tiền
            mặt / chuyển khoản. Một phép so có thể ở nhiều nhóm. Nhóm không khớp
            hết được báo thẳng ra cổng Kết quả của bước này: nối cổng đó vào Gộp
            kết quả, không cần thêm bước Kiểm tra.
          </p>
          {draft.groups.length === 0 ? (
            <p className='finding-sub'>Chưa có nhóm.</p>
          ) : (
            <ul className='reconcile-groups'>
              {draft.groups.map((g, index) => (
                <li key={g.id}>
                  <button
                    type='button'
                    className='reconcile-group-card'
                    onClick={() => setEditing({ index, item: g })}
                    aria-label={`Sửa nhóm ${g.name || g.id}`}
                  >
                    <span className='flex flex-wrap items-center gap-2'>
                      <strong>{g.name || g.id}</strong>
                      {g.report && (
                        <Badge tone='warn'>
                          Báo: {severityLabels[g.report]}
                        </Badge>
                      )}
                    </span>
                    <span className='finding-sub'>
                      {g.comparisons.length === 0
                        ? 'Chưa có phép so nào'
                        : g.comparisons
                            .map((id) => {
                              const c = draft.comparisons.find(
                                (item) => item.id === id,
                              );
                              return c ? c.label.trim() || c.id : id;
                            })
                            .join(' · ')}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
          {draft.groups.length < MAX_COMPARISONS && (
            <Button
              variant='secondary'
              className='self-start'
              disabled={draft.comparisons.length === 0}
              title={
                draft.comparisons.length === 0
                  ? 'Thêm phép so trước'
                  : undefined
              }
              onClick={() => setEditing({ index: null, item: newGroup(draft) })}
            >
              Thêm nhóm
            </Button>
          )}
          {editing && (
            <GroupDialog
              group={editing}
              comparisons={draft.comparisons}
              onChange={(item) => setEditing({ ...editing, item })}
              onClose={() => setEditing(null)}
              onDone={() => {
                update({
                  groups:
                    editing.index === null
                      ? [...draft.groups, editing.item]
                      : draft.groups.map((g, i) =>
                          i === editing.index ? editing.item : g,
                        ),
                });
                setEditing(null);
              }}
              onRemove={() => {
                update({
                  groups: draft.groups.filter((_, i) => i !== editing.index),
                });
                setEditing(null);
              }}
            />
          )}

          <h4 className='reconcile-heading'>Đơn chỉ có ở một tệp</h4>
          <p className='finding-sub'>
            Khi chạy, mỗi mã chỉ thấy ở một tệp thành một kết quả cần xác minh
            với chứng từ nguồn (dòng trống cột khóa không tính). Nối cổng “Kết
            quả” của bước này tới “Lưu lần đối soát”.
          </p>
          {(
            [
              ['left', leftName, rightName, draft.missingLeft],
              ['right', rightName, leftName, draft.missingRight],
            ] as const
          ).map(([side, found, absent, severity]) => {
            const setSeverity = (next: FindingSeverity | null) =>
              update(
                side === 'left'
                  ? { missingLeft: next }
                  : { missingRight: next },
              );
            return (
              <div
                key={side}
                className='reconcile-key-row'
                data-testid={`missing-${side}`}
              >
                <label className='reconcile-check'>
                  <Input
                    type='checkbox'
                    checked={severity !== null}
                    onChange={(event) =>
                      setSeverity(
                        event.target.checked ? DEFAULT_MISSING_SEVERITY : null,
                      )
                    }
                  />
                  Báo đơn có ở {found} nhưng không có ở {absent}
                </label>
                {severity && (
                  <Select
                    aria-label={`Mức độ khi đơn chỉ có ở ${found}`}
                    value={severity}
                    onChange={(event) =>
                      setSeverity(event.target.value as FindingSeverity)
                    }
                  >
                    {(Object.keys(severityLabels) as FindingSeverity[]).map(
                      (level) => (
                        <option
                          key={level}
                          value={level}
                        >
                          {severityLabels[level]}
                        </option>
                      ),
                    )}
                  </Select>
                )}
              </div>
            );
          })}
        </>
      )}

      {errors && (
        <div
          className='notice notice-error'
          role='alert'
        >
          <span className='notice-kicker'>Chưa làm được</span>
          <ul className='mapping-errors'>
            {errors.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        </div>
      )}
    </DialogFrame>
  );
}

interface PreviewTableProps {
  preview: ReconcilePreview;
  leftCode: string;
  rightCode: string;
}

/** CR-029: one group of comparisons: its name, its comparisons and whether it reports. */
function GroupDialog({
  group,
  comparisons,
  onChange,
  onClose,
  onDone,
  onRemove,
}: {
  group: { index: number | null; item: GroupDraft };
  comparisons: ComparisonDraft[];
  onChange: (item: GroupDraft) => void;
  onClose: () => void;
  onDone: () => void;
  onRemove: () => void;
}) {
  const isNew = group.index === null;
  const item = group.item;
  const toggle = (id: string, on: boolean) =>
    onChange({
      ...item,
      comparisons: on
        ? comparisons
            .map((c) => c.id)
            .filter((c) => c === id || item.comparisons.includes(c))
        : item.comparisons.filter((c) => c !== id),
    });
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
    >
      <DialogContent className='max-w-[640px]'>
        <DialogHeader>
          <DialogTitle asChild>
            <h3 className='m-0'>
              {isNew ? 'Thêm nhóm phép so' : 'Sửa nhóm phép so'}
            </h3>
          </DialogTitle>
          <DialogCloseButton label='Đóng' />
        </DialogHeader>
        <DialogBody>
          <label className='audit-field'>
            <span className='aside-label'>Tên nhóm</span>
            <Input
              type='text'
              value={item.name}
              maxLength={80}
              onChange={(event) =>
                onChange({ ...item, name: event.target.value })
              }
            />
          </label>
          <fieldset className='mt-4'>
            <legend className='aside-label mb-2'>
              Phép so trong nhóm ({item.comparisons.length}/{comparisons.length}
              )
            </legend>
            <div className='flex flex-col divide-y divide-line rounded-md border border-line'>
              {comparisons.map((c) => (
                <label
                  key={c.id}
                  className='flex cursor-pointer items-center gap-3 px-3 py-2 hover:bg-surface-sunken'
                >
                  <Input
                    type='checkbox'
                    checked={item.comparisons.includes(c.id)}
                    onChange={(event) => toggle(c.id, event.target.checked)}
                  />
                  <span className='flex-1'>{c.label.trim() || c.id}</span>
                  {c.label.trim() && (
                    <span className='muted text-sm'>{c.id}</span>
                  )}
                </label>
              ))}
            </div>
          </fieldset>
          <div className='mt-4 flex flex-wrap items-center gap-3 border-t border-line pt-4'>
            <label className='reconcile-check'>
              <Input
                type='checkbox'
                checked={item.report !== null}
                onChange={(event) =>
                  onChange({
                    ...item,
                    report: event.target.checked
                      ? DEFAULT_MISSING_SEVERITY
                      : null,
                  })
                }
              />
              Khi nhóm không khớp hết thì báo
            </label>
            {item.report && (
              <Select
                aria-label='Mức độ khi nhóm không khớp'
                value={item.report}
                onChange={(event) =>
                  onChange({
                    ...item,
                    report: event.target.value as FindingSeverity,
                  })
                }
              >
                {(Object.keys(severityLabels) as FindingSeverity[]).map(
                  (level) => (
                    <option
                      key={level}
                      value={level}
                    >
                      {severityLabels[level]}
                    </option>
                  ),
                )}
              </Select>
            )}
          </div>
        </DialogBody>
        <DialogFooter>
          {!isNew && (
            <Button
              variant='secondary'
              className='mr-auto text-out-text'
              onClick={onRemove}
            >
              Xóa nhóm
            </Button>
          )}
          <Button
            variant='secondary'
            onClick={onClose}
          >
            Hủy
          </Button>
          <Button
            variant='primary'
            disabled={!item.name.trim() || item.comparisons.length === 0}
            onClick={onDone}
          >
            {isNew ? 'Thêm' : 'Lưu'}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function PreviewTable({ preview, leftCode, rightCode }: PreviewTableProps) {
  const issues = [
    ...preview.left.issues.map((issue) => ({ ...issue, file: leftCode })),
    ...preview.right.issues.map((issue) => ({ ...issue, file: rightCode })),
  ];
  const table = preview.table;
  const counts = new Map<MatchOutcome, number>();
  for (const row of table?.rows ?? []) {
    counts.set(row.outcome, (counts.get(row.outcome) ?? 0) + 1);
  }
  const oneSided = table ? oneSidedCounts(table) : null;
  return (
    <div className='reconcile-preview'>
      <p className='finding-sub'>
        {leftCode}: {preview.left.fileName} ·{' '}
        {formatNumber(preview.left.records)} dòng · {rightCode}:{' '}
        {preview.right.fileName} · {formatNumber(preview.right.records)} dòng
      </p>
      <TableIssues issues={issues} />
      {!table ? (
        <p className='notice notice-error'>
          Tệp mẫu có lỗi chặn nên chưa dựng được bảng đối soát.
        </p>
      ) : (
        <>
          <p className='reconcile-counts'>
            {(Object.keys(OUTCOME) as MatchOutcome[]).map((outcome) => (
              <Badge
                key={outcome}
                tone={OUTCOME[outcome].tone}
              >
                {OUTCOME[outcome].label}:{' '}
                {formatNumber(counts.get(outcome) ?? 0)}
              </Badge>
            ))}
          </p>
          {oneSided && (
            <p
              className='finding-sub'
              data-testid='one-sided-counts'
            >
              Mã chỉ có ở {leftCode}: {formatNumber(oneSided.leftOnly)} · chỉ có
              ở {rightCode}: {formatNumber(oneSided.rightOnly)}
            </p>
          )}
          <ReconcileResultTable
            table={table}
            left={{
              code: leftCode,
              fileName: preview.left.fileName,
              sheet: preview.left.sheet,
            }}
            right={{
              code: rightCode,
              fileName: preview.right.fileName,
              sheet: preview.right.sheet,
            }}
          />
        </>
      )}
    </div>
  );
}
