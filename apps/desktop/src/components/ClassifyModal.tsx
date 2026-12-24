import { useContext, useEffect, useId, useRef, useState } from 'react';
import { Plus, Trash2 } from 'lucide-react';

import {
  chooseWorkbook,
  listClassifications,
  listCriteriaLibrary,
  listCriteriaSets,
  listOperators,
  listSourceSchemas,
  previewClassification,
  saveClassification,
} from '../api';
import { opOptions } from '../lib/cells';
import type { OpOption } from '../lib/cells';
import {
  MAX_CLASSES,
  MAX_CLASS_NAME,
  classTargets,
  classesOf,
  classifyDraft,
  classifyParams,
  classifyProblems,
  newClass,
  stepsNaming,
  toClassification,
} from '../lib/classify';
import type { ClassItem, ClassifyDraft } from '../lib/classify';
import { moveItem, withLibraryCriterion } from '../lib/conditionalDraft';
import { fileName, formatNumber } from '../lib/format';
import { messageLines } from '../lib/mapping';
import {
  CLASSIFY_KIND,
  columnsAfter,
  fileTableColumns,
  previewGroup,
  tableSource,
} from '../lib/tableFilter';
import { GROUP_KIND } from '../lib/tableGroup';
import { useToast } from '../lib/toast';
import type { DefNode, Definition } from '../lib/workflowEditor';
import type {
  ClassificationDefinition,
  ClassificationPreview,
  CriterionDefinition,
  DefinitionVersion,
  SchemaColumn,
  SourceSchemaDefinition,
} from '../types';
import { Badge } from './Badge';
import { CheckState } from './CheckState';
import { ConfirmDialog } from './ConfirmDialog';
import { Conditions } from './CriteriaBuilder';
import type { LibraryEntry, Pick } from './CriteriaBuilder';
import { CriterionEditor, openCriterion } from './CriterionEditor';
import type { OpenCriterion } from './CriterionEditor';
import { DialogFrame, ReadOnlyModal } from './Modal';
import { SortableCards } from './SortableCards';
import { TableIssues } from './TableIssues';
import { Button } from './ui/button';
import { Field, FieldLabel } from './ui/field';
import { Input } from './ui/input';

interface Loaded {
  schema: SourceSchemaDefinition | null;
  /** The columns of the incoming table, after the steps in between. */
  columns: SchemaColumn[];
  options: OpOption[];
  classifications: DefinitionVersion<ClassificationDefinition>[];
  /** Criteria by the key of the set or classification holding them. */
  criteria: Map<string, CriterionDefinition[]>;
}

/**
 * CR-044 §5: the classes of a "Phân loại" step, one card each in the order
 * they are tried, and the name of the result column. Works on a copy; the
 * core splits the rows, a sample file only shows how many fall in each class.
 */
export function ClassifyModal({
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
  /** A later step in words, for the warnings. */
  stepLabel: (node: DefNode) => string;
  onSave: (params: Record<string, unknown>) => void;
  onClose: () => void;
}) {
  const params = definition.nodes.find((n) => n.id === nodeId)?.params ?? {};
  const savedKey =
    typeof params.classification === 'string' ? params.classification : null;
  const before = classesOf(params);
  const upstream = tableSource(definition, nodeId, 'table');
  const steps = upstream?.steps ?? [];
  const canEdit = useContext(ReadOnlyModal) === null;
  const id = useId();
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [library, setLibrary] = useState<LibraryEntry[]>([]);
  const [draft, setDraft] = useState<ClassifyDraft>({
    name: '',
    criteria: [],
    classes: [],
  });
  /** The criterion open in its dialog, and the class a new one is for. */
  const [criterion, setCriterion] = useState<
    (OpenCriterion & { classId: string }) | null
  >(null);
  const [deleting, setDeleting] = useState<ClassItem | null>(null);
  const [path, setPath] = useState<string | null>(null);
  const [preview, setPreview] = useState<ClassificationPreview | null>(null);
  const [busy, setBusy] = useState<'preview' | 'saving' | null>(null);
  const [errors, setErrors] = useState<string[] | null>(null);
  useToast(errors, 'error', 'Chưa làm được');
  const [notice, setNotice] = useState<string | null>(null);
  useToast(notice, 'success');
  // Counts of a draft that has changed since are dropped.
  const edits = useRef(0);

  useEffect(() => {
    const load = async () => {
      const [schemas, sets, classifications, lib, operators] =
        await Promise.all([
          listSourceSchemas(),
          listCriteriaSets(),
          listClassifications(),
          listCriteriaLibrary(),
          listOperators(),
        ]);
      const source = upstream?.source.params;
      const schema = schemas
        .filter((s) => s.key === source?.schema)
        .sort((a, b) => b.version - a.version)
        .find(
          (s) =>
            typeof source?.schema_version !== 'number' ||
            s.version === source.schema_version,
        );
      setLibrary(lib);
      setLoaded({
        schema: schema?.definition ?? null,
        columns: schema
          ? columnsAfter(fileTableColumns(schema, upstream?.tableKey), steps)
          : [],
        options: opOptions(operators),
        classifications,
        criteria: new Map(
          [...sets, ...classifications].map((s) => [
            s.key,
            s.definition.criteria,
          ]),
        ),
      });
      const current = classifyDraft(
        params,
        classifications.find((c) => c.key === savedKey)?.definition ?? null,
      );
      setDraft(
        current.classes.length > 0
          ? current
          : { ...current, classes: [newClass(current, [])] },
      );
    };
    load().catch((cause) => setErrors(messageLines(cause)));
    // The dialog covers the canvas: the step cannot change under it.
  }, []);

  const columns = loaded?.columns ?? [];
  const ready = columns.length > 0;
  const problems = ready
    ? classifyProblems(draft, columns, loaded!.options)
    : [];
  const update = (next: ClassifyDraft) => {
    edits.current += 1;
    setDraft(next);
    setPreview(null);
  };
  const patchClass = (
    current: ClassifyDraft,
    classId: string,
    patch: Partial<ClassItem>,
  ) => ({
    ...current,
    classes: current.classes.map((c) =>
      c.id === classId ? { ...c, ...patch } : c,
    ),
  });

  /** The draft holding a picked criterion (a library one is copied in) and its id there. */
  const resolve = (
    current: ClassifyDraft,
    all: LibraryEntry[],
    pick: Pick,
  ): [ClassifyDraft, string] => {
    if ('set' in pick) {
      return [current, pick.set];
    }
    const entry = 'lib' in pick ? all.find((l) => l.key === pick.lib) : null;
    return entry
      ? withLibraryCriterion(current, entry.key, entry.definition)
      : [current, ''];
  };
  /** Sets condition `index` of a class, or adds one at the end. */
  const place = (
    current: ClassifyDraft,
    all: LibraryEntry[],
    classId: string,
    pick: Pick,
    index?: number,
  ) => {
    const [next, found] = resolve(current, all, pick);
    const when = next.classes.find((c) => c.id === classId)?.when ?? [];
    return patchClass(next, classId, {
      when:
        index === undefined
          ? [...when, { criterion: found, holds: true, or: false }]
          : when.map((w, i) => (i === index ? { ...w, criterion: found } : w)),
    });
  };

  const criteriaOf = (node: DefNode) =>
    [node.params.criteria, node.params.classification].flatMap((key) =>
      typeof key === 'string' ? (loaded?.criteria.get(key) ?? []) : [],
    );
  const naming = (name: string | undefined) =>
    name ? stepsNaming(definition, nodeId, name, criteriaOf) : [];
  const savedName = (classId: string) =>
    before.find((c) => c.id === classId)?.name;
  const labels = (nodes: DefNode[]) => nodes.map(stepLabel).join(', ');

  const remove = (item: ClassItem) => {
    update({
      ...draft,
      classes: draft.classes.filter((c) => c.id !== item.id),
    });
    setDeleting(null);
  };
  const askRemove = (item: ClassItem) =>
    classTargets(definition, nodeId, item.id).length > 0 ||
    naming(savedName(item.id)).length > 0
      ? setDeleting(item)
      : remove(item);

  // A sample file is read without the steps in between, except one "Gom nhóm".
  const noPreview = steps.some((s) => s.type === CLASSIFY_KIND)
    ? 'Bảng vào đã qua một bước Phân loại khác nên không đếm thử được ở đây. Dùng “Chạy thử” để xem số dòng.'
    : steps.filter((s) => s.type === GROUP_KIND).length > 1
      ? 'Bảng vào đã qua nhiều bước Gom nhóm nên không đếm thử được ở đây. Dùng “Chạy thử” để xem số dòng.'
      : null;
  const skipsFilter = steps.some(
    (s) => typeof s.params.row_column === 'string',
  );
  const count = async (file: string) => {
    if (!loaded?.schema || problems.length > 0) {
      return;
    }
    const at = edits.current;
    setBusy('preview');
    try {
      const result = await previewClassification(
        {
          path: file,
          schema: loaded.schema,
          group: previewGroup(steps),
          table: upstream?.tableKey,
        },
        toClassification(draft),
      );
      if (edits.current === at) {
        setPreview(result);
      }
      setErrors(null);
    } catch (cause) {
      setErrors(messageLines(cause));
    } finally {
      setBusy(null);
    }
  };
  const choose = async () => {
    const file = await chooseWorkbook('excel');
    if (file) {
      setPath(file);
      setPreview(null);
      await count(file);
    }
  };

  const save = async () => {
    setBusy('saving');
    try {
      const saved = await saveClassification(savedKey, toClassification(draft));
      onSave(classifyParams(params, draft, saved.key, columns));
    } catch (cause) {
      setErrors(messageLines(cause));
      setBusy(null);
    }
  };

  const counts = preview?.counts;
  const deletingTargets = deleting
    ? classTargets(definition, nodeId, deleting.id)
    : [];
  const deletingNaming = deleting ? naming(savedName(deleting.id)) : [];

  return (
    <DialogFrame
      eyebrow='Phân loại'
      title={stepTitle}
      closeLabel='Đóng phân loại'
      onClose={onClose}
      className='sm:max-w-[960px]'
      status={ready && <CheckState problems={problems.length} />}
      footer={
        <>
          <Button
            variant='outline'
            onClick={onClose}
          >
            Hủy
          </Button>
          <span className='finding-sub dialog-foot-note'>
            {problems.join(' ')}
          </span>
          <Button
            disabled={!ready || problems.length > 0 || busy !== null}
            onClick={() => void save()}
          >
            {busy === 'saving' ? 'Đang lưu…' : 'Lưu'}
          </Button>
        </>
      }
    >
      {!loaded && !errors && <p className='muted'>Đang tải…</p>}
      {loaded && !ready && (
        <p className='finding-sub'>
          Nối bước này với một Tệp Excel đã khai báo cột (hoặc Lọc bảng, Gom
          nhóm, Phân loại) trước.
        </p>
      )}
      {loaded && ready && (
        <div className='flex flex-col gap-4'>
          <Field className='max-w-[420px]'>
            <FieldLabel htmlFor={`${id}-name`}>Tên cột kết quả</FieldLabel>
            <Input
              id={`${id}-name`}
              value={draft.name}
              maxLength={80}
              placeholder='Ví dụ: Nhóm đơn'
              onChange={(event) =>
                update({ ...draft, name: event.target.value })
              }
            />
          </Field>
          <p className='finding-sub m-0'>
            Mỗi dòng nhận loại đầu tiên khớp, xét từ trên xuống. Không khớp loại
            nào: “Chưa phân loại”. Thiếu dữ liệu để xét: “Chưa đủ dữ liệu”.
          </p>
          {noPreview ? (
            <p className='muted m-0'>{noPreview}</p>
          ) : (
            <div className='flex flex-wrap items-center gap-2'>
              <Button
                variant='outline'
                onClick={() => void choose()}
              >
                {path
                  ? `Tệp mẫu: ${fileName(path)}`
                  : 'Chọn tệp mẫu để đếm thử…'}
              </Button>
              {path && (
                <Button
                  variant='outline'
                  disabled={problems.length > 0 || busy !== null}
                  onClick={() => void count(path)}
                >
                  {busy === 'preview' ? 'Đang đếm…' : 'Đếm lại'}
                </Button>
              )}
              {preview && (
                <span
                  className='finding-sub'
                  role='status'
                >
                  {formatNumber(preview.side.records)} dòng
                  {counts &&
                    ` · Chưa phân loại: ${formatNumber(counts.unclassified)}`}
                </span>
              )}
              {counts && (
                <Badge tone={counts.insufficient > 0 ? 'warn' : 'muted'}>
                  Chưa đủ dữ liệu: {formatNumber(counts.insufficient)}
                </Badge>
              )}
              {skipsFilter && (
                <span className='finding-sub'>
                  Đếm trên cả tệp mẫu, chưa bỏ dòng ở bước Lọc bảng phía trước.
                </span>
              )}
            </div>
          )}
          {preview && preview.side.issues.length > 0 && (
            <TableIssues
              issues={preview.side.issues.map((issue) => ({
                ...issue,
                file: preview.side.fileName,
              }))}
            />
          )}
          {preview && !counts && (
            <p className='finding-sub m-0'>
              Tệp mẫu có lỗi chặn nên chưa đếm được.
            </p>
          )}

          <SortableCards
            label='Các loại'
            onMove={(from, to) =>
              update({ ...draft, classes: moveItem(draft.classes, from, to) })
            }
            items={draft.classes.map((item, index) => {
              const title = item.name.trim() || `Loại ${index + 1}`;
              const old = savedName(item.id);
              const stale =
                old !== undefined && old !== item.name.trim()
                  ? naming(old)
                  : [];
              return {
                id: item.id,
                name: title,
                body: (
                  <section
                    className='flex min-w-0 grow flex-col gap-2'
                    aria-label={title}
                  >
                    <div className='flex items-center gap-2'>
                      <Input
                        aria-label={`Tên loại ${index + 1}`}
                        className='h-8 grow font-semibold'
                        value={item.name}
                        maxLength={MAX_CLASS_NAME}
                        placeholder={`Loại ${index + 1}`}
                        onChange={(event) =>
                          update(
                            patchClass(draft, item.id, {
                              name: event.target.value,
                            }),
                          )
                        }
                      />
                      {counts && (
                        <Badge tone='info'>
                          {formatNumber(counts.classes[index] ?? 0)} dòng
                        </Badge>
                      )}
                      {canEdit && (
                        <Button
                          size='icon-xs'
                          variant='ghost'
                          aria-label={`Xóa loại ${title}`}
                          onClick={() => askRemove(item)}
                        >
                          <Trash2 className='text-red-600' />
                        </Button>
                      )}
                    </div>
                    {stale.length > 0 && (
                      <p
                        role='alert'
                        className='m-0 rounded-md border border-amber-300 bg-amber-50 p-2 text-sm'
                      >
                        Bước sau đang so theo tên cũ “{old}”: {labels(stale)}.
                        Lưu xong thì sửa lại tên ở đó.
                      </p>
                    )}
                    <Conditions
                      when={item.when}
                      title={title}
                      criteria={draft.criteria}
                      library={library}
                      canEdit={canEdit}
                      onChange={(when) =>
                        update(patchClass(draft, item.id, { when }))
                      }
                      onPick={(at, pick) =>
                        update(place(draft, library, item.id, pick, at))
                      }
                      onAdd={(pick) =>
                        update(place(draft, library, item.id, pick))
                      }
                      onEdit={(found) =>
                        setCriterion({
                          ...openCriterion(draft, found),
                          classId: item.id,
                        })
                      }
                    />
                    {canEdit && (
                      <Button
                        size='xs'
                        variant='ghost'
                        className='self-start'
                        aria-label={`Tiêu chí mới cho ${title}`}
                        onClick={() =>
                          setCriterion({
                            ...openCriterion(draft, null),
                            classId: item.id,
                          })
                        }
                      >
                        <Plus /> Tiêu chí mới
                      </Button>
                    )}
                  </section>
                ),
              };
            })}
          />
          {canEdit && draft.classes.length < MAX_CLASSES && (
            <Button
              variant='outline'
              className='border-dashed'
              onClick={() =>
                update({
                  ...draft,
                  classes: [
                    ...draft.classes,
                    newClass(
                      draft,
                      before.map((c) => c.id),
                    ),
                  ],
                })
              }
            >
              <Plus /> Thêm loại
            </Button>
          )}
        </div>
      )}

      {criterion && loaded && (
        <CriterionEditor
          open={criterion}
          draft={draft}
          library={library}
          columns={columns}
          options={loaded.options}
          ownLabel='Chỉ bước này'
          ownKey={savedKey}
          unknownText='dòng vào “Chưa đủ dữ liệu”'
          onSaved={(next, all, pick) => {
            setLibrary(all);
            update(
              criterion.isNew
                ? place(next, all, criterion.classId, pick)
                : next,
            );
            setCriterion(null);
            setErrors(null);
          }}
          onNotice={setNotice}
          onError={(cause) => setErrors(messageLines(cause))}
          onClose={() => setCriterion(null)}
        />
      )}

      {deleting && (
        <ConfirmDialog
          open
          onOpenChange={(open) => !open && setDeleting(null)}
          title={`Xóa loại “${savedName(deleting.id) ?? deleting.name}”?`}
          confirmLabel='Xóa loại'
          onConfirm={() => remove(deleting)}
        >
          {deletingTargets.length > 0 && (
            <p className='m-0'>
              Nhánh này đang nối tới: {labels(deletingTargets)}. Bấm Lưu thì các
              dây đó bị gỡ.
            </p>
          )}
          {deletingNaming.length > 0 && (
            <p className='m-0'>
              Bước sau đang so theo tên loại này: {labels(deletingNaming)}.
            </p>
          )}
        </ConfirmDialog>
      )}
    </DialogFrame>
  );
}
