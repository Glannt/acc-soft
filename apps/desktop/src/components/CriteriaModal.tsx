import { useEffect, useId, useState } from 'react';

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
import { pickTarget } from '../lib/criteriaSet';
import { columnsAfter, previewGroup } from '../lib/tableFilter';
import type { Definition } from '../lib/workflowEditor';
import {
  ACTIONS,
  MAX_CONDITIONS,
  MAX_CRITERIA,
  MAX_RULES,
  MAX_TARGETS,
  conditionalProblems,
  criterionSummary,
  moveItem,
  ruleSummary,
  emptyConditionalDraft,
  fromConditionalDefinition,
  isConditional,
  newConditionItem,
  newCriterionItem,
  newRuleItem,
  newTargetItem,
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
import { checkItemFromPreview, codeChoices } from '../lib/resultTable';
import { COLUMN_TYPES, keyFromLabel } from '../lib/sourceSchema';
import type {
  CheckInput,
  CheckPreview,
  ConditionalRule,
  CriteriaSetDefinition,
  DefinitionVersion,
  OnMissing,
  ReconcileSetDefinition,
  SchemaColumn,
  Severity,
  SourceSchemaDefinition,
} from '../types';
import { Badge } from './Badge';
import { Button } from './ui/button';
import { Dialog, DialogTitle } from "./ui/dialog";
import { ModalBody, ModalCloseButton, ModalContent, ModalFooter, DialogFrame, ModalHeader } from "./Modal";
import { SortableCards } from './SortableCards';
import { Select } from './Select';
import { CellEditor } from './CellEditor';
import { CheckResultTable } from './ResultTable';
import { CheckState } from './CheckState';
import { useLicense } from '../lib/useLicense';
import { TableIssues } from './TableIssues';
import { Input } from "./ui/input";
import { Checkbox } from './ui/checkbox';
import { Field, FieldGroup, FieldLabel } from './ui/field';
import { Alert, AlertDescription, AlertTitle } from './ui/alert';

type Saved = DefinitionVersion<CriteriaSetDefinition>;

type Steps = Definition['nodes'];

/**
 * What the check step reads, from the canvas connections; `steps` are the
 * "Lọc bảng" / "Gom nhóm" steps between a file and its reader (CR-027).
 */
export type CheckSource =
  | { kind: 'FILE'; schemaKey: string; steps?: Steps }
  | {
      kind: 'RECONCILE';
      setKey: string;
      leftSchemaKey: string;
      rightSchemaKey: string;
      leftSteps?: Steps;
      rightSteps?: Steps;
    };

const SEVERITY: { value: Severity; label: string; tone: Tone }[] = [
  { value: 'ERROR', label: 'Lỗi', tone: 'error' },
  { value: 'WARNING', label: 'Cảnh báo', tone: 'warn' },
  { value: 'INFO', label: 'Thông tin', tone: 'info' },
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
  const { can } = useLicense();
  const fieldId = useId();
  const [sets, setSets] = useState<Saved[] | null>(null);
  const [columns, setColumns] = useState<SchemaColumn[] | null>(null);
  const [schemas, setSchemas] = useState<{
    file?: SourceSchemaDefinition;
    left?: SourceSchemaDefinition;
    right?: SourceSchemaDefinition;
    set?: ReconcileSetDefinition;
  }>({});
  const [draft, setDraft] = useState<ConditionalDraft>(() =>
    emptyConditionalDraft(),
  );
  /** CR-014 Q-1: an older-kind version, shown read-only. */
  const [legacy, setLegacy] = useState<Saved | null>(null);
  const [keyTouched, setKeyTouched] = useState(false);
  const [existingKey, setExistingKey] = useState<string | null>(null);
  const [paths, setPaths] = useState<(string | null)[]>([null, null]);
  const [preview, setPreview] = useState<Previewed | null>(null);
  const [busy, setBusy] = useState<'preview' | 'saving' | null>(null);
  const [errors, setErrors] = useState<string[] | null>(null);
  const [options, setOptions] = useState<OpOption[]>([]);
  /** CR-023 §3.4: the criterion or rule open in its own dialog, on a copy. */
  const [criterion, setCriterion] = useState<{
    index: number | null;
    item: CriterionItem;
  } | null>(null);
  const [rule, setRule] = useState<{
    index: number | null;
    item: RuleItem;
  } | null>(null);
  const onReconcile = source?.kind === 'RECONCILE';
  // The editor builds `source` on every render; reload only when it really changes.
  const sourceKey = JSON.stringify(source);

  const open = (saved: Saved | undefined) => {
    if (saved && isConditional(saved.definition)) {
      setDraft(fromConditionalDefinition(saved.key, saved.definition));
      setLegacy(null);
    } else {
      setDraft({
        ...emptyConditionalDraft(),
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
        source?.kind === 'RECONCILE'
          ? listReconcileSets()
          : Promise.resolve([]),
        listOperators(),
      ]);
      setSets(allSets);
      setOptions(opOptions(catalog));
      const schema = (key: string) => allSchemas.find((s) => s.key === key);
      let found: SchemaColumn[] = [];
      if (source?.kind === 'FILE') {
        const file = schema(source.schemaKey);
        if (file) {
          setSchemas({ file: file.definition });
          found = columnsAfter(
            file.columns ?? file.definition.columns,
            source.steps ?? [],
          );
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
          found = await reconcileTableColumns(
            set.definition,
            left.definition,
            previewGroup(source.leftSteps ?? []),
          );
        }
      }
      setColumns(found);
      open(allSets.find((s) => s.key === criteriaKey));
    };
    load().catch((cause) => setErrors(messageLines(cause)));
  }, [criteriaKey, sourceKey]);

  const cols = columns ?? [];
  const problems =
    !legacy && columns && columns.length > 0 && options.length > 0
      ? conditionalProblems(draft, cols, options)
      : [];
  const ready = cols.length > 0;

  const update = (patch: Partial<ConditionalDraft>) => {
    setDraft((current) => ({ ...current, ...patch }));
    setPreview(null);
  };

  const pick = (key: string) => {
    setErrors(null);
    setPreview(null);
    open(sets?.find((s) => s.key === key));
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
      return schemas.left &&
        schemas.right &&
        schemas.set &&
        paths[0] &&
        paths[1]
        ? {
            kind: 'RECONCILE',
            left: {
              path: paths[0],
              schema: schemas.left,
              group: previewGroup(source?.leftSteps ?? []),
            },
            right: {
              path: paths[1],
              schema: schemas.right,
              group: previewGroup(source?.rightSteps ?? []),
            },
            set: schemas.set,
          }
        : null;
    }
    return schemas.file && paths[0]
      ? {
          kind: 'FILE',
          source: {
            path: paths[0],
            schema: schemas.file,
            group: previewGroup(
              source?.kind === 'FILE' ? (source.steps ?? []) : [],
            ),
          },
        }
      : null;
  };

  const definition = (): CriteriaSetDefinition =>
    legacy ? legacy.definition : toConditionalDefinition(draft);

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
      const result = await saveCriteriaSet(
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

  /** Criterion ids in results in words. */
  const nameOf = (id: string) =>
    draft.criteria.find((c) => c.id === id)?.label || id;

  const fileLabels = onReconcile
    ? [
        `Tệp mẫu ${schemas.left?.code ?? 'trái'}…`,
        `Tệp mẫu ${schemas.right?.code ?? 'phải'}…`,
      ]
    : [`Tệp mẫu ${schemas.file?.code ?? ''}…`];

  const footer = (
    <>
      <Button
        variant="outline"
        onClick={onClose}
      >
        Hủy
      </Button>
      <span className='finding-sub dialog-foot-note'>
        {legacy
          ? 'Bộ dạng cũ chỉ xem; tạo bản mới theo cách mới để sửa.'
          : problems.length > 0
            ? problems.join(' ')
            : 'Lưu sẽ ghi đè cấu hình này, không tạo phiên bản.'}
      </span>
      <Button
        variant="default"
        disabled={
          !can('config.criteria.edit') ||
          !!legacy ||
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
    sets && ready ? (
      <>
        <h4 className='reconcile-heading text-xl'>
          {legacy ? 'Xem trước' : '3. Xem trước'} trên tệp mẫu
        </h4>
        <div className='mapping-file-bar'>
          {fileLabels.map((label, index) => (
            <Button
              key={index}
              variant="outline"
              onClick={() => choose(index)}
            >
              {paths[index] ? fileName(paths[index] ?? '') : label}
            </Button>
          ))}
          <Button
            variant="outline"
            disabled={
              paths.slice(0, neededFiles).some((p) => !p) ||
              problems.length > 0 ||
              busy !== null
            }
            onClick={runPreview}
          >
            {busy === 'preview' ? 'Đang kiểm tra…' : 'Xem kết quả'}
          </Button>
          <span className='finding-sub'>Chỉ để xem, không lưu kết quả.</span>
        </div>

        {preview && (
          <CheckPreviewTable
            preview={preview}
            nameOf={nameOf}
          />
        )}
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
        <Alert
          className='mt-4'
          role='status'
        >
          <AlertDescription>
            <p>
              Nối bước này với <strong>một</strong> Tệp Excel đã khai báo cột,
              hoặc với một bước Đối soát đã có cấu hình, trước.
            </p>
          </AlertDescription>
        </Alert>
      )}

      {sets && ready && (
        <>
          <p className='finding-sub'>
            {onReconcile
              ? `Đọc bảng đối soát ${schemas.set?.name ?? ''} (chỉ đọc, không sửa bảng).`
              : `Đọc tệp ${schemas.file?.name ?? ''} (${schemas.file?.code ?? ''}).`}
          </p>
          <FieldGroup className='grid grid-cols-[2fr_1fr_1fr] gap-3'>
            <Field>
              <FieldLabel htmlFor={`${fieldId}-set`}>Bộ tiêu chí</FieldLabel>
              <Select
                id={`${fieldId}-set`}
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
            </Field>
            <Field data-disabled={legacy ? true : undefined}>
              <FieldLabel htmlFor={`${fieldId}-name`}>Tên bộ tiêu chí</FieldLabel>
              <Input
                id={`${fieldId}-name`}
                type='text'
                value={draft.name}
                maxLength={80}
                disabled={!!legacy}
                placeholder='Ví dụ: SALE và giảm giá'
                onChange={(event) => {
                  const name = event.target.value;
                  update(
                    keyTouched
                      ? { name }
                      : { name, key: keyFromLabel(name, new Set(), 64) },
                  );
                }}
              />
            </Field>
            <Field data-disabled={existingKey !== null ? true : undefined}>
              <FieldLabel htmlFor={`${fieldId}-key`}>Mã lưu</FieldLabel>
              <Input
                id={`${fieldId}-key`}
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
            </Field>
          </FieldGroup>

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
              {!onReconcile && (
                <p className='finding-sub'>
                  Mỗi dòng của bảng vào được xét riêng. Muốn xét theo đơn (ví
                  dụ tổng tiền hàng của đơn = cộng tiền các dòng), thêm bước{' '}
                  <strong>Gom nhóm</strong> giữa tệp và bước này.
                </p>
              )}

              <h4 className='reconcile-heading text-xl'>Tiêu chí và quy tắc</h4>
              <div className='finding-sub'>
                Làm hai bước.{' '}
                <div>
                  <strong>1. Tiêu chí:</strong>
                </div>
                - Các câu hỏi đúng / sai trên từng dòng, ví dụ “Người bán có chữ
                ONLINE”, “Cần trả khách = − Đã trả khách”.{' '}
                <div>
                  <strong>2. Quy tắc:</strong>
                </div>
                ghép các tiêu chí thành một câu kiểm tra; dòng nào không thỏa
                quy tắc thì app báo để người xem kiểm tra lại.
              </div>
              <details className='finding-sub rule-help'>
                <summary>Cách đọc một quy tắc</summary>
                <p>
                  Quy tắc đọc như câu: <strong>Nếu</strong> [tiêu chí] đúng{' '}
                  <strong>thì</strong> [tiêu chí] phải đúng (hoặc phải sai);{' '}
                  <strong>ngược lại thì</strong> [tiêu chí] phải đúng (hoặc phải
                  sai).
                </p>
                <ul>
                  <li>
                    <strong>phải đúng</strong>: tiêu chí sai thì báo.
                  </li>
                  <li>
                    <strong>phải sai</strong>: tiêu chí đúng thì báo.
                  </li>
                  <li>
                    Bỏ trống “Nếu”: quy tắc áp dụng cho mọi dòng. Bỏ trống
                    “ngược lại thì”: dòng không thỏa “Nếu” được bỏ qua.
                  </li>
                  <li>
                    Ô trống hoặc không đọc được: app không tự đoán đúng / sai mà
                    dừng và chỉ ra ô cần xem (trừ khi tiêu chí chọn “Ô trống
                    tính là đúng / sai”).
                  </li>
                </ul>
                <p>
                  Ví dụ: <strong>Nếu</strong> Người bán có chữ ONLINE{' '}
                  <strong>thì</strong> “Đã trả khách = 0” phải đúng;{' '}
                  <strong>ngược lại thì</strong> “Cần trả khách = − Đã trả
                  khách” phải đúng.
                </p>
              </details>
              <h4 className='reconcile-heading text-lg'>1. Tiêu chí</h4>
              <p className='finding-sub'>
                Mỗi tiêu chí là một câu hỏi đúng / sai trên một cột của tệp. Chỉ
                dùng trong bộ này; thứ tự không ảnh hưởng kết quả.
              </p>
              {draft.criteria.length === 0 ? (
                <p className='finding-sub'>Chưa có tiêu chí.</p>
              ) : (
                <ul
                  className='m-0 flex list-none flex-col gap-2 p-0'
                  aria-label='Tiêu chí'
                >
                  {draft.criteria.map((c, index) => {
                    const name = c.label || `Tiêu chí ${index + 1}`;
                    return (
                      <li
                        key={c.id}
                        data-testid='criterion-card'
                        className='rounded-md border bg-white'
                      >
                        <button
                          type='button'
                          aria-label={`Mở ${name}`}
                          className='flex w-full flex-col px-3 py-2 text-left'
                          onClick={() => setCriterion({ index, item: c })}
                        >
                          <strong>{name}</strong>
                          <span className='muted text-sm'>
                            {criterionSummary(c, cols, options, (key) =>
                              schemas.left && schemas.right
                                ? codeChoices(key, schemas.left.code, schemas.right.code)
                                : null,
                            )}
                          </span>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              )}
              {draft.criteria.length < MAX_CRITERIA && (
                <Button
                  variant="outline"
                  className='mt-2 self-start'
                  onClick={() =>
                    setCriterion({ index: null, item: newCriterionItem(draft) })
                  }
                >
                  Thêm tiêu chí
                </Button>
              )}

              <h4 className='reconcile-heading text-lg'>2. Quy tắc</h4>
              <p className='finding-sub'>
                Mỗi quy tắc là một câu Nếu – thì – ngược lại thì, dùng các tiêu
                chí ở trên. Quy tắc trên được xét trước: kéo tay nắm ⠿ hoặc bấm
                ↑ / ↓ để đổi thứ tự.
              </p>
              {draft.rules.length === 0 ? (
                <p className='finding-sub'>
                  Chưa có quy tắc. Không có quy tắc thì bộ không báo gì.
                </p>
              ) : (
                <SortableCards
                  label='Quy tắc'
                  items={draft.rules.map((r, i) => {
                    const severity = SEVERITY.find(
                      (s) => s.value === r.severity,
                    );
                    const ruleName = r.name || `Quy tắc ${i + 1}`;
                    return {
                      id: r.id,
                      name: ruleName,
                      body: (
                        <span className='flex flex-col'>
                          <span className='flex flex-wrap items-center gap-2'>
                            <strong>{ruleName}</strong>
                            {severity ? (
                              <Badge tone={severity.tone}>
                                {severity.label}
                              </Badge>
                            ) : (
                              <Badge tone='warn'>Chưa chọn mức độ</Badge>
                            )}
                          </span>
                          <span className='muted text-sm'>
                            {ruleSummary(r, draft.criteria)}
                          </span>
                        </span>
                      ),
                    };
                  })}
                  onMove={(from, to) =>
                    update({ rules: moveItem(draft.rules, from, to) })
                  }
                  onOpen={(index) =>
                    setRule({ index, item: draft.rules[index] })
                  }
                />
              )}
              {draft.rules.length < MAX_RULES && (
                <Button
                  variant="outline"
                  className='mt-2 self-start'
                  disabled={draft.criteria.length === 0}
                  title={
                    draft.criteria.length === 0
                      ? 'Thêm tiêu chí trước'
                      : undefined
                  }
                  onClick={() =>
                    setRule({ index: null, item: newRuleItem(draft) })
                  }
                >
                  Thêm quy tắc
                </Button>
              )}
            </>
          )}
        </>
      )}

      {criterion && (
        <CriterionDialog
          criterion={criterion}
          count={draft.criteria.length}
          columns={cols}
          options={options}
          sides={
            schemas.left && schemas.right
              ? { left: schemas.left.code, right: schemas.right.code }
              : null
          }
          onChange={(item) => setCriterion({ ...criterion, item })}
          onClose={() => setCriterion(null)}
          onDone={() => {
            update({
              criteria:
                criterion.index === null
                  ? [...draft.criteria, criterion.item]
                  : draft.criteria.map((c, i) =>
                      i === criterion.index ? criterion.item : c,
                    ),
            });
            setCriterion(null);
          }}
          onRemove={() => {
            update({
              criteria: draft.criteria.filter((_, i) => i !== criterion.index),
            });
            setCriterion(null);
          }}
        />
      )}

      {rule && (
        <RuleDialog
          rule={rule}
          whole={{
            ...draft,
            rules:
              rule.index === null
                ? [...draft.rules, rule.item]
                : draft.rules.map((r, i) => (i === rule.index ? rule.item : r)),
          }}
          onChange={(item) => setRule({ ...rule, item })}
          onClose={() => setRule(null)}
          onDone={() => {
            update({
              rules:
                rule.index === null
                  ? [...draft.rules, rule.item]
                  : draft.rules.map((r, i) =>
                      i === rule.index ? rule.item : r,
                    ),
            });
            setRule(null);
          }}
          onRemove={() => {
            update({ rules: draft.rules.filter((_, i) => i !== rule.index) });
            setRule(null);
          }}
        />
      )}

      {errors && (
        <Alert
          className='mt-4' variant='destructive'
          role='alert'
        >
          <AlertTitle>Chưa làm được</AlertTitle>
          <AlertDescription>
            <ul className='mapping-errors'>
              {errors.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
          </AlertDescription>
        </Alert>
      )}
    </DialogFrame>
  );
}

function CriterionRow({
  index,
  criterion: c,
  columns,
  options,
  sides,
  onChange,
}: {
  index: number;
  criterion: CriterionItem;
  columns: SchemaColumn[];
  options: OpOption[];
  /** The two files' codes when the input is a reconciliation table; null for a file. */
  sides: { left: string; right: string } | null;
  onChange: (patch: Partial<CriterionItem>) => void;
}) {
  const column = columns.find((col) => col.key === c.column);
  const choicesOf = (key: string) => (sides ? codeChoices(key, sides.left, sides.right) : null);
  const name = c.label || `Tiêu chí ${index + 1}`;
  const id = useId();
  return (
    <div
      className='reconcile-comparison criteria-row'
      data-testid='criterion'
    >
      <Field>
        <FieldLabel htmlFor={`${id}-label`}>Tên tiêu chí</FieldLabel>
        <Input
          id={`${id}-label`}
          type='text'
          aria-label={`Tên tiêu chí ${index + 1}`}
          value={c.label}
          maxLength={80}
          placeholder='Ví dụ: Sản phẩm SALE'
          onChange={(event) => onChange({ label: event.target.value })}
        />
      </Field>
      <CellEditor
        cell={c}
        type={column?.type}
        columns={columns}
        options={options}
        label={name}
        left={
          <Select
            aria-label={`Cột của ${name}`}
            value={c.column}
            onChange={(event) =>
              onChange(pickTarget(event.target.value, c.op, columns, options))
            }
          >
            <option value=''>Chọn cột</option>
            {columns.map((col) => (
              <option
                key={col.key}
                value={col.key}
              >
                {columnName(col)} ·{' '}
                {choicesOf(col.key) ? 'chọn trong danh sách' : typeLabel(col.type)}
              </option>
            ))}
          </Select>
        }
        disabled={!column}
        choices={choicesOf(c.column)}
        onChange={(cell) => onChange(cell)}
      />
      {c.op !== 'HAS_VALUE' && c.op !== 'IS_EMPTY' && (
        <Field>
          <FieldLabel htmlFor={`${id}-missing`}>Ô trống</FieldLabel>
          <Select
            id={`${id}-missing`}
            aria-label={`Ô trống của ${name}`}
            value={c.onMissing}
            onChange={(event) =>
              onChange({ onMissing: event.target.value as OnMissing })
            }
          >
            <option value='UNKNOWN'>không xác định (dừng, báo lỗi)</option>
            <option value='FALSE'>tính là sai</option>
            <option value='TRUE'>tính là đúng</option>
          </Select>
        </Field>
      )}
    </div>
  );
}

function RuleCard({
  rule,
  compiled,
  index,
  draft,
  onChange,
}: {
  rule: RuleItem;
  compiled: { rules: ConditionalRule[] };
  index: number;
  draft: ConditionalDraft;
  onChange: (patch: Partial<RuleItem>) => void;
}) {
  const title = rule.name || `Quy tắc ${index + 1}`;
  const id = useId();
  const byId = (id: string) => draft.criteria.find((c) => c.id === id);
  const labelOf = (id: string) => byId(id)?.label || id;
  const criterionPicker = (
    value: string,
    label: string,
    set: (id: string) => void,
  ) => (
    <Select
      aria-label={label}
      value={value}
      onChange={(event) => set(event.target.value)}
    >
      <option value=''>Chọn tiêu chí</option>
      {draft.criteria.map((c, i) => (
        <option
          key={c.id}
          value={c.id}
        >
          {c.label || `Tiêu chí ${i + 1}`}
        </option>
      ))}
    </Select>
  );

  const setCondition = (i: number, patch: Partial<ConditionItem>) =>
    onChange({
      when: rule.when.map((c, j) => (j === i ? { ...c, ...patch } : c)),
    });
  // CR-024: "Thì" and "Ngược lại thì", each with its own criteria, each "phải đúng" or "phải sai".
  const branch = (key: 'then' | 'elseThen') => {
    const targets = rule[key];
    const isElse = key === 'elseThen';
    const name = (what: string, i: number) =>
      isElse
        ? `${what} ngược lại thì ${i + 1} của ${title}`
        : `${what} ${i + 1} của ${title}`;
    const setTarget = (i: number, patch: Partial<TargetItem>) =>
      onChange({
        [key]: targets.map((t, j) => (j === i ? { ...t, ...patch } : t)),
      });
    return (
      <div className='flex flex-col gap-2'>
        <strong>{isElse ? 'Ngược lại thì' : 'Thì'}</strong>
        {isElse && targets.length === 0 && (
          <span className='finding-sub'>
            {rule.when.length === 0
              ? 'Thêm điều kiện “Nếu” để dùng nhánh này.'
              : 'Không xét gì khi “Nếu” không đúng.'}
          </span>
        )}
        {targets.map((t, i) => (
          <div
            key={i}
            className='flex flex-wrap items-center gap-2'
            data-testid={isElse ? 'else-target' : 'target'}
          >
            {criterionPicker(
              t.criterion,
              isElse
                ? name('Tiêu chí', i)
                : `Tiêu chí tiếp theo ${i + 1} của ${title}`,
              (criterion) => setTarget(i, { criterion }),
            )}
            <Select
              aria-label={name('Hành động', i)}
              value={t.action}
              onChange={(event) =>
                setTarget(i, {
                  action: event.target.value as TargetItem['action'],
                })
              }
            >
              {ACTIONS.filter(
                (a) => a.value !== 'OPTIONAL' || t.action === 'OPTIONAL',
              ).map((a) => (
                <option
                  key={a.value}
                  value={a.value}
                >
                  {a.label} — {a.hint}
                </option>
              ))}
            </Select>
            {t.action !== 'OPTIONAL' && (
              <Input
                type='text'
                className='grow'
                aria-label={name('Câu báo', i)}
                value={t.message}
                maxLength={300}
                placeholder='Câu báo khi không đạt (trung tính)'
                onChange={(event) =>
                  setTarget(i, { message: event.target.value })
                }
              />
            )}
            {!isElse && t.action !== 'OPTIONAL' && rule.otherwise && (
              <Input
                type='text'
                className='grow'
                aria-label={`Câu báo ngược lại ${i + 1} của ${title}`}
                value={t.otherwiseMessage}
                maxLength={300}
                placeholder='Câu báo khi ngược lại'
                onChange={(event) =>
                  setTarget(i, { otherwiseMessage: event.target.value })
                }
              />
            )}
            {(isElse || targets.length > 1) && (
              <button
                type='button'
                className='link-button is-danger'
                aria-label={
                  isElse
                    ? `Bỏ tiêu chí ngược lại thì ${i + 1} của ${title}`
                    : `Bỏ tiêu chí tiếp theo ${i + 1} của ${title}`
                }
                onClick={() =>
                  onChange({ [key]: targets.filter((_, j) => j !== i) })
                }
              >
                Bỏ
              </button>
            )}
          </div>
        ))}
        {targets.length < MAX_TARGETS && (
          <Button
            variant="outline"
            className='self-start'
            disabled={isElse && (rule.when.length === 0 || rule.otherwise)}
            onClick={() =>
              onChange({ [key]: [...targets, newTargetItem(draft)] })
            }
          >
            {isElse ? 'Thêm tiêu chí ngược lại thì' : 'Thêm tiêu chí tiếp theo'}
          </Button>
        )}
      </div>
    );
  };

  return (
    <section
      className='reconcile-comparison flex-col items-stretch gap-3 rounded-md border border-line p-3'
      data-testid='rule'
      aria-label={title}
    >
      <FieldGroup className='flex-row flex-wrap items-end gap-3'>
        <Field className='w-auto grow'>
          <FieldLabel htmlFor={`${id}-name`}>Tên quy tắc</FieldLabel>
          <Input
            id={`${id}-name`}
            type='text'
            aria-label={`Tên quy tắc ${index + 1}`}
            value={rule.name}
            maxLength={80}
            placeholder='Ví dụ: SALE không giảm giá sản phẩm'
            onChange={(event) => onChange({ name: event.target.value })}
          />
        </Field>
        <Field className='w-auto'>
          <FieldLabel htmlFor={`${id}-severity`}>Mức độ khi không đạt</FieldLabel>
          <Select
            id={`${id}-severity`}
            aria-label={`Mức độ của ${title}`}
            value={rule.severity}
            onChange={(event) =>
              onChange({ severity: event.target.value as Severity | '' })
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
        </Field>
      </FieldGroup>

      <div className='flex flex-col gap-2'>
        <strong>Nếu</strong>
        {rule.when.length === 0 && (
          <span className='finding-sub'>Luôn luôn (không điều kiện)</span>
        )}
        {rule.when.some((c, i) => i > 0 && c.or) &&
          rule.when.some((c, i) => i > 0 && !c.or) && (
            <span className='finding-sub'>
              VÀ được xét trước HOẶC: “A VÀ B HOẶC C” nghĩa là (A và B), hoặc
              C.
            </span>
          )}
        {rule.when.map((c, i) => (
          <div
            key={i}
            className='flex flex-wrap items-center gap-2'
            data-testid='condition'
          >
            {i > 0 && (
              <Select
                aria-label={`Nối điều kiện ${i + 1} của ${title}`}
                value={c.or ? 'or' : 'and'}
                onChange={(event) =>
                  setCondition(i, { or: event.target.value === 'or' })
                }
              >
                <option value='and'>VÀ</option>
                <option value='or'>HOẶC</option>
              </Select>
            )}
            {criterionPicker(
              c.criterion,
              `Điều kiện ${i + 1} của ${title}`,
              (criterion) => setCondition(i, { criterion }),
            )}
            <Select
              aria-label={`Đúng hay không của điều kiện ${i + 1} · ${title}`}
              value={c.holds ? 'yes' : 'no'}
              onChange={(event) =>
                setCondition(i, { holds: event.target.value === 'yes' })
              }
            >
              <option value='yes'>đúng</option>
              <option value='no'>không đúng</option>
            </Select>
            <button
              type='button'
              className='link-button is-danger'
              aria-label={`Bỏ điều kiện ${i + 1} của ${title}`}
              onClick={() => {
                const when = rule.when.filter((_, j) => j !== i);
                onChange({
                  when,
                  otherwise: when.length > 0 && rule.otherwise,
                });
              }}
            >
              Bỏ
            </button>
          </div>
        ))}
        {rule.when.length < MAX_CONDITIONS && (
          <Button
            variant="outline"
            className='self-start'
            onClick={() =>
              onChange({ when: [...rule.when, newConditionItem(draft)] })
            }
          >
            Thêm điều kiện
          </Button>
        )}
      </div>

      {branch('then')}
      {branch('elseThen')}

      {rule.otherwise && (
        <Field orientation='horizontal'>
          <Checkbox
            id={`${id}-otherwise`}
            checked
            onCheckedChange={() => onChange({ otherwise: false })}
          />
          <FieldLabel htmlFor={`${id}-otherwise`}>
            Ngược lại (kiểu cũ): khi “Nếu” không đúng thì đổi phải đúng ↔ phải
            sai trên cùng tiêu chí. Bỏ chọn để dùng “Ngược lại thì”.
          </FieldLabel>
        </Field>
      )}

      <ScenarioTables
        rule={compiled.rules[index]}
        labelOf={labelOf}
      />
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
  if (
    !rule ||
    [...rule.then, ...(rule.else ?? [])].some((t) => !t.criterion) ||
    rule.when.some((c) => !c.criterion)
  ) {
    return null;
  }
  return (
    <details>
      <summary className='cursor-pointer text-sm'>Bảng tình huống</summary>
      <div className='mt-2 flex flex-col gap-3'>
        {scenarioTables(rule).map((table, t) => (
          <table
            key={t}
            className='text-sm'
            aria-label={`Bảng tình huống: ${table.otherwiseBranch ? 'ngược lại thì ' : ''}${labelOf(table.target.criterion)}`}
          >
            <caption className='text-left'>
              {table.otherwiseBranch ? 'Ngược lại thì · ' : ''}
              {labelOf(table.target.criterion)} ·{' '}
              {ACTIONS.find((a) => a.value === table.target.action)?.label}
            </caption>
            <thead>
              <tr>
                {table.columns.map((c) => (
                  <th
                    key={c.criterion}
                    className='pr-3 text-left'
                  >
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
                    <td
                      key={i}
                      className='pr-3'
                    >
                      {v === 'TRUE' ? 'Đúng' : 'Sai'}
                    </td>
                  ))}
                  <td className='pr-3'>
                    <Badge tone={RESULT_WORDS[row.result].tone}>
                      {RESULT_WORDS[row.result].label}
                    </Badge>
                    {row.message && (
                      <span className='finding-sub'> {row.message}</span>
                    )}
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
function LegacySummary({
  saved,
  onRewrite,
}: {
  saved: Saved;
  onRewrite: () => void;
}) {
  const d = saved.definition;
  const c = d.combination;
  const lines =
    c.kind === 'RULES'
      ? c.rules.map((r) => `${r.name}: ${r.message}`)
      : c.kind === 'DECISION_TABLE'
        ? c.rows.map((r) => `${r.name}: ${r.message}`)
        : c.kind === 'PREFIX_TABLE'
          ? c.rows.map(
              (r) =>
                `Mã bắt đầu ${r.prefix}: ${r.non_zero} khác 0, ${r.zero} bằng 0`,
            )
          : d.criteria.map(
              (x) => `${x.id}: ${x.column} · ${x.test.op}`,
            );
  return (
    <Alert
      className='mt-4'
      role='status'
      data-testid='legacy-set'
    >
      <AlertTitle>
        Bộ dạng cũ ({LEGACY_KINDS[c.kind] ?? c.kind}) · v{saved.version} — chỉ
        xem
      </AlertTitle>
      <AlertDescription>
      <p className='finding-sub'>
        Vẫn chạy được trong các quy trình đã ghim phiên bản này. Muốn sửa thì
        tạo bản mới theo cách “Nếu – thì” (giữ tên và mã lưu, bắt đầu từ trống).
      </p>
      <ul className='mapping-errors'>
        {lines.map((line, i) => (
          <li key={i}>{line}</li>
        ))}
      </ul>
      <Button
        variant="outline"
        onClick={onRewrite}
      >
        Tạo bản mới theo cách mới
      </Button>
      </AlertDescription>
    </Alert>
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
        {preview.sides
          .map((s) => `${s.fileName} · ${formatNumber(s.records)} dòng`)
          .join(' · ')}{' '}
        · Quy tắc do bạn tạo
      </p>
      <TableIssues issues={issues} />
      {!results ? (
        <Alert className='mt-4' variant='destructive'><AlertDescription>
          Tệp mẫu có lỗi chặn nên chưa kiểm tra được.
        </AlertDescription></Alert>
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
              checkItemFromPreview(row, preview.definition, nameOf),
            )}
          />
        </>
      )}
    </div>
  );
}

/** CR-023 §3.4: one criterion in its own dialog, on a copy; closing drops the changes. */
function CriterionDialog({
  criterion,
  count,
  columns,
  options,
  sides,
  onChange,
  onClose,
  onDone,
  onRemove,
}: {
  criterion: { index: number | null; item: CriterionItem };
  /** How many criteria the set has (the number of a new one). */
  count: number;
  columns: SchemaColumn[];
  options: OpOption[];
  sides: { left: string; right: string } | null;
  onChange: (item: CriterionItem) => void;
  onClose: () => void;
  onDone: () => void;
  onRemove: () => void;
}) {
  const isNew = criterion.index === null;
  const index = criterion.index ?? count;
  const name = criterion.item.label || `Tiêu chí ${index + 1}`;
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
    >
      <ModalContent className='sm:max-w-[960px]'>
        <ModalHeader>
          <div>
            <p className='eyebrow'>Bộ tiêu chí</p>
            <DialogTitle asChild>
              <h3 className='mt-0.5 mb-0'>
                {isNew ? 'Thêm tiêu chí' : `Sửa tiêu chí: ${name}`}
              </h3>
            </DialogTitle>
          </div>
          <ModalCloseButton label='Đóng' />
        </ModalHeader>
        <ModalBody>
          <CriterionRow
            index={index}
            criterion={criterion.item}
            columns={columns}
            options={options}
            sides={sides}
            onChange={(patch) => onChange({ ...criterion.item, ...patch })}
          />
        </ModalBody>
        <ModalFooter>
          {!isNew && (
            <Button
              variant="outline"
              className='mr-auto text-out-text'
              onClick={onRemove}
            >
              Xóa tiêu chí
            </Button>
          )}
          <Button
            variant="outline"
            onClick={onClose}
          >
            Hủy
          </Button>
          <Button
            variant="default"
            onClick={onDone}
          >
            {isNew ? 'Thêm' : 'Lưu'}
          </Button>
        </ModalFooter>
      </ModalContent>
    </Dialog>
  );
}

/** One rule in its own dialog, on a copy. */
function RuleDialog({
  rule,
  whole,
  onChange,
  onClose,
  onDone,
  onRemove,
}: {
  rule: { index: number | null; item: RuleItem };
  /** The set with this rule in it, for its pickers and scenario table. */
  whole: ConditionalDraft;
  onChange: (item: RuleItem) => void;
  onClose: () => void;
  onDone: () => void;
  onRemove: () => void;
}) {
  const isNew = rule.index === null;
  const index = whole.rules.findIndex((r) => r.id === rule.item.id);

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
    >
      <ModalContent className='sm:max-w-[900px]'>
        <ModalHeader>
          <DialogTitle asChild>
            <h3 className='m-0'>{isNew ? 'Thêm quy tắc' : 'Sửa quy tắc'}</h3>
          </DialogTitle>
          <ModalCloseButton label='Đóng' />
        </ModalHeader>
        <ModalBody>
          <RuleCard
            rule={rule.item}
            compiled={
              toConditionalDefinition(whole).combination as {
                rules: ConditionalRule[];
              }
            }
            index={index}
            draft={whole}
            onChange={(patch) => onChange({ ...rule.item, ...patch })}
          />
        </ModalBody>
        <ModalFooter>
          {!isNew && (
            <Button
              variant="outline"
              className='mr-auto text-out-text'
              onClick={onRemove}
            >
              Xóa quy tắc
            </Button>
          )}
          <Button
            variant="outline"
            onClick={onClose}
          >
            Hủy
          </Button>
          <Button
            variant="default"
            onClick={onDone}
          >
            {isNew ? 'Thêm' : 'Lưu'}
          </Button>
        </ModalFooter>
      </ModalContent>
    </Dialog>
  );
}
