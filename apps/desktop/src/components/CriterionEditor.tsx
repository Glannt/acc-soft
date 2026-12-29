import { useEffect, useId, useState } from 'react';
import type { ReactNode } from 'react';

import { criterionUsage, errorMessage, saveLibraryCriterion } from '../api';
import { emptyCell, rawText } from '../lib/cells';
import type { OpOption } from '../lib/cells';
import {
  MAX_ID_CHARS,
  criterionItem,
  newCriterionItem,
  testProblem,
  toCriterionDefinition,
  withOwnCriterion,
} from '../lib/conditionalDraft';
import type { CriterionItem, HasCriteria } from '../lib/conditionalDraft';
import { pickTarget } from '../lib/criteriaSet';
import { columnName } from '../lib/reconcileSet';
import { codeChoices } from '../lib/resultTable';
import { COLUMN_TYPES, keyFromLabel } from '../lib/sourceSchema';
import { useLicense } from '../lib/useLicense';
import type { CriterionUse, OnMissing, SchemaColumn } from '../types';
import { CellEditor } from './CellEditor';
import { UsageNotice } from './CriteriaBuilder';
import type { LibraryEntry, Pick } from './CriteriaBuilder';
import {
  ModalBody,
  ModalCloseButton,
  ModalContent,
  ModalFooter,
  ModalHeader,
} from './Modal';
import { Select } from './Select';
import { Button } from './ui/button';
import { Dialog, DialogTitle } from './ui/dialog';
import { Field, FieldLabel, FieldTitle } from './ui/field';
import { Input } from './ui/input';

export interface OpenCriterion {
  isNew: boolean;
  item: CriterionItem;
}

/** The criterion to edit, or a new one. */
export const openCriterion = (
  draft: HasCriteria,
  item: CriterionItem | null,
): OpenCriterion =>
  item
    ? { item, isNew: false }
    : { item: { ...newCriterionItem(draft), id: '' }, isNew: true };

const typeLabel = (type: SchemaColumn['type']) =>
  COLUMN_TYPES.find((t) => t.type === type)?.label ?? type;


/**
 * CR-033: one criterion of a draft in its own dialog, saved to the library
 * (an own criterion becomes a library one; the copies in this draft follow,
 * and Rust rewrites the copies in the other saved sets) or kept in this
 * draft only.
 */
export function CriterionEditor<D extends HasCriteria>({
  open,
  draft,
  library,
  columns,
  options,
  sides = null,
  ownLabel,
  ownKey,
  unknownText = 'không xác định (dừng, báo lỗi)',
  onSaved,
  onNotice,
  onError,
  onClose,
  onRemove,
}: {
  open: OpenCriterion;
  draft: D;
  library: LibraryEntry[];
  columns: SchemaColumn[];
  options: OpOption[];
  /** The two files' codes when the input is a reconciliation table; null for a file. */
  sides?: { left: string; right: string } | null;
  /** The choice that keeps it out of the library, e.g. "Chỉ bước này". */
  ownLabel: string;
  /** What is being edited here, left out of "đang dùng ở". */
  ownKey: string | null;
  /** What a blank cell gives when nothing else is chosen. */
  unknownText?: string;
  /** The draft and the library after saving, and where the criterion now is. */
  onSaved: (draft: D, library: LibraryEntry[], saved: Pick) => void;
  onNotice: (text: string | null) => void;
  onError: (cause: unknown) => void;
  onClose: () => void;
  onRemove?: () => void;
}) {
  const id = useId();
  const { isNew } = open;
  const [item, setItem] = useState(open.item);
  // Someone who may only make workflows keeps their own copy.
  const mayShare = useLicense().can('config.criteria.edit');
  const [scope, setScope] = useState<'lib' | 'own'>(
    mayShare && (open.isNew || open.item.lib) ? 'lib' : 'own',
  );
  // Said in the dialog itself: a message in the corner is missed, and the button then looks dead.
  const [problem, setProblem] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [usage, setUsage] = useState<CriterionUse[] | null>(null);
  /** Where library criterion `key` is used, other than here. */
  const usedElsewhere = async (key: string) =>
    (await criterionUsage(key)).filter(
      (u) =>
        u.set_key !== ownKey ||
        // A copied workflow reads the same classification.
        (u.kind === 'CLASSIFICATION' && u.workflows.length > 1),
    );
  useEffect(() => {
    if (open.item.lib) {
      usedElsewhere(open.item.lib).then(setUsage).catch(onError);
    }
  }, [open.item.lib]);

  const save = async () => {
    const wrong = item.label.trim() ? testProblem(item, columns, options) : 'đặt tên tiêu chí.';
    setProblem(wrong && `Chưa ${isNew ? 'thêm' : 'lưu'} được: ${wrong}`);
    if (wrong) {
      return;
    }
    if (scope === 'own') {
      const own = { ...item, lib: '' };
      if (open.isNew) {
        const ids = new Set(draft.criteria.map((c) => c.id));
        const [next, added] = withOwnCriterion(draft, {
          ...own,
          id: keyFromLabel(item.label, ids, MAX_ID_CHARS),
        });
        onSaved(next, library, { set: added });
      } else {
        const criteria = draft.criteria.map((c) => (c.id === item.id ? own : c));
        onSaved({ ...draft, criteria }, library, { set: item.id });
      }
      return;
    }
    const key =
      item.lib ||
      keyFromLabel(item.label, new Set(library.map((l) => l.key)), MAX_ID_CHARS);
    setSaving(true);
    try {
      const done = await saveLibraryCriterion(
        key,
        toCriterionDefinition({ ...item, id: key }),
      );
      const criteria = draft.criteria.map((c) =>
        c.lib === key || (!item.lib && c.id === item.id && !open.isNew)
          ? { ...criterionItem(done.saved.definition), id: c.id, lib: key }
          : c,
      );
      // Classifications no workflow reads are rewritten too but not worth counting.
      const others =
        done.updated.length > 0
          ? (await usedElsewhere(key).catch(() => [])).filter((u) =>
              done.updated.includes(u.set_key),
            )
          : [];
      onNotice(
        [
          others.length > 0 ? `Đã cập nhật ${others.length} bộ khác.` : '',
          done.refused.length > 0
            ? `Không cập nhật: ${done.refused.join('; ')}`
            : '',
        ]
          .filter(Boolean)
          .join(' ') || null,
      );
      onSaved(
        { ...draft, criteria },
        [...library.filter((l) => l.key !== key), done.saved].sort((a, b) =>
          a.key.localeCompare(b.key),
        ),
        { lib: key },
      );
    } catch (cause) {
      setProblem(errorMessage(cause));
    } finally {
      setSaving(false);
    }
  };

  return (
    <CriterionDialog
      criterion={{ isNew: open.isNew, item }}
      columns={columns}
      options={options}
      sides={sides}
      unknownText={unknownText}
      onChange={(next) => {
        setItem(next);
        setProblem(null);
      }}
      problem={problem}
      saving={saving}
      onClose={onClose}
      onDone={() => void save()}
      onRemove={onRemove}
      warning={
        <>
          <Field className='mt-4 max-w-[360px]'>
            <FieldLabel htmlFor={`${id}-scope`}>Dùng cho</FieldLabel>
            <Select
              id={`${id}-scope`}
              value={scope}
              onChange={(event) => setScope(event.target.value as 'lib' | 'own')}
            >
              {mayShare && (
                <option value='lib'>Mọi bộ tiêu chí (thư viện)</option>
              )}
              <option value='own'>{ownLabel}</option>
            </Select>
          </Field>
          {scope === 'lib' && (
            <UsageNotice
              usage={usage}
              warning='Lưu sẽ ghi đè, có thể làm lỗi các quy trình đang dùng.'
            />
          )}
        </>
      }
    />
  );
}

function CriterionRow({
  index,
  criterion: c,
  columns,
  options,
  sides,
  unknownText,
  onChange,
}: {
  index: number;
  criterion: CriterionItem;
  columns: SchemaColumn[];
  options: OpOption[];
  /** The two files' codes when the input is a reconciliation table; null for a file. */
  sides: { left: string; right: string } | null;
  unknownText: string;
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
      {c.raw && (
        <Field>
          <FieldTitle>Phép so</FieldTitle>
          <p className='m-0'>
            {rawText(c.raw, c.column, (key) => {
              const col = columns.find((x) => x.key === key);
              return col ? columnName(col) : key;
            })}
          </p>
          <Button
            variant='outline'
            className='self-start'
            onClick={() => onChange({ ...emptyCell(), column: '', factor: undefined, raw: undefined })}
          >
            Nhập lại phép so
          </Button>
        </Field>
      )}
      {!c.raw && <CellEditor
        cell={c}
        type={column?.type}
        columns={columns}
        options={options}
        label={name}
        left={
          <Select
            aria-label={`Cột của ${name}`}
            value={c.column}
            onChange={(event) => {
              const next = pickTarget(event.target.value, c.op, columns, options);
              const isDate = columns.find((col) => col.key === next.column)?.type === 'DATE_TIME';
              // Dates are not multiplied: a factor left from the column before could not be seen or removed.
              onChange(isDate ? { ...next, factor: undefined } : next);
            }}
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
      />}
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
            <option value='UNKNOWN'>{unknownText}</option>
            <option value='FALSE'>tính là sai</option>
            <option value='TRUE'>tính là đúng</option>
          </Select>
        </Field>
      )}
    </div>
  );
}

/** CR-023 §3.4: one criterion in its own dialog, on a copy; closing drops the changes. */
function CriterionDialog({
  criterion,
  columns,
  options,
  sides,
  unknownText,
  onChange,
  onClose,
  onDone,
  onRemove,
  problem,
  saving,
  warning,
}: {
  criterion: OpenCriterion;
  columns: SchemaColumn[];
  options: OpOption[];
  sides: { left: string; right: string } | null;
  unknownText: string;
  onChange: (item: CriterionItem) => void;
  onClose: () => void;
  onDone: () => void;
  onRemove?: () => void;
  /** Why it was not saved. */
  problem: string | null;
  saving: boolean;
  /** CR-033: shown under the form (where the criterion is used). */
  warning?: ReactNode;
}) {
  const { isNew } = criterion;
  const name = criterion.item.label || 'Tiêu chí 1';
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
            index={0}
            criterion={criterion.item}
            columns={columns}
            options={options}
            sides={sides}
            unknownText={unknownText}
            onChange={(patch) => onChange({ ...criterion.item, ...patch })}
          />
          {warning}
          {problem && (
            <p
              className='mt-4 text-destructive'
              role='alert'
            >
              {problem}
            </p>
          )}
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
            disabled={saving}
            onClick={onDone}
          >
            {isNew ? 'Thêm' : 'Lưu'}
          </Button>
        </ModalFooter>
      </ModalContent>
    </Dialog>
  );
}
