import { useEffect, useState } from 'react';

import {
  chooseWorkbook,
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
import { GROUP_TESTS, pickTarget, targetOf, usableGroups } from '../lib/criteriaSet';
import {
  ACTIONS,
  MAX_CONDITIONS,
  MAX_CRITERIA,
  MAX_RULES,
  MAX_TARGETS,
  conditionalProblems,
  emptyConditionalDraft,
  fromConditionalDefinition,
  isConditional,
  newConditionItem,
  newCriterionItem,
  newRuleItem,
  newTargetItem,
  ruleNeedsQuantifier,
  toConditionalDefinition,
} from '../lib/conditionalDraft';
import type {
  ConditionItem,
  ConditionalDraft,
  CriterionItem,
  RuleItem,
  TargetItem,
} from '../lib/conditionalDraft';
import { scenarioTables } from '../lib/conditionalRules';
import type { ScenarioResult } from '../lib/conditionalRules';
import { columnName } from '../lib/reconcileSet';
import { checkItemFromPreview } from '../lib/resultTable';
import { COLUMN_TYPES, keyFromLabel } from '../lib/sourceSchema';
import type {
  CheckInput,
  CheckPreview,
  ColumnGroupDefinition,
  ConditionalRule,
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
import { CheckResultTable } from './ResultTable';
import { CheckState } from './CheckState';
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
  { value: 'ERROR', label: 'Lỗi', tone: 'error' },
  { value: 'WARNING', label: 'Cảnh báo', tone: 'warn' },
  { value: 'INFO', label: 'Thông tin', tone: 'info' },
];

const QUANTIFIERS: { value: Quantifier; label: string }[] = [
  { value: 'ANY_LINE', label: 'ở ít nhất 1 dòng' },
  { value: 'ALL_LINES', label: 'ở mọi dòng' },
];

const RESULT_WORDS: Record<ScenarioResult, { label: string; tone: Tone }> = {
  PASS: { label: 'Đạt', tone: 'muted' },
  FAIL: { label: 'Không đạt', tone: 'error' },
  INSUFFICIENT_DATA: { label: 'Dừng, báo chỗ lỗi', tone: 'warn' },
};

/** CR-014 Q-1: what an older kind is called when it opens read-only. */
const LEGACY_KINDS: Record<string, string> = {
  EXPRESSION: 'Biểu thức',
  CLASSIFY: 'Phân loại',
  RULES: 'Theo luật',
  PREFIX_TABLE: 'Bảng tiền tố mã nhân viên',
  DECISION_TABLE: 'Theo bảng',
};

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
 * WF-125 (CR-014): configures a check step as "Nếu – thì" rules over named
 * criteria; a preview runs it on sample files without storing anything.
 * A set of an older kind opens read-only (Q-1): it still runs where pinned.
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
  const [draft, setDraft] = useState<ConditionalDraft>(() => emptyConditionalDraft());
  /** CR-014 Q-1: an older-kind version, shown read-only. */
  const [legacy, setLegacy] = useState<Saved | null>(null);
  const [keyTouched, setKeyTouched] = useState(false);
  const [existingKey, setExistingKey] = useState<string | null>(null);
  const [paths, setPaths] = useState<(string | null)[]>([null, null]);
  const [preview, setPreview] = useState<Previewed | null>(null);
  const [busy, setBusy] = useState<'preview' | 'saving' | null>(null);
  const [errors, setErrors] = useState<string[] | null>(null);
  const [options, setOptions] = useState<OpOption[]>([]);
  const onReconcile = source?.kind === 'RECONCILE';
  // The editor builds `source` on every render; reload only when it really changes.
  const sourceKey = JSON.stringify(source);

  const open = (saved: Saved | undefined, groupKey: string[]) => {
    if (saved && isConditional(saved.definition)) {
      setDraft(fromConditionalDefinition(saved.key, saved.definition));
      setLegacy(null);
    } else {
      setDraft({
        ...emptyConditionalDraft(groupKey),
        key: saved?.key ?? '',
        name: saved?.definition.name ?? '',
      });
      setLegacy(saved ?? null);
    }
    setKeyTouched(!!saved);
    setExistingKey(saved?.key ?? null);
  };

  useEffect(() => {
    const load = async () => {
      const [allSets, allSchemas, reconcileSets, catalog] = await Promise.all([
        listCriteriaSets(),
        listSourceSchemas(),
        source?.kind === 'RECONCILE' ? listReconcileSets() : Promise.resolve([]),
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
          setSchemas({ left: left.definition, right: right.definition, set: set.definition });
          found = await reconcileTableColumns(set.definition, left.definition);
        }
      }
      setColumns(found);
      open(
        allSets.find((s) => s.key === criteriaKey),
        groupKey,
      );
    };
    load().catch((cause) => setErrors(messageLines(cause)));
  }, [criteriaKey, sourceKey]);

  const cols = (draft.table === 'ORDER' && orderColumns) || columns || [];
  // WF-090: column groups of the file schema; a reconciliation table has none.
  const groups: ColumnGroupDefinition[] = (!onReconcile && schemas.file?.column_groups) || [];
  const problems =
    !legacy && columns && columns.length > 0 && options.length > 0
      ? conditionalProblems(draft, cols, groups, options)
      : [];
  const ready = cols.length > 0;

  const update = (patch: Partial<ConditionalDraft>) => {
    setDraft((current) => ({ ...current, ...patch }));
    setPreview(null);
  };

  const pick = (key: string) => {
    setErrors(null);
    setPreview(null);
    open(
      sets?.find((s) => s.key === key),
      schemas.file?.group_key ?? [],
    );
    if (!key) {
      setKeyTouched(false);
    }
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
      return schemas.left && schemas.right && schemas.set && paths[0] && paths[1]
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

  const definition = (): CriteriaSetDefinition =>
    legacy ? legacy.definition : toConditionalDefinition(draft, cols, groups);

  const runPreview = async () => {
    const chosen = input();
    if (!chosen) {
      return;
    }
    setBusy('preview');
    try {
      const ran = definition();
      const result = await previewCriteria(chosen, ran);
      // A table or a "Nếu – thì" set: results name the rules it compiles into.
      const shown: CriteriaSetDefinition = result.rules
        ? { ...ran, combination: { kind: 'RULES', rules: result.rules } }
        : ran;
      setPreview({ ...result, definition: shown });
      setErrors(null);
    } catch (cause) {
      setPreview(null);
      setErrors(messageLines(cause));
    } finally {
      setBusy(null);
    }
  };

  const save = async () => {
    setBusy('saving');
    try {
      const result = await saveCriteriaSet(draft.key.trim(), definition(), null);
      setExistingKey(result.key);
      setErrors(null);
      setSets((all) => [...(all ?? []).filter((s) => s.key !== result.key), result]);
      onSaved(result);
    } catch (cause) {
      setErrors(messageLines(cause));
    } finally {
      setBusy(null);
    }
  };

  /** Criterion ids in results (`c1`, `c1@any`) in words. */
  const nameOf = (id: string) => {
    const [base, quantifier] = id.split('@');
    const label = draft.criteria.find((c) => c.id === base)?.label || base;
    return quantifier === 'any'
      ? `${label} (ít nhất 1 dòng)`
      : quantifier === 'all'
        ? `${label} (mọi dòng)`
        : label;
  };

  const fileLabels = onReconcile
    ? [`Tệp mẫu ${schemas.left?.code ?? 'trái'}…`, `Tệp mẫu ${schemas.right?.code ?? 'phải'}…`]
    : [`Tệp mẫu ${schemas.file?.code ?? ''}…`];

  const footer = (
    <>
      <Button variant='secondary' onClick={onClose}>
        Hủy
      </Button>
      <span className='finding-sub dialog-foot-note'>
        {legacy
          ? 'Bộ dạng cũ chỉ xem; tạo bản mới theo cách mới để sửa.'
          : problems.length > 0
            ? problems.join(' ')
            : 'Mỗi lần lưu là một phiên bản mới.'}
      </span>
      <Button
        variant='primary'
        disabled={
          !!legacy ||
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

  // WF-135: the preview column of the dialog.
  const previewPart = sets && ready ? (
    <>
          <h4 className='reconcile-heading text-xl'>{legacy ? 'Xem trước' : '3. Xem trước'} trên tệp mẫu</h4>
          <div className='mapping-file-bar'>
            {fileLabels.map((label, index) => (
              <Button key={index} variant='secondary' onClick={() => choose(index)}>
                {paths[index] ? fileName(paths[index] ?? '') : label}
              </Button>
            ))}
            <Button
              variant='secondary'
              disabled={
                paths.slice(0, neededFiles).some((p) => !p) || problems.length > 0 || busy !== null
              }
              onClick={runPreview}
            >
              {busy === 'preview' ? 'Đang kiểm tra…' : 'Xem kết quả'}
            </Button>
            <span className='finding-sub'>Chỉ để xem, không lưu kết quả.</span>
          </div>

          {preview && <CheckPreviewTable preview={preview} nameOf={nameOf} />}
    </>
  ) : null;

  return (
    <DialogFrame
      embedded={embedded}
      eyebrow='Bộ tiêu chí kiểm tra'
      eyebrowClassName='text-xl'
      title={stepTitle}
      closeLabel='Đóng bộ tiêu chí'
      onClose={onClose}
      className='max-w-[1180px]'
      footer={footer}
      status={!legacy && ready && <CheckState problems={problems.length} />}
      preview={previewPart}
    >
      {!columns && !errors && <p className='muted'>Đang tải…</p>}

      {columns && !ready && (
        <div className='notice' role='status'>
          Nối bước này với <strong>một</strong> Tệp Excel đã khai báo cột, hoặc với một bước
          Đối soát đã có cấu hình, trước.
        </div>
      )}

      {sets && ready && (
        <>
          <p className='finding-sub'>
            {onReconcile
              ? `Đọc bảng đối soát ${schemas.set?.name ?? ''} (chỉ đọc, không sửa bảng).`
              : `Đọc tệp ${schemas.file?.name ?? ''} (${schemas.file?.code ?? ''}).`}
          </p>
          <div className='schema-grid'>
            <label className='audit-field'>
              <span className='aside-label text-sm text-navy'>Bộ tiêu chí</span>
              <Select value={existingKey ?? ''} onChange={(event) => pick(event.target.value)}>
                <option value=''>Tạo bộ tiêu chí mới</option>
                {sets.map((s) => (
                  <option key={s.key} value={s.key}>
                    {s.definition.name} · v{s.version}
                  </option>
                ))}
              </Select>
            </label>
            <label className='audit-field'>
              <span className='aside-label text-sm text-navy'>Tên bộ tiêu chí</span>
              <input
                type='text'
                value={draft.name}
                maxLength={80}
                disabled={!!legacy}
                placeholder='Ví dụ: SALE và giảm giá'
                onChange={(event) => {
                  const name = event.target.value;
                  update(keyTouched ? { name } : { name, key: keyFromLabel(name, new Set(), 64) });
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

          {legacy ? (
            <LegacySummary
              saved={legacy}
              onRewrite={() => {
                setLegacy(null);
                setPreview(null);
              }}
            />
          ) : (
            <>
              {!onReconcile && orderColumns && (
                <fieldset className='schema-modes reconcile-aggregation'>
                  <legend className='aside-label text-sm text-navy'>Bảng của tệp</legend>
                  {(
                    [
                      ['LINE', 'Bảng theo dòng hàng', 'Mỗi dòng của tệp một dòng.'],
                      ['ORDER', 'Bảng theo đơn', 'Mỗi mã một dòng, có các cột tính theo đơn.'],
                    ] as const
                  ).map(([option, label, hint]) => (
                    <label key={option} className='schema-mode'>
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
              {!onReconcile && (
                <div className='reconcile-key-row'>
                  <span className='aside-label'>Cột nhóm (để xét quy tắc theo nhóm)</span>
                  {cols
                    .filter((c) => c.type === 'TEXT' || c.type === 'CODE')
                    .map((c) => (
                      <label key={c.key} className='reconcile-check'>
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

              <h4 className='reconcile-heading text-xl'>1. Tiêu chí</h4>
              <p className='finding-sub'>
                Mỗi tiêu chí là một điều kiện đúng / sai trên một cột, có tên để dùng trong quy tắc.
              </p>
              {draft.criteria.map((c, index) => (
                <CriterionRow
                  key={c.id}
                  index={index}
                  criterion={c}
                  columns={cols}
                  groups={groups}
                  options={options}
                  onChange={(patch) =>
                    update({
                      criteria: draft.criteria.map((x, i) => (i === index ? { ...x, ...patch } : x)),
                    })
                  }
                  onRemove={() => update({ criteria: draft.criteria.filter((_, i) => i !== index) })}
                />
              ))}
              {draft.criteria.length < MAX_CRITERIA && (
                <Button
                  variant='secondary'
                  onClick={() => update({ criteria: [...draft.criteria, newCriterionItem(draft)] })}
                >
                  Thêm tiêu chí
                </Button>
              )}

              <h4 className='reconcile-heading text-xl'>2. Quy tắc</h4>
              <div className='finding-sub rule-help'>
                <p>
                  Mỗi quy tắc đọc như một câu: <strong>Nếu</strong> các điều kiện đều đúng{' '}
                  <strong>thì</strong> từng tiêu chí phía sau phải:
                </p>
                <ul>
                  <li>
                    <strong>Bắt buộc có</strong>: tiêu chí phải đúng. Sai thì báo phát hiện.
                  </li>
                  <li>
                    <strong>Cấm có</strong>: tiêu chí phải sai. Đúng thì báo phát hiện.
                  </li>
                  <li>
                    <strong>Tùy chọn</strong>: đúng hay sai đều đạt, không bao giờ báo.
                  </li>
                </ul>
                <p>
                  Điều kiện ở “Nếu” không đúng: quy tắc bỏ qua dòng đó (đạt), trừ khi bật{' '}
                  <strong>Ngược lại</strong>: khi đó Bắt buộc có đổi thành Cấm có và ngược lại.
                  Không có điều kiện “Nếu”: quy tắc áp dụng cho mọi dòng. Ô thiếu hoặc không đọc
                  được thì không kết luận đúng / sai: app dừng và chỉ ra từng ô cần sửa.
                </p>
                <p>
                  Ví dụ muốn báo khi hai bên lệch nhau: để trống “Nếu”, “Thì” chọn tiêu chí “trái =
                  phải” là <strong>Bắt buộc có</strong>.
                </p>
              </div>
              {draft.rules.map((rule, index) => (
                <RuleCard
                  key={rule.id}
                  rule={rule}
                  compiled={
                    toConditionalDefinition(draft, cols, groups).combination as {
                      rules: ConditionalRule[];
                    }
                  }
                  index={index}
                  draft={draft}
                  columns={cols}
                  groups={groups}
                  canGroup={!onReconcile && draft.groupKey.length > 0}
                  onChange={(patch) =>
                    update({
                      rules: draft.rules.map((r, i) => (i === index ? { ...r, ...patch } : r)),
                    })
                  }
                  onRemove={() => update({ rules: draft.rules.filter((_, i) => i !== index) })}
                />
              ))}
              {draft.rules.length < MAX_RULES && (
                <Button
                  variant='secondary'
                  disabled={draft.criteria.length === 0}
                  onClick={() => update({ rules: [...draft.rules, newRuleItem(draft)] })}
                >
                  Thêm quy tắc
                </Button>
              )}
            </>
          )}

        </>
      )}

      {errors && (
        <div className='notice notice-error' role='alert'>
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

function CriterionRow({
  index,
  criterion: c,
  columns,
  groups,
  options,
  onChange,
  onRemove,
}: {
  index: number;
  criterion: CriterionItem;
  columns: SchemaColumn[];
  groups: ColumnGroupDefinition[];
  options: OpOption[];
  onChange: (patch: Partial<CriterionItem>) => void;
  onRemove: () => void;
}) {
  const column = columns.find((col) => col.key === c.column);
  const name = c.label || `Tiêu chí ${index + 1}`;
  return (
    <div className='reconcile-comparison criteria-row' data-testid='criterion'>
      <label className='audit-field'>
        <span className='aside-label'>Tên tiêu chí</span>
        <input
          type='text'
          aria-label={`Tên tiêu chí ${index + 1}`}
          value={c.label}
          maxLength={80}
          placeholder='Ví dụ: Sản phẩm SALE'
          onChange={(event) => onChange({ label: event.target.value })}
        />
      </label>
      <label className='audit-field'>
        <span className='aside-label'>Cột</span>
        <Select
          aria-label={`Cột của ${name}`}
          className='min-w-56'
          value={targetOf(c)}
          onChange={(event) => onChange(pickTarget(event.target.value, c.op, columns, options))}
        >
          <option value=''>Chọn cột</option>
          {columns.map((col) => (
            <option key={col.key} value={col.key}>
              {columnName(col)} · {typeLabel(col.type)}
              {col.group_value ? ' · giá trị của nhóm' : ''}
            </option>
          ))}
          {usableGroups(groups, columns).map((g) => (
            <option key={g.name} value={targetOf({ column: '', group: g.name })}>
              Nhóm cột: {g.name} · {g.columns.length} cột
            </option>
          ))}
        </Select>
      </label>
      <CellEditor
        cell={c}
        // A column group takes "có giá trị" / "trống" only (WF-090).
        type={c.group ? 'TEXT' : column?.type}
        columns={columns}
        options={c.group ? options.filter((o) => GROUP_TESTS.some((t) => t.op === o.op)) : options}
        label={name}
        disabled={!column && !c.group}
        onChange={(cell) => onChange(cell)}
      />
      {c.op !== 'HAS_VALUE' && c.op !== 'IS_EMPTY' && (
        <label className='audit-field'>
          <span className='aside-label'>Ô trống</span>
          <Select
            aria-label={`Ô trống của ${name}`}
            value={c.onMissing}
            onChange={(event) => onChange({ onMissing: event.target.value as OnMissing })}
          >
            <option value='UNKNOWN'>không xác định (dừng, báo lỗi)</option>
            <option value='FALSE'>tính là sai</option>
            <option value='TRUE'>tính là đúng</option>
          </Select>
        </label>
      )}
      <button type='button' className='link-button' aria-label={`Xóa ${name}`} onClick={onRemove}>
        Xóa
      </button>
    </div>
  );
}

function RuleCard({
  rule,
  compiled,
  index,
  draft,
  columns,
  groups,
  canGroup,
  onChange,
  onRemove,
}: {
  rule: RuleItem;
  compiled: { rules: ConditionalRule[] };
  index: number;
  draft: ConditionalDraft;
  columns: SchemaColumn[];
  groups: ColumnGroupDefinition[];
  canGroup: boolean;
  onChange: (patch: Partial<RuleItem>) => void;
  onRemove: () => void;
}) {
  const title = rule.name || `Quy tắc ${index + 1}`;
  const byId = (id: string) => draft.criteria.find((c) => c.id === id);
  const labelOf = (id: string) => byId(id)?.label || id;
  const quantified = (id: string) => ruleNeedsQuantifier(rule, byId(id), columns, groups);
  const criterionPicker = (value: string, label: string, set: (id: string) => void) => (
    <Select aria-label={label} value={value} onChange={(event) => set(event.target.value)}>
      <option value=''>Chọn tiêu chí</option>
      {draft.criteria.map((c, i) => (
        <option key={c.id} value={c.id}>
          {c.label || `Tiêu chí ${i + 1}`}
        </option>
      ))}
    </Select>
  );
  const quantifierPicker = (value: Quantifier, label: string, set: (q: Quantifier) => void) => (
    <Select aria-label={label} value={value} onChange={(event) => set(event.target.value as Quantifier)}>
      {QUANTIFIERS.map((q) => (
        <option key={q.value} value={q.value}>
          {q.label}
        </option>
      ))}
    </Select>
  );
  const setCondition = (i: number, patch: Partial<ConditionItem>) =>
    onChange({ when: rule.when.map((c, j) => (j === i ? { ...c, ...patch } : c)) });
  const setTarget = (i: number, patch: Partial<TargetItem>) =>
    onChange({ then: rule.then.map((t, j) => (j === i ? { ...t, ...patch } : t)) });

  return (
    <section
      className='reconcile-comparison flex-col items-stretch gap-3 rounded-md border border-line p-3'
      data-testid='rule'
      aria-label={title}
    >
      <div className='flex flex-wrap items-end gap-3'>
        <label className='audit-field grow'>
          <span className='aside-label'>Tên quy tắc</span>
          <input
            type='text'
            aria-label={`Tên quy tắc ${index + 1}`}
            value={rule.name}
            maxLength={80}
            placeholder='Ví dụ: SALE không giảm giá sản phẩm'
            onChange={(event) => onChange({ name: event.target.value })}
          />
        </label>
        <label className='audit-field'>
          <span className='aside-label'>Xét theo</span>
          <Select
            aria-label={`Xét theo của ${title}`}
            value={rule.scope}
            onChange={(event) => onChange({ scope: event.target.value as RuleItem['scope'] })}
          >
            <option value='ROW'>Từng dòng</option>
            {(canGroup || rule.scope === 'GROUP') && <option value='GROUP'>Từng nhóm</option>}
          </Select>
        </label>
        <label className='audit-field'>
          <span className='aside-label'>Mức độ khi không đạt</span>
          <Select
            aria-label={`Mức độ của ${title}`}
            value={rule.severity}
            onChange={(event) => onChange({ severity: event.target.value as Severity | '' })}
          >
            <option value=''>Chọn mức độ</option>
            {SEVERITY.map((s) => (
              <option key={s.value} value={s.value}>
                {s.label}
              </option>
            ))}
          </Select>
        </label>
        <button type='button' className='link-button' aria-label={`Bỏ ${title}`} onClick={onRemove}>
          Bỏ quy tắc
        </button>
      </div>

      <div className='flex flex-col gap-2'>
        <strong>Nếu</strong>
        {rule.when.length === 0 && <span className='finding-sub'>Luôn luôn (không điều kiện)</span>}
        {rule.when.map((c, i) => (
          <div key={i} className='flex flex-wrap items-center gap-2' data-testid='condition'>
            {i > 0 && <span className='finding-sub'>VÀ</span>}
            {criterionPicker(c.criterion, `Điều kiện ${i + 1} của ${title}`, (criterion) =>
              setCondition(i, { criterion }),
            )}
            <Select
              aria-label={`Đúng hay không của điều kiện ${i + 1} · ${title}`}
              value={c.holds ? 'yes' : 'no'}
              onChange={(event) => setCondition(i, { holds: event.target.value === 'yes' })}
            >
              <option value='yes'>đúng</option>
              <option value='no'>không đúng</option>
            </Select>
            {quantified(c.criterion) &&
              quantifierPicker(c.quantifier, `Dòng của điều kiện ${i + 1} · ${title}`, (quantifier) =>
                setCondition(i, { quantifier }),
              )}
            <button
              type='button'
              className='link-button'
              aria-label={`Bỏ điều kiện ${i + 1} của ${title}`}
              onClick={() => {
                const when = rule.when.filter((_, j) => j !== i);
                onChange({ when, otherwise: when.length > 0 && rule.otherwise });
              }}
            >
              Bỏ
            </button>
          </div>
        ))}
        {rule.when.length < MAX_CONDITIONS && (
          <Button
            variant='secondary'
            className='self-start'
            onClick={() => onChange({ when: [...rule.when, newConditionItem(draft)] })}
          >
            Thêm điều kiện
          </Button>
        )}
      </div>

      <div className='flex flex-col gap-2'>
        <strong>Thì</strong>
        {rule.then.map((t, i) => (
          <div key={i} className='flex flex-wrap items-center gap-2' data-testid='target'>
            {criterionPicker(t.criterion, `Tiêu chí tiếp theo ${i + 1} của ${title}`, (criterion) =>
              setTarget(i, { criterion }),
            )}
            <Select
              aria-label={`Hành động ${i + 1} của ${title}`}
              value={t.action}
              onChange={(event) => setTarget(i, { action: event.target.value as TargetItem['action'] })}
            >
              {ACTIONS.map((a) => (
                <option key={a.value} value={a.value}>
                  {a.label} — {a.hint}
                </option>
              ))}
            </Select>
            {quantified(t.criterion) &&
              quantifierPicker(t.quantifier, `Dòng của tiêu chí tiếp theo ${i + 1} · ${title}`, (quantifier) =>
                setTarget(i, { quantifier }),
              )}
            {t.action !== 'OPTIONAL' && (
              <input
                type='text'
                className='grow'
                aria-label={`Câu báo ${i + 1} của ${title}`}
                value={t.message}
                maxLength={300}
                placeholder='Câu báo khi không đạt (trung tính)'
                onChange={(event) => setTarget(i, { message: event.target.value })}
              />
            )}
            {t.action !== 'OPTIONAL' && rule.otherwise && (
              <input
                type='text'
                className='grow'
                aria-label={`Câu báo ngược lại ${i + 1} của ${title}`}
                value={t.otherwiseMessage}
                maxLength={300}
                placeholder='Câu báo khi ngược lại'
                onChange={(event) => setTarget(i, { otherwiseMessage: event.target.value })}
              />
            )}
            {rule.then.length > 1 && (
              <button
                type='button'
                className='link-button'
                aria-label={`Bỏ tiêu chí tiếp theo ${i + 1} của ${title}`}
                onClick={() => onChange({ then: rule.then.filter((_, j) => j !== i) })}
              >
                Bỏ
              </button>
            )}
          </div>
        ))}
        {rule.then.length < MAX_TARGETS && (
          <Button
            variant='secondary'
            className='self-start'
            onClick={() => onChange({ then: [...rule.then, newTargetItem(draft)] })}
          >
            Thêm tiêu chí tiếp theo
          </Button>
        )}
      </div>

      <label className='reconcile-check'>
        <input
          type='checkbox'
          checked={rule.otherwise}
          disabled={rule.when.length === 0}
          onChange={(event) => onChange({ otherwise: event.target.checked })}
        />
        Ngược lại: khi “Nếu” không đúng thì đổi Bắt buộc có ↔ Cấm có (Tùy chọn giữ nguyên)
      </label>

      <ScenarioTables rule={compiled.rules[index]} labelOf={labelOf} />
    </section>
  );
}

/** WF-126: every Đúng / Sai case of a rule, one table per next criterion. */
function ScenarioTables({
  rule,
  labelOf,
}: {
  rule: ConditionalRule | undefined;
  labelOf: (id: string) => string;
}) {
  if (!rule || rule.then.some((t) => !t.criterion) || rule.when.some((c) => !c.criterion)) {
    return null;
  }
  return (
    <details>
      <summary className='cursor-pointer text-sm'>Bảng tình huống</summary>
      <div className='mt-2 flex flex-col gap-3'>
        {scenarioTables(rule).map((table, t) => (
          <table key={t} className='text-sm' aria-label={`Bảng tình huống: ${labelOf(table.target.criterion)}`}>
            <caption className='text-left'>
              {labelOf(table.target.criterion)} ·{' '}
              {ACTIONS.find((a) => a.value === table.target.action)?.label}
            </caption>
            <thead>
              <tr>
                {table.columns.map((c) => (
                  <th key={c.criterion} className='pr-3 text-left'>
                    {labelOf(c.criterion)}
                  </th>
                ))}
                <th className='pr-3 text-left'>Kết quả</th>
              </tr>
            </thead>
            <tbody>
              {table.rows.map((row, r) => (
                <tr key={r}>
                  {row.values.map((v, i) => (
                    <td key={i} className='pr-3'>
                      {v === 'TRUE' ? 'Đúng' : 'Sai'}
                    </td>
                  ))}
                  <td className='pr-3'>
                    <Badge tone={RESULT_WORDS[row.result].tone}>{RESULT_WORDS[row.result].label}</Badge>
                    {row.message && <span className='finding-sub'> {row.message}</span>}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        ))}
      </div>
    </details>
  );
}

/** CR-014 Q-1: an older-kind set in words; it still runs where it is pinned. */
function LegacySummary({ saved, onRewrite }: { saved: Saved; onRewrite: () => void }) {
  const d = saved.definition;
  const c = d.combination;
  const lines =
    c.kind === 'RULES'
      ? c.rules.map((r) => `${r.name}: ${r.message}`)
      : c.kind === 'DECISION_TABLE'
        ? c.rows.map((r) => `${r.name}: ${r.message}`)
        : c.kind === 'PREFIX_TABLE'
          ? c.rows.map((r) => `Mã bắt đầu ${r.prefix}: ${r.non_zero} khác 0, ${r.zero} bằng 0`)
          : d.criteria.map((x) => `${x.id}: ${x.group ?? x.column} · ${x.test.op}`);
  return (
    <div className='notice' role='status' data-testid='legacy-set'>
      <span className='notice-kicker'>
        Bộ dạng cũ ({LEGACY_KINDS[c.kind] ?? c.kind}) · v{saved.version} — chỉ xem
      </span>
      <p className='finding-sub'>
        Vẫn chạy được trong các quy trình đã ghim phiên bản này. Muốn sửa thì tạo bản mới theo cách
        “Nếu – thì” (giữ tên và mã lưu, bắt đầu từ trống).
      </p>
      <ul className='mapping-errors'>
        {lines.map((line, i) => (
          <li key={i}>{line}</li>
        ))}
      </ul>
      <Button variant='secondary' onClick={onRewrite}>
        Tạo bản mới theo cách mới
      </Button>
    </div>
  );
}

function CheckPreviewTable({
  preview,
  nameOf,
}: {
  preview: Previewed;
  nameOf: (id: string) => string;
}) {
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
        {preview.sides.map((s) => `${s.fileName} · ${formatNumber(s.records)} dòng`).join(' · ')} · Quy
        tắc do bạn tạo
      </p>
      <TableIssues issues={issues} />
      {!results ? (
        <p className='notice notice-error'>Tệp mẫu có lỗi chặn nên chưa kiểm tra được.</p>
      ) : (
        <>
          <p className='reconcile-counts'>
            {SEVERITY.map((s) => (
              <Badge key={s.value} tone={s.tone}>
                {s.label}: {formatNumber(counts.get(s.value) ?? 0)}
              </Badge>
            ))}
            <Badge tone='muted'>Không báo: {formatNumber(counts.get('NONE') ?? 0)}</Badge>
          </p>
          <CheckResultTable
            items={results.map((row) => checkItemFromPreview(row, preview.definition, nameOf))}
          />
        </>
      )}
    </div>
  );
}
