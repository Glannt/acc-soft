import { useContext, useEffect, useId, useState } from 'react';
import type { ReactNode } from 'react';

import {
  chooseWorkbook,
  listCriteriaLibrary,
  listCriteriaSets,
  listOperators,
  listReconcileSets,
  listSourceSchemas,
  previewCriteria,
  reconcileTableColumns,
  saveCriteriaSet,
  saveLibraryCriterion,
  criterionUsage,
  archiveLibraryCriterion,
} from '../api';
import { fileName, formatNumber } from '../lib/format';
import type { Tone } from '../lib/format';
import { messageLines } from '../lib/mapping';
import { opOptions } from '../lib/cells';
import type { OpOption } from '../lib/cells';
import { pickTarget } from '../lib/criteriaSet';
import { columnsAfter, fileTableColumns, previewGroup } from '../lib/tableFilter';
import type { Definition } from '../lib/workflowEditor';
import {
  conditionalProblems,
  criterionItem,
  emptyConditionalDraft,
  fromConditionalDefinition,
  isConditional,
  withOwnCriterion,
  newCriterionItem,
  toConditionalDefinition,
  toCriterionDefinition,
  withoutUnusedCopies,
} from '../lib/conditionalDraft';
import type { ConditionalDraft, CriterionItem } from '../lib/conditionalDraft';
import { columnName } from '../lib/reconcileSet';
import { checkItemFromPreview, codeChoices } from '../lib/resultTable';
import { COLUMN_TYPES, keyFromLabel } from '../lib/sourceSchema';
import type {
  CheckInput,
  CheckPreview,
  CriteriaSetDefinition,
  CriterionUse,
  DefinitionVersion,
  OnMissing,
  ReconcileSetDefinition,
  SchemaColumn,
  Severity,
  SourceSchemaDefinition,
} from '../types';
import { Badge } from './Badge';
import { Button } from './ui/button';
import { Dialog, DialogTitle } from './ui/dialog';
import {
  ModalBody,
  ModalCloseButton,
  ModalContent,
  ModalFooter,
  DialogFrame,
  ModalHeader,
  ReadOnlyModal,
} from './Modal';
import { CriteriaBuilder, UsageNotice } from './CriteriaBuilder';
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from './ui/alert-dialog';
import type { LibraryEntry } from './CriteriaBuilder';
import { Select } from './Select';
import { CellEditor } from './CellEditor';
import { CheckResultTable } from './ResultTable';
import { CheckState } from './CheckState';
import { useLicense } from '../lib/useLicense';
import { TableIssues } from './TableIssues';
import { Input } from './ui/input';
import { Field, FieldGroup, FieldLabel } from './ui/field';
import { Alert, AlertDescription, AlertTitle } from './ui/alert';
import { Tabs, TabsContent, TabsList, TabsTrigger } from './ui/tabs';
import { useToast } from '../lib/toast';
import { totalsColumns } from '../lib/tableTotals';
import type { TotalDraft } from '../lib/tableTotals';

type Saved = DefinitionVersion<CriteriaSetDefinition>;

type Steps = Definition['nodes'];

/**
 * What the check step reads, from the canvas connections; `steps` are the
 * "Lọc bảng" / "Gom nhóm" steps between a file and its reader (CR-027).
 */
export type CheckSource =
  | { kind: 'FILE'; schemaKey: string; steps?: Steps; tableKey?: string }
  | {
      kind: 'RECONCILE';
      setKey: string;
      leftSchemaKey: string;
      rightSchemaKey: string;
      leftSteps?: Steps;
      rightSteps?: Steps;
      /** CR-038: the file tables the "Đối soát" step reads. */
      leftTable?: string;
      rightTable?: string;
    }
  /** CR-034: the one record of a "Tính tổng" step: one column per total. */
  | {
      kind: 'TOTALS';
      totals: TotalDraft[];
      left: { schemaKey: string; steps: Steps; tableKey?: string };
      right: { schemaKey: string; steps: Steps; tableKey?: string } | null;
    };

const SEVERITY: { value: Severity; label: string; tone: Tone }[] = [
  { value: 'ERROR', label: 'Lỗi', tone: 'error' },
  { value: 'WARNING', label: 'Cảnh báo', tone: 'warn' },
  { value: 'INFO', label: 'Thông tin', tone: 'info' },
];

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
  const readOnly = useContext(ReadOnlyModal);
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
  useToast(errors, 'error', 'Chưa làm được');
  const [options, setOptions] = useState<OpOption[]>([]);
  /** CR-023 §3.4: the criterion or rule open in its own dialog, on a copy. */
  /** CR-033: the criterion open in its dialog; saving it saves the library one. */
  const [criterion, setCriterion] = useState<{
    isNew: boolean;
    item: CriterionItem;
    /** Library (all sets) or this set only. */
    scope: 'lib' | 'set';
  } | null>(null);
  const [tab, setTab] = useState<'rules' | 'preview'>('rules');
  const [library, setLibrary] = useState<LibraryEntry[]>([]);
  /** CR-033 (Q-33.2): where the open criterion is used, for the warnings. */
  const [usage, setUsage] = useState<CriterionUse[] | null>(null);
  const [deleting, setDeleting] = useState<{
    key: string;
    name: string;
  } | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  useToast(notice, 'success');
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
      const [allSets, allSchemas, reconcileSets, catalog, lib] =
        await Promise.all([
          listCriteriaSets(),
          listSourceSchemas(),
          source?.kind === 'RECONCILE'
            ? listReconcileSets()
            : Promise.resolve([]),
          listOperators(),
          listCriteriaLibrary(),
        ]);
      setSets(allSets);
      setLibrary(lib);
      setOptions(opOptions(catalog));
      const schema = (key: string) => allSchemas.find((s) => s.key === key);
      let found: SchemaColumn[] = [];
      if (source?.kind === 'FILE') {
        const file = schema(source.schemaKey);
        if (file) {
          setSchemas({ file: file.definition });
          found = columnsAfter(
            fileTableColumns(file, source.tableKey),
            source.steps ?? [],
          );
        }
      } else if (source?.kind === 'TOTALS') {
        const sideColumns = (
          side: { schemaKey: string; steps: Steps; tableKey?: string } | null,
        ) => {
          const file = side && schema(side.schemaKey);
          return file && side
            ? columnsAfter(fileTableColumns(file, side.tableKey), side.steps)
            : null;
        };
        found = totalsColumns(
          source.totals,
          sideColumns(source.left) ?? [],
          sideColumns(source.right),
        );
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
            source.leftTable,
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
              table: source?.kind === 'RECONCILE' ? source.leftTable : undefined,
            },
            right: {
              path: paths[1],
              schema: schemas.right,
              group: previewGroup(source?.rightSteps ?? []),
              table: source?.kind === 'RECONCILE' ? source.rightTable : undefined,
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
            table: source?.kind === 'FILE' ? source.tableKey : undefined,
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

  /** Known codes of a reconcile column in words. */
  const choicesOf = (key: string) =>
    schemas.left && schemas.right
      ? codeChoices(key, schemas.left.code, schemas.right.code)
      : null;

  /**
   * CR-033: saves the open criterion to the library (an own criterion of the
   * set becomes a library one); the copies in this draft follow, and Rust
   * rewrites the copies in the other saved sets.
   */
  const saveCriterion = async (item: CriterionItem) => {
    if (criterion?.scope === 'set') {
      // An own criterion of this set: the library is not touched.
      const own = { ...item, lib: '' };
      if (criterion.isNew) {
        const ids = new Set(draft.criteria.map((c) => c.id));
        update(
          withOwnCriterion(draft, {
            ...own,
            id: keyFromLabel(item.label, ids, 64),
          })[0],
        );
      } else {
        update({
          criteria: draft.criteria.map((c) => (c.id === item.id ? own : c)),
        });
      }
      setCriterion(null);
      return;
    }
    const taken = new Set(library.map((l) => l.key));
    const key = item.lib || keyFromLabel(item.label, taken, 64);
    try {
      const done = await saveLibraryCriterion(
        key,
        toCriterionDefinition({ ...item, id: key }),
      );
      setLibrary((all) =>
        [...all.filter((l) => l.key !== key), done.saved].sort((a, b) =>
          a.key.localeCompare(b.key),
        ),
      );
      const copy = (c: CriterionItem): CriterionItem => ({
        ...criterionItem(done.saved.definition),
        id: c.id,
        lib: key,
      });
      update({
        criteria: draft.criteria.map((c) =>
          c.lib === key || (!item.lib && c.id === item.id && !criterion?.isNew)
            ? copy(c)
            : c,
        ),
      });
      const others = done.updated.filter((k) => k !== existingKey);
      setNotice(
        [
          others.length > 0 ? `Đã cập nhật ${others.length} bộ khác.` : '',
          done.refused.length > 0
            ? `Không cập nhật: ${done.refused.join('; ')}`
            : '',
        ]
          .filter(Boolean)
          .join(' ') || null,
      );
      setCriterion(null);
      setErrors(null);
    } catch (cause) {
      setErrors(messageLines(cause));
    }
  };

  // CR-033: own criteria of the other saved sets whose column this step has,
  // listed beside the library so a new set starts with something to drag.
  const others: CriterionItem[] = [];
  for (const s of sets ?? []) {
    if (s.key === existingKey || !isConditional(s.definition)) {
      continue;
    }
    for (const c of fromConditionalDefinition(s.key, s.definition).criteria) {
      const libbed = c.lib && library.some((l) => l.key === c.lib);
      const has = cols.some((col) => col.key === c.column);
      if (
        !libbed &&
        has &&
        !others.some((o) => o.label === c.label && o.column === c.column)
      ) {
        others.push({ ...c, lib: '' });
      }
    }
  }

  /** Where library criterion `key` is used, other than in this set. */
  const loadUsage = (key: string) => {
    setUsage(null);
    if (key) {
      criterionUsage(key)
        .then((all) => setUsage(all.filter((u) => u.set_key !== existingKey)))
        .catch((cause) => setErrors(messageLines(cause)));
    }
  };

  const deleteCriterion = async (key: string) => {
    try {
      await archiveLibraryCriterion(key);
      setLibrary((all) => all.filter((l) => l.key !== key));
      setDeleting(null);
    } catch (cause) {
      setErrors(messageLines(cause));
    }
  };

  const save = async () => {
    setBusy('saving');
    try {
      const result = await saveCriteriaSet(
        draft.key.trim(),
        legacy
          ? legacy.definition
          : toConditionalDefinition(withoutUnusedCopies(draft)),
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
        variant='outline'
        onClick={onClose}
      >
        Hủy
      </Button>
      <span className='finding-sub dialog-foot-note'>
        {legacy
          ? 'Bộ dạng cũ chỉ xem; tạo bản mới theo cách mới để sửa.'
          : problems.length > 0
            ? problems.join(' ')
            : ''}
      </span>
      <Button
        variant='default'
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
        <div className='mapping-file-bar'>
          {fileLabels.map((label, index) => (
            <Button
              key={index}
              variant='outline'
              onClick={() => choose(index)}
            >
              {paths[index] ? fileName(paths[index] ?? '') : label}
            </Button>
          ))}
          <Button
            variant='outline'
            disabled={
              paths.slice(0, neededFiles).some((p) => !p) ||
              problems.length > 0 ||
              busy !== null
            }
            onClick={runPreview}
          >
            {busy === 'preview' ? 'Đang kiểm tra…' : 'Xem kết quả'}
          </Button>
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
      className='max-w-[1180px] w-6xl'
      footer={footer}
      status={!legacy && ready && <CheckState problems={problems.length} />}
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
              <FieldLabel htmlFor={`${fieldId}-name`}>
                Tên bộ tiêu chí
              </FieldLabel>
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
            <Tabs
              value={tab}
              onValueChange={(v) => setTab(v as 'rules' | 'preview')}
              className='mt-5 gap-4'
            >
              <TabsList>
                <TabsTrigger value='rules'>Quy tắc</TabsTrigger>
                <TabsTrigger value='preview'>Xem trước</TabsTrigger>
              </TabsList>
              <TabsContent
                value='preview'
                className='flex flex-col gap-3 duration-300 animate-in fade-in slide-in-from-right-8'
              >
                {previewPart}
              </TabsContent>
              <TabsContent value='rules'>
                <CriteriaBuilder
                  draft={draft}
                  library={library}
                  others={others}
                  columns={cols}
                  options={options}
                  choicesOf={choicesOf}
                  canEdit={can('config.criteria.edit') && !readOnly}
                  onDraft={(next) => update(next)}
                  onEditCriterion={(item) => {
                    setCriterion(
                      item
                        ? {
                            item,
                            isNew: false,
                            scope: item.lib ? 'lib' : 'set',
                          }
                        : {
                            item: { ...newCriterionItem(draft), id: '' },
                            isNew: true,
                            scope: 'lib',
                          },
                    );
                    loadUsage(item?.lib ?? '');
                  }}
                  onDeleteCriterion={(key) => {
                    setDeleting({
                      key,
                      name:
                        library.find((l) => l.key === key)?.definition.label ??
                        key,
                    });
                    loadUsage(key);
                  }}
                />
              </TabsContent>
            </Tabs>
          )}
        </>
      )}

      {criterion && (
        <CriterionDialog
          criterion={{
            index: criterion.isNew ? null : 0,
            item: criterion.item,
          }}
          count={0}
          columns={cols}
          options={options}
          sides={
            schemas.left && schemas.right
              ? { left: schemas.left.code, right: schemas.right.code }
              : null
          }
          onChange={(item) => setCriterion({ ...criterion, item })}
          onClose={() => setCriterion(null)}
          onDone={() => saveCriterion(criterion.item)}
          warning={
            <>
              <Field className='mt-4 max-w-[360px]'>
                <FieldLabel htmlFor={`${fieldId}-scope`}>Dùng cho</FieldLabel>
                <Select
                  id={`${fieldId}-scope`}
                  value={criterion.scope}
                  onChange={(event) =>
                    setCriterion({
                      ...criterion,
                      scope: event.target.value as 'lib' | 'set',
                    })
                  }
                >
                  <option value='lib'>Mọi bộ tiêu chí (thư viện)</option>
                  <option value='set'>Chỉ bộ “{draft.name || 'này'}”</option>
                </Select>
              </Field>
              {criterion.scope === 'lib' && (
                <UsageNotice
                  usage={usage}
                  warning='Lưu sẽ ghi đè, có thể làm lỗi các quy trình đang dùng.'
                />
              )}
            </>
          }
          onRemove={
            !criterion.isNew && !criterion.item.lib
              ? () => {
                  update({
                    criteria: draft.criteria.filter(
                      (c) => c.id !== criterion.item.id,
                    ),
                  });
                  setCriterion(null);
                }
              : undefined
          }
        />
      )}

      {deleting && (
        <AlertDialog
          open
          onOpenChange={(open) => !open && setDeleting(null)}
        >
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle>Xóa “{deleting.name}”?</AlertDialogTitle>
              <AlertDialogDescription>
                Bộ đang dùng vẫn giữ bản sao.
              </AlertDialogDescription>
            </AlertDialogHeader>
            <UsageNotice
              usage={usage}
              warning='Được dùng trong quy trình khác.'
            />
            <AlertDialogFooter>
              <AlertDialogCancel>Hủy</AlertDialogCancel>
              <AlertDialogAction
                variant='destructive'
                onClick={() => deleteCriterion(deleting.key)}
              >
                Xóa
              </AlertDialogAction>
            </AlertDialogFooter>
          </AlertDialogContent>
        </AlertDialog>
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
  const choicesOf = (key: string) =>
    sides ? codeChoices(key, sides.left, sides.right) : null;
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
                {choicesOf(col.key)
                  ? 'chọn trong danh sách'
                  : typeLabel(col.type)}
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
          : d.criteria.map((x) => `${x.id}: ${x.column} · ${x.test.op}`);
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
          tạo bản mới theo cách “Nếu – thì” (giữ tên và mã lưu, bắt đầu từ
          trống).
        </p>
        <ul className='mapping-errors'>
          {lines.map((line, i) => (
            <li key={i}>{line}</li>
          ))}
        </ul>
        <Button
          variant='outline'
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
        <Alert
          className='mt-4'
          variant='destructive'
        >
          <AlertDescription>
            Tệp mẫu có lỗi chặn nên chưa kiểm tra được.
          </AlertDescription>
        </Alert>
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
  warning,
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
  onRemove?: () => void;
  /** CR-033: shown under the form (where the criterion is used). */
  warning?: ReactNode;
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
            <p className='eyebrow'>Thư viện tiêu chí</p>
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
          {warning}
        </ModalBody>
        <ModalFooter>
          {!isNew && onRemove && (
            <Button
              variant='outline'
              className='mr-auto text-out-text'
              onClick={onRemove}
            >
              Xóa tiêu chí
            </Button>
          )}
          <Button
            variant='outline'
            onClick={onClose}
          >
            Hủy
          </Button>
          <Button
            variant='default'
            onClick={onDone}
          >
            {isNew ? 'Thêm' : 'Lưu'}
          </Button>
        </ModalFooter>
      </ModalContent>
    </Dialog>
  );
}
