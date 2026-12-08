import { useEffect, useState } from 'react';

import {
  chooseWorkbook,
  criteriaAsTable,
  criteriaWarnings,
  listCriteriaSets,
  listOperators,
  listReconcileSets,
  listSourceSchemas,
  previewCriteria,
  reconcileTableColumns,
  saveCriteriaSet,
} from '../api';
import { fileName, formatNumber } from '../lib/format';
import type { Tone } from '../lib/format';
import { messageLines } from '../lib/mapping';
import { opOptions } from '../lib/cells';
import type { OpOption } from '../lib/cells';
import {
  GROUP_TESTS,
  MAX_RULES,
  criteriaProblems,
  emptyCriteriaDraft,
  fromCriteriaDefinition,
  needsQuantifier,
  newCriterion,
  newRule,
  outcomesFor,
  pickTarget,
  suggestedSeverity,
  targetOf,
  toCriteriaDefinition,
  usableGroups,
} from '../lib/criteriaSet';
import type {
  CriteriaDraft,
  CriterionDraft,
  RuleDraft,
} from '../lib/criteriaSet';
import { emptyTable } from '../lib/decisionTable';
import { columnName } from '../lib/reconcileSet';
import { checkItemFromPreview } from '../lib/resultTable';
import { COLUMN_TYPES, keyFromLabel } from '../lib/sourceSchema';
import type {
  CheckInput,
  CheckPreview,
  CriteriaSetDefinition,
  DefinitionVersion,
  OnMissing,
  Quantifier,
  ReconcileSetDefinition,
  SchemaColumn,
  Severity,
  SourceSchemaDefinition,
} from '../types';
import { Badge } from './Badge';
import { Button } from './ui/button';
import { DialogFrame } from './ui/dialog';
import { Select } from './Select';
import { CellEditor } from './CellEditor';
import { DecisionTableEditor } from './DecisionTableEditor';
import { CheckResultTable } from './ResultTable';
import { TableIssues } from './TableIssues';

type Saved = DefinitionVersion<CriteriaSetDefinition>;

/** What the check step reads, from the canvas connections. */
export type CheckSource =
  | { kind: 'FILE'; schemaKey: string }
  | {
      kind: 'RECONCILE';
      setKey: string;
      leftSchemaKey: string;
      rightSchemaKey: string;
    };

const SEVERITY: { value: Severity; label: string; tone: Tone }[] = [
  { value: 'ERROR', label: 'Lỗi', tone: 'danger' },
  { value: 'WARNING', label: 'Cảnh báo', tone: 'amber' },
  { value: 'INFO', label: 'Thông tin', tone: 'accent' },
];

/** A preview with the definition it ran (the draft may change afterwards). */
type Previewed = CheckPreview & { definition: CriteriaSetDefinition };

const typeLabel = (type: SchemaColumn['type']) =>
  COLUMN_TYPES.find((t) => t.type === type)?.label ?? type;

interface CriteriaModalProps {
  stepTitle: string;
  criteriaKey: string | null;
  /** `null` when the step has no usable input yet. */
  source: CheckSource | null;
  onSaved: (saved: Saved) => void;
  onClose: () => void;
  /** Drawn inside the settings dialog instead of as its own dialog. */
  embedded?: boolean;
}

/**
 * WF-075: configures a check step over the canvas: criteria chosen from the
 * input's columns, a combination, severities (Q-5 switch) and a neutral
 * message; a preview runs it on sample files without storing anything.
 */
export function CriteriaModal({
  stepTitle,
  criteriaKey,
  source,
  onSaved,
  onClose,
  embedded = false,
}: CriteriaModalProps) {
  const [sets, setSets] = useState<Saved[] | null>(null);
  const [columns, setColumns] = useState<SchemaColumn[] | null>(null);
  // WF-089: the order table's columns of a file with a group column.
  const [orderColumns, setOrderColumns] = useState<SchemaColumn[] | null>(null);
  const [schemas, setSchemas] = useState<{
    file?: SourceSchemaDefinition;
    left?: SourceSchemaDefinition;
    right?: SourceSchemaDefinition;
    set?: ReconcileSetDefinition;
  }>({});
  const [draft, setDraft] = useState<CriteriaDraft>(() => emptyCriteriaDraft());
  const [suggest, setSuggest] = useState(true);
  const [keyTouched, setKeyTouched] = useState(false);
  const [existingKey, setExistingKey] = useState<string | null>(null);
  const [paths, setPaths] = useState<(string | null)[]>([null, null]);
  const [preview, setPreview] = useState<Previewed | null>(null);
  const [busy, setBusy] = useState<'preview' | 'saving' | null>(null);
  const [errors, setErrors] = useState<string[] | null>(null);
  // WF-111: tests offered, from `list_operators`; table warnings from Rust.
  const [options, setOptions] = useState<OpOption[]>([]);
  const [warnings, setWarnings] = useState<string[]>([]);
  const onReconcile = source?.kind === 'RECONCILE';
  // The editor builds `source` on every render; reload only when it really changes.
  const sourceKey = JSON.stringify(source);

  useEffect(() => {
    const load = async () => {
      const [allSets, allSchemas, reconcileSets, catalog] = await Promise.all([
        listCriteriaSets(),
        listSourceSchemas(),
        source?.kind === 'RECONCILE'
          ? listReconcileSets()
          : Promise.resolve([]),
        listOperators(),
      ]);
      setSets(allSets);
      setOptions(opOptions(catalog));
      const schema = (key: string) => allSchemas.find((s) => s.key === key);
      let found: SchemaColumn[] = [];
      let groupKey: string[] = [];
      if (source?.kind === 'FILE') {
        const file = schema(source.schemaKey);
        if (file) {
          setSchemas({ file: file.definition });
          found = file.columns ?? file.definition.columns;
          groupKey = file.definition.group_key;
          setOrderColumns(file.orderColumns?.length ? file.orderColumns : null);
        }
      } else if (source?.kind === 'RECONCILE') {
        const set = reconcileSets.find((s) => s.key === source.setKey);
        const left = schema(source.leftSchemaKey);
        const right = schema(source.rightSchemaKey);
        if (set && left && right) {
          setSchemas({
            left: left.definition,
            right: right.definition,
            set: set.definition,
          });
          found = await reconcileTableColumns(set.definition, left.definition);
        }
      }
      setColumns(found);
      const current = allSets.find((s) => s.key === criteriaKey);
      if (current) {
        setDraft(
          fromCriteriaDefinition(
            current.key,
            await criteriaAsTable(current.definition, found),
          ),
        );
        setSuggest(false);
        setKeyTouched(true);
        setExistingKey(current.key);
      } else {
        setDraft(emptyCriteriaDraft(groupKey));
      }
    };
    load().catch((cause) => setErrors(messageLines(cause)));
  }, [criteriaKey, sourceKey]);

  const cols = (draft.table === 'ORDER' && orderColumns) || columns || [];
  // WF-090: column groups of the file schema; a reconciliation table has none.
  const groups = (!onReconcile && schemas.file?.column_groups) || [];
  const offeredGroups = usableGroups(groups, cols);
  const problems =
    columns && columns.length > 0 && options.length > 0
      ? criteriaProblems(draft, cols, groups, options)
      : [];
  const tableDefinition =
    draft.decisionTable && problems.length === 0
      ? JSON.stringify(toCriteriaDefinition(draft, cols, groups))
      : null;

  // CR-010 §5.4: shadowed rows, asked from Rust once the table is complete.
  useEffect(() => {
    if (!tableDefinition) {
      setWarnings([]);
      return;
    }
    let live = true;
    const timer = setTimeout(() => {
      criteriaWarnings(JSON.parse(tableDefinition) as CriteriaSetDefinition)
        .then((found) => live && setWarnings(found))
        .catch(() => live && setWarnings([]));
    }, 250);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [tableDefinition]);
  const ready = cols.length > 0;
  const groupValue = new Set(
    cols.filter((c) => c.group_value).map((c) => c.key),
  );

  const update = (patch: Partial<CriteriaDraft>) => {
    setDraft((current) => ({ ...current, ...patch }));
    setPreview(null);
  };
  const setCriterion = (index: number, patch: Partial<CriterionDraft>) =>
    update({
      criteria: draft.criteria.map((c, i) =>
        i === index ? { ...c, ...patch } : c,
      ),
    });

  const setRule = (index: number, patch: Partial<RuleDraft>) =>
    update({
      rules: draft.rules.map((r, i) => (i === index ? { ...r, ...patch } : r)),
    });

  const pick = async (key: string) => {
    const chosen = sets?.find((s) => s.key === key);
    setErrors(null);
    setPreview(null);
    if (chosen) {
      // CR-010 §7: a WF-105 prefix table opens as the decision table it means.
      try {
        setDraft(
          fromCriteriaDefinition(
            chosen.key,
            await criteriaAsTable(chosen.definition, columns ?? []),
          ),
        );
      } catch (cause) {
        setErrors(messageLines(cause));
        return;
      }
      setSuggest(false);
      setKeyTouched(true);
      setExistingKey(chosen.key);
    } else {
      setDraft(emptyCriteriaDraft(schemas.file?.group_key ?? []));
      setSuggest(true);
      setKeyTouched(false);
      setExistingKey(null);
    }
  };

  const setCombination = (combination: CriteriaDraft['combination']) =>
    update(
      suggest
        ? { combination, severity: suggestedSeverity(combination) }
        : { combination },
    );

  // WF-111: a table has severities per row; its message is the "không đủ dữ liệu" text.
  const setTableMode = (on: boolean) =>
    update(
      on
        ? {
            decisionTable: draft.decisionTable ?? emptyTable(),
            message:
              draft.message ||
              'Dữ liệu chưa đủ để kết luận — cần xác minh với chứng từ nguồn',
          }
        : { decisionTable: null },
    );

  const toggleSuggest = (on: boolean) => {
    setSuggest(on);
    update({ severity: on ? suggestedSeverity(draft.combination) : {} });
  };

  const choose = async (index: number) => {
    const path = await chooseWorkbook('excel');
    if (path) {
      setPaths((current) => current.map((p, i) => (i === index ? path : p)));
      setPreview(null);
    }
  };

  const neededFiles = onReconcile ? 2 : 1;
  const input = (): CheckInput | null => {
    if (onReconcile) {
      return schemas.left &&
        schemas.right &&
        schemas.set &&
        paths[0] &&
        paths[1]
        ? {
            kind: 'RECONCILE',
            left: { path: paths[0], schema: schemas.left },
            right: { path: paths[1], schema: schemas.right },
            set: schemas.set,
          }
        : null;
    }
    return schemas.file && paths[0]
      ? { kind: 'FILE', source: { path: paths[0], schema: schemas.file } }
      : null;
  };

  const runPreview = async () => {
    const chosen = input();
    if (!chosen) {
      return;
    }
    setBusy('preview');
    try {
      const definition = toCriteriaDefinition(draft, cols, groups);
      const result = await previewCriteria(chosen, definition);
      // WF-105: a prefix table's results name the rules it compiles into.
      const shown: CriteriaSetDefinition = result.rules
        ? { ...definition, combination: { kind: 'RULES', rules: result.rules } }
        : definition;
      setPreview({ ...result, definition: shown });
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
      const result = await saveCriteriaSet(
        draft.key.trim(),
        toCriteriaDefinition(draft, cols, groups),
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

  const fileLabels = onReconcile
    ? [
        `Tệp mẫu ${schemas.left?.code ?? 'trái'}…`,
        `Tệp mẫu ${schemas.right?.code ?? 'phải'}…`,
      ]
    : [`Tệp mẫu ${schemas.file?.code ?? ''}…`];

  const footer = (
    <>
      <span className='finding-sub'>
        {problems.length > 0
          ? problems.join(' ')
          : 'Mỗi lần lưu là một phiên bản mới.'}
      </span>
      <Button
        variant="secondary"
        onClick={onClose}
      >
        Đóng
      </Button>
      <Button
        variant="primary"
        disabled={
          !ready ||
          problems.length > 0 ||
          busy !== null ||
          sets === null ||
          !draft.key.trim()
        }
        onClick={save}
      >
        {busy === 'saving' ? 'Đang lưu…' : 'Lưu phiên bản mới'}
      </Button>
    </>
  );

  return (
    <DialogFrame
      embedded={embedded}
      eyebrow="Bộ tiêu chí kiểm tra"
      eyebrowClassName="text-xl"
      title={stepTitle}
      closeLabel="Đóng bộ tiêu chí"
      onClose={onClose}
      className="max-w-[1180px]"
      footer={footer}
    >
      {!columns && !errors && <p className='muted'>Đang tải…</p>}

      {columns && !ready && (
        <div
          className='notice'
          role='status'
        >
          Nối bước này với <strong>một</strong> Tệp Excel đã khai báo cột,
          hoặc với một bước Đối soát đã có cấu hình, trước.
        </div>
      )}

      {sets && ready && (
        <>
          <p className='finding-sub'>
            {onReconcile
              ? `Đọc bảng đối soát ${schemas.set?.name ?? ''} (chỉ đọc, không sửa bảng).`
              : `Đọc tệp ${schemas.file?.name ?? ''} (${schemas.file?.code ?? ''}).`}
          </p>
          {!onReconcile && orderColumns && (
            <fieldset className='schema-modes reconcile-aggregation'>
              <legend className='aside-label text-sm text-ink'>
                Bảng của tệp
              </legend>
              {(
                [
                  [
                    'LINE',
                    'Bảng theo dòng hàng',
                    'Mỗi dòng của tệp một dòng.',
                  ],
                  [
                    'ORDER',
                    'Bảng theo đơn',
                    'Mỗi mã một dòng, có các cột tính theo đơn.',
                  ],
                ] as const
              ).map(([option, label, hint]) => (
                <label
                  key={option}
                  className='schema-mode'
                >
                  <input
                    type='radio'
                    name='criteria-table'
                    checked={draft.table === option}
                    onChange={() => update({ table: option })}
                  />
                  <span>
                    <strong>{label}</strong>
                    <span className='finding-sub'>{hint}</span>
                  </span>
                </label>
              ))}
            </fieldset>
          )}
          <label className='audit-field'>
            <span className='aside-label text-sm text-ink'>
              Bộ tiêu chí
            </span>
            <Select
              value={existingKey ?? ''}
              onChange={(event) => pick(event.target.value)}
            >
              <option value=''>Tạo bộ tiêu chí mới</option>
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
              <span className='aside-label text-sm text-ink'>
                Tên bộ tiêu chí
              </span>
              <input
                type='text'
                value={draft.name}
                maxLength={80}
                placeholder='Ví dụ: SALE không giảm giá dòng'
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
              <input
                type='text'
                value={draft.key}
                maxLength={64}
                disabled={existingKey !== null}
                title='Định danh của bộ tiêu chí; không đổi sau khi lưu.'
                onChange={(event) => {
                  setKeyTouched(true);
                  update({ key: event.target.value.toLowerCase() });
                }}
              />
            </label>
          </div>

          <fieldset className='schema-modes reconcile-aggregation'>
            <legend className='aside-label text-sm text-ink'>
              Cách kiểm tra
            </legend>
            {(
              [
                [
                  false,
                  'Theo luật',
                  'Tiêu chí, cách kết hợp VÀ / HOẶC / KHÔNG và luật tự khai báo.',
                ],
                [
                  true,
                  'Theo bảng',
                  'Nhiều trường hợp cùng dạng: cột chính chọn dòng (theo ưu tiên), rồi kiểm các cột điều kiện.',
                ],
              ] as const
            ).map(([on, label, hint]) => (
              <label
                key={label}
                className='schema-mode'
              >
                <input
                  type='radio'
                  name='criteria-mode'
                  checked={!!draft.decisionTable === on}
                  onChange={() => setTableMode(on)}
                />
                <span>
                  <strong>{label}</strong>
                  <span className='finding-sub'>{hint}</span>
                </span>
              </label>
            ))}
          </fieldset>

          {!onReconcile && (
            <>
              <h4 className='reconcile-heading text-xl'>Cấp độ kiểm tra</h4>
              <fieldset className='schema-modes reconcile-aggregation'>
                <legend className='aside-label text-sm text-ink'>
                  Kiểm tra
                </legend>
                {(
                  [
                    [
                      'ROW',
                      'Từng dòng',
                      'Mỗi dòng của tệp là một kết quả.',
                    ],
                    [
                      'GROUP',
                      'Theo nhóm',
                      'Các dòng cùng mã (ví dụ cùng hóa đơn) là một kết quả.',
                    ],
                  ] as const
                ).map(([grain, label, hint]) => (
                  <label
                    key={grain}
                    className='schema-mode'
                  >
                    <input
                      type='radio'
                      name='criteria-grain'
                      checked={draft.grain === grain}
                      onChange={() => update({ grain })}
                    />
                    <span>
                      <strong>{label}</strong>
                      <span className='finding-sub'>{hint}</span>
                    </span>
                  </label>
                ))}
              </fieldset>
              {draft.grain === 'GROUP' && (
                <div className='reconcile-key-row'>
                  <span className='aside-label'>Nhóm theo</span>
                  {cols
                    .filter((c) => c.type === 'TEXT' || c.type === 'CODE')
                    .map((c) => (
                      <label
                        key={c.key}
                        className='reconcile-check'
                      >
                        <input
                          type='checkbox'
                          checked={draft.groupKey.includes(c.key)}
                          onChange={(event) =>
                            update({
                              groupKey: event.target.checked
                                ? [...draft.groupKey, c.key]
                                : draft.groupKey.filter((k) => k !== c.key),
                            })
                          }
                        />
                        {columnName(c)}
                      </label>
                    ))}
                </div>
              )}
            </>
          )}

          {draft.decisionTable ? (
            <DecisionTableEditor
              table={draft.decisionTable}
              columns={cols}
              options={options}
              groupGrain={draft.grain === 'GROUP' && !onReconcile}
              warnings={warnings}
              onChange={(decisionTable) => update({ decisionTable })}
            />
          ) : (
            <>
              <h4 className='reconcile-heading'>Tiêu chí</h4>
              {draft.criteria.map((c, index) => {
                const column = cols.find((col) => col.key === c.column);
                return (
                  <div
                    key={index}
                    className='reconcile-comparison criteria-row'
                  >
                    <label className='audit-field criteria-id'>
                      <span className='aside-label'>Mã</span>
                      <input
                        type='text'
                        value={c.id}
                        maxLength={20}
                        onChange={(event) =>
                          setCriterion(index, {
                            id: event.target.value.toLowerCase(),
                          })
                        }
                      />
                    </label>
                    {draft.grain === 'GROUP' &&
                      !onReconcile &&
                      (column || c.group) &&
                      needsQuantifier(c, cols, groups) && (
                        <label className='audit-field'>
                          <span className='aside-label'>Trong nhóm</span>
                          <Select
                            value={c.quantifier}
                            onChange={(event) =>
                              setCriterion(index, {
                                quantifier: event.target
                                  .value as Quantifier,
                              })
                            }
                          >
                            <option value='ANY_LINE'>có dòng nào</option>
                            <option value='ALL_LINES'>mọi dòng</option>
                          </Select>
                        </label>
                      )}
                    <label className='audit-field'>
                      <span className='aside-label'>Cột</span>
                      <Select
                        aria-label={`Cột của tiêu chí ${c.id}`}
                        value={targetOf(c)}
                        onChange={(event) =>
                          setCriterion(
                            index,
                            pickTarget(
                              event.target.value,
                              c.op,
                              cols,
                              options,
                            ),
                          )
                        }
                      >
                        <option value=''>Chọn cột</option>
                        {cols.map((col) => (
                          <option
                            key={col.key}
                            value={col.key}
                          >
                            {columnName(col)} · {typeLabel(col.type)}
                            {groupValue.has(col.key)
                              ? ' · giá trị của nhóm'
                              : ''}
                          </option>
                        ))}
                        {offeredGroups.map((g) => (
                          <option
                            key={g.name}
                            value={targetOf({ column: '', group: g.name })}
                          >
                            Nhóm cột: {g.name} · {g.columns.length} cột
                          </option>
                        ))}
                      </Select>
                    </label>
                    <CellEditor
                      cell={c}
                      // A column group takes "có giá trị" / "trống" only (WF-090).
                      type={c.group ? 'TEXT' : column?.type}
                      columns={cols}
                      options={
                        c.group
                          ? options.filter((o) =>
                              GROUP_TESTS.some((t) => t.op === o.op),
                            )
                          : options
                      }
                      label={`tiêu chí ${c.id}`}
                      disabled={!column && !c.group}
                      onChange={(cell) => setCriterion(index, cell)}
                    />
                    {c.op !== 'HAS_VALUE' && c.op !== 'IS_EMPTY' && (
                      <label className='audit-field'>
                        <span className='aside-label'>Ô trống</span>
                        <Select
                          value={c.onMissing}
                          onChange={(event) =>
                            setCriterion(index, {
                              onMissing: event.target.value as OnMissing,
                            })
                          }
                        >
                          <option value='UNKNOWN'>chưa biết</option>
                          <option value='FALSE'>tính là không thỏa</option>
                          <option value='TRUE'>tính là thỏa</option>
                        </Select>
                      </label>
                    )}
                    <button
                      type="button"
                      className='link-button'
                      onClick={() =>
                        update({
                          criteria: draft.criteria.filter(
                            (_, i) => i !== index,
                          ),
                        })
                      }
                    >
                      Xóa
                    </button>
                  </div>
                );
              })}
              {draft.criteria.length < 50 && (
                <Button
                  variant="secondary"
                  onClick={() =>
                    update({
                      criteria: [...draft.criteria, newCriterion(draft)],
                    })
                  }
                >
                  Thêm tiêu chí
                </Button>
              )}

              <h4 className='reconcile-heading'>Kết hợp tiêu chí</h4>
              <fieldset className='schema-modes reconcile-aggregation'>
                <legend className='aside-label'>Cách kết hợp</legend>
                {(
                  [
                    [
                      'EXPRESSION',
                      'Biểu thức',
                      'Báo khi biểu thức đúng, ví dụ c1 VÀ (c2 HOẶC c3).',
                    ],
                    [
                      'CLASSIFY',
                      'Phân loại',
                      'Full / Partial / No Match theo số tiêu chí thỏa.',
                    ],
                  ] as const
                ).map(([combination, label, hint]) => (
                  <label
                    key={combination}
                    className='schema-mode'
                  >
                    <input
                      type='radio'
                      name='criteria-combination'
                      checked={draft.combination === combination}
                      onChange={() => setCombination(combination)}
                    />
                    <span>
                      <strong>{label}</strong>
                      <span className='finding-sub'>{hint}</span>
                    </span>
                  </label>
                ))}
              </fieldset>
              {draft.combination === 'EXPRESSION' && (
                <label className='audit-field'>
                  <span className='aside-label'>
                    Biểu thức (VÀ, HOẶC, KHÔNG, dấu ngoặc)
                  </span>
                  <input
                    type='text'
                    value={draft.expression}
                    maxLength={500}
                    placeholder='c1 VÀ (c2 HOẶC c3)'
                    onChange={(event) =>
                      update({ expression: event.target.value })
                    }
                  />
                </label>
              )}
            </>
          )}

          <h4 className='reconcile-heading'>Mức độ</h4>
          <label className='reconcile-check'>
            <input
              type='checkbox'
              checked={suggest}
              onChange={(event) => toggleSuggest(event.target.checked)}
            />
            Gợi ý mức độ
          </label>
          <div className='criteria-severity'>
            {(draft.decisionTable
              ? [
                  {
                    outcome: 'INSUFFICIENT_DATA' as const,
                    label: 'Không đủ dữ liệu',
                  },
                ]
              : outcomesFor(draft.combination, draft.rules.length > 0)
            ).map(({ outcome, label }) => (
              <label
                key={outcome}
                className='audit-field'
              >
                <span className='aside-label'>{label}</span>
                <Select
                  value={draft.severity[outcome] ?? ''}
                  onChange={(event) => {
                    const next = { ...draft.severity };
                    if (event.target.value) {
                      next[outcome] = event.target.value as Severity;
                    } else {
                      delete next[outcome];
                    }
                    update({ severity: next });
                  }}
                >
                  <option value=''>Không báo</option>
                  {SEVERITY.map((s) => (
                    <option
                      key={s.value}
                      value={s.value}
                    >
                      {s.label}
                    </option>
                  ))}
                </Select>
              </label>
            ))}
          </div>

          <label className='audit-field'>
            <span className='aside-label'>Câu thông báo (trung tính)</span>
            <input
              type='text'
              value={draft.message}
              maxLength={300}
              placeholder='Ví dụ: Chênh lệch cần kiểm tra'
              onChange={(event) => update({ message: event.target.value })}
            />
          </label>

          {draft.combination === 'EXPRESSION' && !draft.decisionTable && (
            <>
              <h4 className='reconcile-heading'>Luật</h4>
              <p className='finding-sub'>
                Luật r1 là biểu thức, mức độ và câu thông báo ở trên. Mỗi
                luật thêm có biểu thức, câu thông báo và mức độ riêng; một
                dòng / nhóm không đạt khi có ít nhất một luật đúng.
              </p>
              {draft.rules.map((rule, index) => (
                <div
                  key={rule.id}
                  className='reconcile-comparison criteria-row'
                  data-testid='criteria-rule'
                >
                  <label className='audit-field criteria-id'>
                    <span className='aside-label'>Mã</span>
                    <input
                      type='text'
                      value={rule.id}
                      readOnly
                      aria-label={`Mã luật ${rule.id}`}
                    />
                  </label>
                  <label className='audit-field'>
                    <span className='aside-label'>Tên luật</span>
                    <input
                      type='text'
                      aria-label={`Tên luật ${rule.id}`}
                      value={rule.name}
                      maxLength={80}
                      onChange={(event) =>
                        setRule(index, { name: event.target.value })
                      }
                    />
                  </label>
                  <label className='audit-field'>
                    <span className='aside-label'>Biểu thức</span>
                    <input
                      type='text'
                      aria-label={`Biểu thức luật ${rule.id}`}
                      value={rule.expression}
                      maxLength={500}
                      placeholder='c1 VÀ KHÔNG c2'
                      onChange={(event) =>
                        setRule(index, { expression: event.target.value })
                      }
                    />
                  </label>
                  <label className='audit-field'>
                    <span className='aside-label'>Câu thông báo</span>
                    <input
                      type='text'
                      aria-label={`Câu thông báo luật ${rule.id}`}
                      value={rule.message}
                      maxLength={300}
                      onChange={(event) =>
                        setRule(index, { message: event.target.value })
                      }
                    />
                  </label>
                  <label className='audit-field'>
                    <span className='aside-label'>Mức độ</span>
                    <Select
                      aria-label={`Mức độ luật ${rule.id}`}
                      value={rule.severity}
                      onChange={(event) =>
                        setRule(index, {
                          severity: event.target.value as Severity | '',
                        })
                      }
                    >
                      <option value=''>Chọn mức độ</option>
                      {SEVERITY.map((s) => (
                        <option
                          key={s.value}
                          value={s.value}
                        >
                          {s.label}
                        </option>
                      ))}
                    </Select>
                  </label>
                  <button
                    type="button"
                    className='link-button'
                    aria-label={`Bỏ luật ${rule.id}`}
                    onClick={() =>
                      update({
                        rules: draft.rules.filter((_, i) => i !== index),
                      })
                    }
                  >
                    Bỏ
                  </button>
                </div>
              ))}
              {draft.rules.length + 1 < MAX_RULES && (
                <Button
                  variant="secondary"
                  onClick={() =>
                    update({
                      rules: [
                        ...draft.rules,
                        newRule(
                          draft,
                          suggest ? (draft.severity.FULL_MATCH ?? '') : '',
                        ),
                      ],
                    })
                  }
                >
                  Thêm luật
                </Button>
              )}
            </>
          )}

          <h4 className='reconcile-heading'>Xem trước trên tệp mẫu</h4>
          <div className='mapping-file-bar'>
            {fileLabels.map((label, index) => (
              <Button
                key={index}
                variant="secondary"
                onClick={() => choose(index)}
              >
                {paths[index] ? fileName(paths[index] ?? '') : label}
              </Button>
            ))}
            <Button
              variant="secondary"
              disabled={
                paths.slice(0, neededFiles).some((p) => !p) ||
                problems.length > 0 ||
                busy !== null
              }
              onClick={runPreview}
            >
              {busy === 'preview' ? 'Đang kiểm tra…' : 'Xem kết quả'}
            </Button>
            <span className='finding-sub'>
              Chỉ để xem, không lưu kết quả.
            </span>
          </div>

          {preview && <CheckPreviewTable preview={preview} />}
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

function CheckPreviewTable({ preview }: { preview: Previewed }) {
  const results = preview.results;
  const counts = new Map<string, number>();
  for (const row of results ?? []) {
    const key = row.severity ?? 'NONE';
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  const issues = preview.sides.flatMap((side) =>
    side.issues.map((issue) => ({ ...issue, file: side.fileName })),
  );
  return (
    <div className='reconcile-preview'>
      <p className='finding-sub'>
        {preview.sides
          .map((s) => `${s.fileName} · ${formatNumber(s.records)} dòng`)
          .join(' · ')}{' '}
        · Quy tắc do bạn tạo
      </p>
      <TableIssues issues={issues} />
      {!results ? (
        <p className='notice notice-error'>
          Tệp mẫu có lỗi chặn nên chưa kiểm tra được.
        </p>
      ) : (
        <>
          <p className='reconcile-counts'>
            {SEVERITY.map((s) => (
              <Badge
                key={s.value}
                tone={s.tone}
              >
                {s.label}: {formatNumber(counts.get(s.value) ?? 0)}
              </Badge>
            ))}
            <Badge tone='muted'>
              Không báo: {formatNumber(counts.get('NONE') ?? 0)}
            </Badge>
          </p>
          <CheckResultTable
            items={results.map((row) =>
              checkItemFromPreview(row, preview.definition),
            )}
          />
        </>
      )}
    </div>
  );
}
