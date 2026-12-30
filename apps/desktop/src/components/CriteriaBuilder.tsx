// CR-033: the "Nếu – thì" editor. Library criteria on the left, dragged (or
// added with +) into the rules; rules as cards in order (top first), each with
// "Thì" / "Ngược lại" branches that may nest other rules; a diagram view.
// A nested rule is its own card right under the rule that holds it; the branch
// only names it. Cards reorder by drag or ↑ / ↓ among the rules of one list.
// Display and editing only: Rust validates and evaluates the saved set.
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import type { ReactNode } from 'react';
import {
  AlertTriangle,
  ArrowDown,
  ArrowLeft,
  ArrowUp,
  Check,
  ChevronDown,
  ChevronRight,
  CircleCheck,
  CornerDownRight,
  CircleX,
  GitBranch,
  GripVertical,
  Pencil,
  Plus,
  Trash2,
  X,
} from 'lucide-react';

import {
  ACTIONS,
  MAX_CONDITIONS,
  MAX_RULES,
  MAX_TARGETS,
  criterionItem,
  criterionSummary,
  moveRule,
  moveRuleTo,
  nestedIds,
  newRuleItem,
  removeRule,
  ruleAndParents,
  ruleSiblings,
  ruleSummary,
  ruleTree,
  withLibraryCriterion,
  withOwnCriterion,
} from '../lib/conditionalDraft';
import type {
  ConditionItem,
  ConditionalDraft,
  CriterionItem,
  RuleItem,
  TargetItem,
} from '../lib/conditionalDraft';
import type { OpOption } from '../lib/cells';
import type {
  CriterionDefinition,
  CriterionUse,
  DefinitionVersion,
  SchemaColumn,
  Severity,
} from '../types';
import { Badge } from './Badge';
import { Button } from './ui/button';
import { Input } from './ui/input';
import { Select, fold } from './Select';
import { Tooltip, TooltipContent, TooltipTrigger } from './ui/tooltip';
import { cn } from '../lib/utils';

export type LibraryEntry = DefinitionVersion<CriterionDefinition>;

const SEVERITY: { value: Severity; label: string }[] = [
  { value: 'ERROR', label: 'Lỗi' },
  { value: 'WARNING', label: 'Cảnh báo' },
  { value: 'INFO', label: 'Thông tin' },
];

/** A criterion picked or dragged: one of the set, or one of the library. */
export type Pick = { set: string } | { lib: string } | { other: number };
type Branch = 'then' | 'elseThen';
const LIB = 'lib:';

/** What can be dropped where: `when:<rule>`, `then:<rule>`, `elseThen:<rule>`. */
/** The "+ Quy tắc" choice that makes a new rule (rule ids never hold a NUL). */
const NEW_RULE = '\u0000new';

/** The nearest box around `node` that scrolls up and down. */
const scrollerOf = (node: HTMLElement | null) => {
  let box = node?.parentElement ?? null;
  while (box && !/(auto|scroll)/.test(getComputedStyle(box).overflowY)) {
    box = box.parentElement;
  }
  return box;
};

const dropAt = (x: number, y: number) =>
  document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-drop]')?.dataset.drop ?? null;

export function CriteriaBuilder({
  draft,
  library,
  others,
  columns,
  options,
  choicesOf,
  canEdit,
  onDraft,
  onEditCriterion,
  onDeleteCriterion,
}: {
  draft: ConditionalDraft;
  library: LibraryEntry[];
  /** CR-033: own criteria of the other saved sets, ready to copy in. */
  others: CriterionItem[];
  columns: SchemaColumn[];
  options: OpOption[];
  choicesOf: (key: string) => { value: string; label: string }[] | null;
  canEdit: boolean;
  onDraft: (draft: ConditionalDraft) => void;
  /** Opens a criterion to edit (`null`: a new library criterion). */
  onEditCriterion: (item: CriterionItem | null) => void;
  /** CR-033 (Q-33.2): asks to delete library criterion `key`. */
  onDeleteCriterion: (key: string) => void;
}) {
  const [view, setView] = useState<'rules' | 'diagram'>('rules');
  const [query, setQuery] = useState('');
  const [focus, setFocus] = useState<string | null>(null);
  const [folded, setFolded] = useState<Set<string>>(new Set());
  const [drag, setDrag] = useState<{ pick: Pick; name: string; x: number; y: number; over: string | null } | null>(
    null,
  );

  /** A rule card being dragged to a new place among its own list. */
  const [ruleDrag, setRuleDrag] = useState<{ id: string; over: string | null } | null>(null);
  /** The rule to bring into view after the next render (a rule just made or nested). */
  const [goTo, setGoTo] = useState<string | null>(null);
  const aside = useRef<HTMLElement>(null);

  // The criteria column sticks to the top of the dialog's scrolling body and is
  // never taller than it, so every card stays in reach to drag in.
  useLayoutEffect(() => {
    const box = aside.current;
    const body = scrollerOf(box);
    if (!box || !body) {
      return;
    }
    const scroller = body;
    const fit = () => {
      const pad = parseFloat(getComputedStyle(scroller).paddingTop) || 0;
      box.style.top = `${-pad}px`;
      box.style.maxHeight = `${scroller.clientHeight}px`;
    };
    fit();
    const watch = new ResizeObserver(fit);
    watch.observe(scroller);
    return () => watch.disconnect();
  }, []);

  useEffect(() => {
    if (!goTo) {
      return;
    }
    const card = document.querySelector<HTMLElement>(`[data-rule-id="${CSS.escape(goTo)}"]`);
    card?.scrollIntoView({ block: 'center', behavior: 'smooth' });
    card?.querySelector<HTMLInputElement>('input')?.focus({ preventScroll: true });
    setGoTo(null);
  }, [goTo]);

  const summary = (c: CriterionItem) => criterionSummary(c, columns, options, choicesOf);
  const known = new Set(columns.map((c) => c.key));
  const nested = nestedIds(draft.rules);
  const top = draft.rules.filter((r) => !nested.has(r.id));
  const tree = ruleTree(draft.rules);
  const numberOf = (id: string) => tree.find((x) => x.rule.id === id)?.number ?? '';

  /** The id in the set of a picked criterion, copying a library one in. */
  const resolve = (current: ConditionalDraft, pick: Pick): [ConditionalDraft, string] => {
    if ('set' in pick) {
      return [current, pick.set];
    }
    if ('other' in pick) {
      const item = others[pick.other];
      return item ? withOwnCriterion(current, item) : [current, ''];
    }
    const entry = library.find((l) => l.key === pick.lib);
    return entry ? withLibraryCriterion(current, pick.lib, entry.definition) : [current, ''];
  };

  const patchRule = (current: ConditionalDraft, id: string, patch: (r: RuleItem) => Partial<RuleItem>) => ({
    ...current,
    rules: current.rules.map((r) => (r.id === id ? { ...r, ...patch(r) } : r)),
  });

  /** Adds a picked criterion as a condition or a branch target of `rule`. */
  const place = (pick: Pick, where: string) => {
    const [zone, ruleId] = where.split(':') as ['when' | Branch, string];
    const [next, id] = resolve(draft, pick);
    if (!id) {
      return;
    }
    onDraft(
      patchRule(next, ruleId, (r) =>
        zone === 'when'
          ? r.when.length < MAX_CONDITIONS
            ? { when: [...r.when, { criterion: id, holds: true, or: false }] }
            : {}
          : r[zone].length < MAX_TARGETS && !r[zone].some((t) => t.criterion === id)
            ? { [zone]: [...r[zone], { criterion: id, action: 'REQUIRE', message: '', otherwiseMessage: '' }] }
            : {},
      ),
    );
    setFocus(ruleId);
  };

  /** "+" on a library card: into the focused rule, or a new rule. */
  const quickAdd = (pick: Pick) => {
    const target = draft.rules.find((r) => r.id === focus) ?? top[top.length - 1];
    if (target) {
      place(pick, `when:${target.id}`);
      return;
    }
    drop(pick, 'new');
  };

  const addRule = () => {
    const rule = { ...newRuleItem(draft), then: [] };
    onDraft({ ...draft, rules: [...draft.rules, rule] });
    setFocus(rule.id);
    setGoTo(rule.id);
  };

  const nestRule = (parent: string, branch: Branch, child: string | null) => {
    let next = draft;
    let id = child;
    if (!id) {
      const rule = { ...newRuleItem(draft), then: [] };
      next = { ...draft, rules: [...draft.rules, rule] };
      id = rule.id;
    }
    const key = branch === 'then' ? 'thenRules' : 'elseRules';
    const nestedId = id;
    onDraft(patchRule(next, parent, (r) => ({ [key]: [...r[key], nestedId] })));
    setFocus(nestedId);
    setGoTo(nestedId);
  };

  /** Drag by the grip: the card takes the place of the card of its list it is dropped on. */
  const ruleOver = (x: number, y: number, id: string) => {
    const over = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-rule-id]')?.dataset.ruleId ?? null;
    return over && over !== id && ruleSiblings(draft.rules, id).includes(over) ? over : null;
  };
  const ruleGrip = (id: string) => ({
    onPointerDown: (event: React.PointerEvent<HTMLElement>) => {
      if (canEdit && event.button === 0) {
        event.currentTarget.setPointerCapture(event.pointerId);
        setRuleDrag({ id, over: null });
      }
    },
    onPointerMove: (event: React.PointerEvent<HTMLElement>) => {
      if (ruleDrag?.id === id) {
        setRuleDrag({ id, over: ruleOver(event.clientX, event.clientY, id) });
        // Near the top or bottom edge the list scrolls, to reach cards out of view.
        const body = scrollerOf(event.currentTarget);
        const edge = body?.getBoundingClientRect();
        if (body && edge) {
          body.scrollTop += event.clientY < edge.top + 40 ? -16 : event.clientY > edge.bottom - 40 ? 16 : 0;
        }
      }
    },
    onPointerUp: (event: React.PointerEvent<HTMLElement>) => {
      const over = ruleDrag?.id === id ? ruleOver(event.clientX, event.clientY, id) : null;
      if (over) {
        onDraft(moveRuleTo(draft, id, over));
      }
      setRuleDrag(null);
    },
    onPointerCancel: () => setRuleDrag(null),
  });

  // The cards of the library column: library criteria, then this set's own.
  // A copy whose library criterion was deleted stays in the set as its own.
  const own = draft.criteria.filter((c) => !c.lib || !library.some((l) => l.key === c.lib));
  const cards: { pick: Pick; item: CriterionItem; own: boolean }[] = [
    ...library.map((l) => ({
      pick: { lib: l.key } as Pick,
      item: draft.criteria.find((c) => c.lib === l.key) ?? {
        ...criterionItem(l.definition),
        lib: l.key,
      },
      own: false,
    })),
    ...own.map((c) => ({ pick: { set: c.id } as Pick, item: c, own: true })),
    ...others
      .map((item, i) => ({ pick: { other: i } as Pick, item, own: true }))
      .filter(({ item }) => !own.some((c) => c.label === item.label && c.column === item.column)),
  ].filter(({ item }) => fold(`${item.label} ${summary(item)}`).includes(fold(query.trim())));

  // The whole card drags; a drag starts after 4 px so its buttons still click.
  // Where in the card it was grabbed, so the card follows the pointer from that spot.
  const press = useRef<{ pick: Pick; name: string; x: number; y: number; dx: number; dy: number; width: number } | null>(
    null,
  );
  const cardDrag = (pick: Pick, name: string, disabled: boolean) => ({
    onPointerDown: (event: React.PointerEvent<HTMLElement>) => {
      const onButton = (event.target as HTMLElement).closest('button:not([data-grip])');
      if (canEdit && !disabled && !onButton && event.button === 0) {
        const box = event.currentTarget.getBoundingClientRect();
        press.current = {
          pick,
          name,
          x: event.clientX,
          y: event.clientY,
          dx: event.clientX - box.left,
          dy: event.clientY - box.top,
          width: box.width,
        };
        event.currentTarget.setPointerCapture(event.pointerId);
      }
    },
    onPointerMove: (event: React.PointerEvent<HTMLElement>) => {
      const start = press.current;
      if (!start) {
        return;
      }
      const moved = Math.abs(event.clientX - start.x) + Math.abs(event.clientY - start.y) > 4;
      if (drag || moved) {
        setDrag({ pick: start.pick, name: start.name, x: event.clientX, y: event.clientY, over: dropAt(event.clientX, event.clientY) });
      }
    },
    onPointerUp: (event: React.PointerEvent<HTMLElement>) => {
      const over = drag ? dropAt(event.clientX, event.clientY) : null;
      if (drag && over) {
        drop(drag.pick, over);
      }
      press.current = null;
      setDrag(null);
    },
    onPointerCancel: () => {
      press.current = null;
      setDrag(null);
    },
  });

  /** A drop: into a zone of a rule, or `new`: a new rule with it as "Nếu". */
  const drop = (pick: Pick, over: string) => {
    if (over !== 'new') {
      place(pick, over);
      return;
    }
    const rule = newRuleItem(draft);
    const [next, id] = resolve({ ...draft, rules: [...draft.rules, { ...rule, then: [] }] }, pick);
    onDraft(patchRule(next, rule.id, () => ({ when: [{ criterion: id, holds: true, or: false }] })));
    setFocus(rule.id);
  };

  const libraryPanel = (
    <aside
      ref={aside}
      className="sticky top-0 z-10 flex min-h-0 flex-col gap-3 self-start rounded-lg border bg-slate-50 p-3"
      aria-label="Thư viện tiêu chí"
    >
      <div className="flex min-h-8 items-center justify-between">
        <strong>Tiêu chí</strong>
        {canEdit && (
          <Button size="xs" variant="outline" onClick={() => onEditCriterion(null)}>
            <Plus /> Mới
          </Button>
        )}
      </div>
      <Input
        type="search"
        aria-label="Tìm tiêu chí"
        placeholder="Tìm…"
        value={query}
        onChange={(event) => setQuery(event.target.value)}
      />
      <ul className="m-0 flex min-h-0 flex-1 list-none flex-col gap-2 overflow-auto p-0">
        {cards.map(({ pick, item, own: isOwn }) => {
          const missing = !!item.column && !known.has(item.column);
          const name = item.label || item.id;
          return (
            <Tooltip key={'lib' in pick ? `lib-${pick.lib}` : 'set' in pick ? `set-${pick.set}` : `other-${pick.other}`} delayDuration={300} disableHoverableContent>
              <TooltipTrigger asChild>
                <li
                  data-testid="library-card"
                  aria-label={name}
                  className={cn(
                    'flex touch-none items-start gap-1 rounded-md border bg-white p-2 select-none',
                    canEdit && !missing && 'cursor-grab hover:border-blue-300 active:cursor-grabbing',
                    missing && 'opacity-60',
                  )}
                  {...cardDrag(pick, name, missing)}
                >
                  <button
                    type="button"
                    data-grip
                    className="cursor-grab touch-none pt-0.5 text-gray-400 hover:text-gray-700"
                    aria-label={`Kéo ${name}`}
                  >
                    <GripVertical className="size-4" />
                  </button>
                  <div className="min-w-0 grow">
                    <div className="flex items-center gap-1">
                      <strong className="truncate text-sm">{name}</strong>
                      {isOwn && <Badge tone="muted">Riêng</Badge>}
                      {missing && (
                        <AlertTriangle className="size-3.5 text-amber-600" aria-label="Bảng vào không có cột này" />
                      )}
                    </div>
                    <span className="muted block truncate text-xs">
                      {summary(item)}
                    </span>
                  </div>
                  {canEdit && (
                    <>
                      {!('other' in pick) && (
                        <Button size="icon-xs" variant="ghost" aria-label={`Sửa ${name}`} onClick={() => onEditCriterion(item)}>
                          <Pencil />
                        </Button>
                      )}
                      {'lib' in pick && (
                        <Button
                          size="icon-xs"
                          variant="ghost"
                          aria-label={`Xóa ${name}`}
                          onClick={() => onDeleteCriterion(pick.lib)}
                        >
                          <Trash2 />
                        </Button>
                      )}
                      <Button
                        size="icon-xs"
                        variant="ghost"
                        aria-label={`Dùng ${name}`}
                        disabled={missing}
                        onClick={() => quickAdd(pick)}
                      >
                        <Plus />
                      </Button>
                    </>
                  )}
                </li>
              </TooltipTrigger>
              <TooltipContent side="right" sideOffset={6} className="max-w-80 text-left wrap-anywhere">
                <strong className="block text-sm">{name}</strong>
                {summary(item)}
                {canEdit && !missing && <span className="mt-1 block opacity-70">Kéo vào Nếu / Thì / Ngược lại</span>}
              </TooltipContent>
            </Tooltip>
          );
        })}
        {cards.length === 0 && <li className="muted text-sm">Chưa có tiêu chí.</li>}
      </ul>
    </aside>
  );

  const ruleBlock = (rule: RuleItem, number: string, depth: number): ReactNode => (
    <RuleBlock
      key={rule.id}
      numberOf={numberOf}
      grip={ruleGrip(rule.id)}
      dragging={ruleDrag?.id === rule.id}
      dropTarget={ruleDrag?.over === rule.id}
      onGoTo={(id) => {
        setFocus(id);
        setGoTo(id);
      }}
      rule={rule}
      number={number}
      depth={depth}
      draft={draft}
      library={library}
      canEdit={canEdit}
      folded={folded.has(rule.id)}
      focused={focus === rule.id}
      dropOver={drag ? (drag.over ?? '') : null}
      onFocus={() => setFocus(rule.id)}
      onFold={() =>
        setFolded((all) => {
          const next = new Set(all);
          if (next.has(rule.id)) {
            next.delete(rule.id);
          } else {
            next.add(rule.id);
          }
          return next;
        })
      }
      onPatch={(patch) => onDraft(patchRule(draft, rule.id, () => patch))}
      onPick={(zone, index, pick) => {
        const [next, id] = resolve(draft, pick);
        onDraft(
          patchRule(next, rule.id, (r) =>
            zone === 'when'
              ? { when: r.when.map((c, i) => (i === index ? { ...c, criterion: id } : c)) }
              : { [zone]: r[zone].map((t, i) => (i === index ? { ...t, criterion: id } : t)) },
          ),
        );
      }}
      onAdd={(zone, pick) => place(pick, `${zone}:${rule.id}`)}
      onNest={(branch, child) => nestRule(rule.id, branch, child)}
      onMove={(step) => onDraft(moveRule(draft, rule.id, step))}
      onRemove={() => onDraft(removeRule(draft, rule.id))}
    />
  );

  return (
    <div
      key={view}
      className={cn(
        'grid min-h-0 gap-6 overflow-x-clip pt-1 duration-300 animate-in fade-in',
        view === 'rules' ? 'grid-cols-[260px_1fr] slide-in-from-left-12' : 'slide-in-from-right-12',
      )}
    >
      {view === 'rules' && libraryPanel}
      <section className="flex min-w-0 flex-col gap-3" aria-label="Quy tắc">
        <div className="flex min-h-8 items-center gap-2">
          {view === 'diagram' && (
            <Button size="sm" variant="outline" aria-label="Về danh sách quy tắc" onClick={() => setView('rules')}>
              <ArrowLeft /> Quy tắc
            </Button>
          )}
          <strong>{view === 'rules' ? 'Quy tắc' : 'Sơ đồ'}</strong>
          <span className="muted text-xs">{top.length > 1 ? 'trên xét trước' : ''}</span>
          <span className="grow" />
          {view === 'rules' ? (
            <Button
              size="sm"
              variant="outline"
              aria-label="Xem sơ đồ"
              disabled={draft.rules.length === 0}
              onClick={() => setView('diagram')}
            >
              <GitBranch /> Sơ đồ
            </Button>
          ) : null}
        </div>

        {view === 'diagram' ? (
          <RuleDiagram draft={draft} />
        ) : (
          <>
            {tree.map(({ rule, number, depth }) => ruleBlock(rule, number, depth))}
            {canEdit && draft.rules.length < MAX_RULES && (
              <div
                data-drop="new"
                data-testid="new-rule-drop"
                className={cn(
                  'flex flex-col gap-2 rounded-md',
                  drag && 'outline-2 outline-offset-2 outline-blue-300 outline-dashed',
                  drag?.over === 'new' && 'bg-blue-50 outline-blue-500',
                )}
              >
                {(draft.rules.length === 0 || drag) && (
                  <p className="muted m-0 text-center text-sm">Thả vào đây: quy tắc mới.</p>
                )}
                <Button variant="outline" className="border-dashed" onClick={addRule}>
                  <Plus /> Thêm quy tắc
                </Button>
              </div>
            )}
          </>
        )}
      </section>

      {/* In <body>: inside the dialog a transform would move a fixed box away from the pointer. */}
      {drag &&
        createPortal(
          <div
            className="pointer-events-none fixed z-[1000] truncate rounded-md border border-blue-400 bg-white px-2 py-2 text-sm font-semibold opacity-90 shadow-lg"
            style={{
              left: drag.x - (press.current?.dx ?? 0),
              top: drag.y - (press.current?.dy ?? 0),
              width: press.current?.width,
            }}
          >
            {drag.name}
          </div>,
          document.body,
        )}
    </div>
  );
}

/** Picks one of the criteria here, or a library one not copied in yet. */
function CriterionPicker({
  value,
  label,
  criteria,
  library,
  canEdit,
  onChange,
}: {
  value: string;
  label: string;
  criteria: CriterionItem[];
  library: LibraryEntry[];
  canEdit: boolean;
  onChange: (pick: Pick) => void;
}) {
  return (
    <Select
      aria-label={label}
      value={value}
      className="h-8 min-w-[150px] flex-1"
      disabled={!canEdit}
      onChange={(event) => {
        const v = event.target.value;
        onChange(v.startsWith(LIB) ? { lib: v.slice(LIB.length) } : { set: v });
      }}
    >
      <option value="">Chọn tiêu chí</option>
      {criteria.map((c) => (
        <option key={c.id} value={c.id}>
          {c.label || c.id}
        </option>
      ))}
      {library
        .filter((l) => !criteria.some((c) => c.lib === l.key))
        .map((l) => (
          <option key={l.key} value={`${LIB}${l.key}`}>
            {l.definition.label ?? l.key}
          </option>
        ))}
    </Select>
  );
}

/** The conditions of a rule's "Nếu", or of a class (CR-044 §5), joined by VÀ / HOẶC. */
export function Conditions({
  when,
  title,
  criteria,
  library,
  canEdit,
  onChange,
  onPick,
  onAdd,
  onEdit,
}: {
  when: ConditionItem[];
  title: string;
  criteria: CriterionItem[];
  library: LibraryEntry[];
  canEdit: boolean;
  onChange: (when: ConditionItem[]) => void;
  onPick: (index: number, pick: Pick) => void;
  onAdd: (pick: Pick) => void;
  /** A pencil on each condition, where no list of criteria is beside it. */
  onEdit?: (item: CriterionItem) => void;
}) {
  return (
    <>
      <div className="flex flex-col gap-1.5">
        {when.map((c, i) => (
          <div key={i} className="flex flex-wrap items-center gap-1.5" data-testid="condition">
            {i > 0 ? (
              <Select
                aria-label={`Nối điều kiện ${i + 1} · ${title}`}
                className="h-8 w-[84px]"
                value={c.or ? 'or' : 'and'}
                disabled={!canEdit}
                onChange={(event) =>
                  onChange(when.map((x, j) => (j === i ? { ...x, or: event.target.value === 'or' } : x)))
                }
              >
                <option value="and">VÀ</option>
                <option value="or">HOẶC</option>
              </Select>
            ) : null}
            <CriterionPicker
              value={c.criterion}
              label={`Điều kiện ${i + 1} · ${title}`}
              criteria={criteria}
              library={library}
              canEdit={canEdit}
              onChange={(pick) => onPick(i, pick)}
            />
            <TruthToggle
              label={`Đúng / sai ${i + 1} · ${title}`}
              holds={c.holds}
              words={['đúng', 'sai']}
              disabled={!canEdit}
              onToggle={() =>
                onChange(when.map((x, j) => (j === i ? { ...x, holds: !x.holds } : x)))
              }
            />
            {canEdit && onEdit && criteria.some((x) => x.id === c.criterion) && (
              <Button
                size="icon-xs"
                variant="ghost"
                aria-label={`Sửa tiêu chí ${i + 1} · ${title}`}
                onClick={() => onEdit(criteria.find((x) => x.id === c.criterion)!)}
              >
                <Pencil />
              </Button>
            )}
            {canEdit && (
              <Button
                size="icon-xs"
                variant="ghost"
                aria-label={`Bỏ điều kiện ${i + 1} · ${title}`}
                onClick={() => onChange(when.filter((_, j) => j !== i))}
              >
                <X />
              </Button>
            )}
          </div>
        ))}
      </div>
      {canEdit && when.length < MAX_CONDITIONS && (
        <Button
          size="xs"
          variant="ghost"
          className="mt-1.5"
          disabled={criteria.length + library.length === 0}
          onClick={() => {
            const first = criteria[0];
            onAdd(first ? { set: first.id } : { lib: library[0].key });
          }}
        >
          <Plus /> Điều kiện
        </Button>
      )}
    </>
  );
}

/** One rule card; a branch names the rules nested in it, each its own card below. */
function RuleBlock({
  rule,
  numberOf,
  grip,
  dragging,
  dropTarget,
  onGoTo,
  number,
  depth,
  draft,
  library,
  canEdit,
  folded,
  focused,
  dropOver,
  onFocus,
  onFold,
  onPatch,
  onPick,
  onAdd,
  onNest,
  onMove,
  onRemove,
}: {
  rule: RuleItem;
  numberOf: (id: string) => string;
  grip: Record<string, (event: React.PointerEvent<HTMLElement>) => void>;
  dragging: boolean;
  dropTarget: boolean;
  onGoTo: (id: string) => void;
  number: string;
  depth: number;
  draft: ConditionalDraft;
  library: LibraryEntry[];
  canEdit: boolean;
  folded: boolean;
  focused: boolean;
  dropOver: string | null;
  onFocus: () => void;
  onFold: () => void;
  onPatch: (patch: Partial<RuleItem>) => void;
  onPick: (zone: 'when' | Branch, index: number, pick: Pick) => void;
  onAdd: (zone: 'when' | Branch, pick: Pick) => void;
  onNest: (branch: Branch, child: string | null) => void;
  onMove: (step: -1 | 1) => void;
  onRemove: () => void;
}) {
  const title = rule.name || `Quy tắc ${number}`;
  const nested = nestedIds(draft.rules);
  const blocked = ruleAndParents(draft.rules, rule.id);
  const free = draft.rules.filter((r) => !nested.has(r.id) && !blocked.has(r.id));

  const picker = (value: string, label: string, onChange: (pick: Pick) => void) => (
    <CriterionPicker
      value={value}
      label={label}
      criteria={draft.criteria}
      library={library}
      canEdit={canEdit}
      onChange={onChange}
    />
  );

  const zone = (name: string) =>
    cn(
      'rounded-md border p-2',
      dropOver !== null && 'outline-2 outline-offset-1 outline-blue-300 outline-dashed',
      dropOver === `${name}:${rule.id}` && 'ring-2 ring-blue-500 outline-none',
    );

  const branch = (key: Branch) => {
    const isElse = key === 'elseThen';
    const targets = rule[key];
    const children = isElse ? rule.elseRules : rule.thenRules;
    const disabled = isElse && rule.when.length === 0;
    return (
      <div
        data-drop={disabled ? undefined : `${key}:${rule.id}`}
        data-testid={isElse ? 'else-branch' : 'then-branch'}
        className={cn(zone(key), isElse ? 'border-red-200 bg-red-50/50' : 'border-green-200 bg-green-50/50')}
      >
        <div className="mb-1 flex items-center gap-1 text-sm font-semibold">
          {isElse ? <CircleX className="size-4 text-red-600" /> : <CircleCheck className="size-4 text-green-600" />}
          {isElse ? 'Ngược lại' : 'Thì'}
          {disabled && <span className="muted text-xs font-normal">(cần “Nếu”)</span>}
        </div>
        <div className="flex flex-col gap-1.5">
          {targets.map((t, i) => (
            <TargetRow
              key={i}
              target={t}
              label={`${isElse ? 'Ngược lại' : 'Thì'} ${i + 1} · ${title}`}
              picker={picker(t.criterion, `Tiêu chí ${isElse ? 'ngược lại' : 'thì'} ${i + 1} · ${title}`, (pick) =>
                onPick(key, i, pick),
              )}
              canEdit={canEdit}
              legacyOtherwise={!isElse && rule.otherwise}
              onChange={(patch) => onPatch({ [key]: targets.map((x, j) => (j === i ? { ...x, ...patch } : x)) })}
              onRemove={() => onPatch({ [key]: targets.filter((_, j) => j !== i) })}
            />
          ))}
          {children.map((child) => (
            <div key={child} data-testid="nested-rule" className="flex items-center gap-1 rounded-md border bg-white px-2 py-1 text-sm">
              <CornerDownRight className="size-3.5 shrink-0 text-gray-400" aria-hidden />
              <button type="button" className="link-button min-w-0 flex-initial! text-left wrap-anywhere" onClick={() => onGoTo(child)}>
                {(() => {
                  const found = draft.rules.find((r) => r.id === child);
                  return `Quy tắc ${numberOf(child)}${found?.name ? ` · ${found.name}` : ''}`;
                })()}
              </button>
              <span className="grow" />
              {canEdit && (
                <Button
                  size="icon-xs"
                  variant="ghost"
                  aria-label="Bỏ lồng"
                  title="Bỏ lồng (thành quy tắc riêng)"
                  onClick={() =>
                    onPatch(
                      isElse
                        ? { elseRules: rule.elseRules.filter((x) => x !== child) }
                        : { thenRules: rule.thenRules.filter((x) => x !== child) },
                    )
                  }
                >
                  <X />
                </Button>
              )}
            </div>
          ))}
        </div>
        {canEdit && !disabled && (
          <div className="mt-1.5 flex flex-wrap gap-1">
            <Button
              size="xs"
              variant="ghost"
              disabled={targets.length >= MAX_TARGETS || draft.criteria.length + library.length === 0}
              onClick={() => {
                const first = draft.criteria[0];
                onAdd(key, first ? { set: first.id } : { lib: library[0].key });
              }}
            >
              <Plus /> Tiêu chí
            </Button>
            <Select
              aria-label={`Thêm quy tắc vào ${isElse ? 'Ngược lại' : 'Thì'} · ${title}`}
              className="h-7 w-auto min-w-[130px] border-dashed text-xs"
              value=""
              onChange={(event) => {
                const v = event.target.value;
                if (v) {
                  onNest(key, v === NEW_RULE ? null : v);
                }
              }}
            >
              <option value="">+ Quy tắc</option>
              <option value={NEW_RULE}>Quy tắc mới</option>
              {free.map((r) => (
                <option key={r.id} value={r.id}>
                  {`${numberOf(r.id)} · ${r.name || `Quy tắc ${numberOf(r.id)}`}`}
                </option>
              ))}
            </Select>
          </div>
        )}
      </div>
    );
  };

  return (
    <article
      data-testid="rule"
      data-rule-id={rule.id}
      aria-label={title}
      onFocusCapture={onFocus}
      onPointerDown={onFocus}
      style={{ marginLeft: depth * 28 }}
      className={cn(
        'flex flex-col gap-2 rounded-lg border bg-white p-3 transition-shadow',
        focused && 'border-blue-400',
        depth > 0 && 'border-l-4 border-l-slate-300',
        dragging && 'opacity-60',
        dropTarget && 'ring-2 ring-blue-500',
      )}
    >
      <header className="flex items-center gap-2">
        {canEdit && (
          <button
            type="button"
            className="cursor-grab touch-none text-gray-400 hover:text-gray-700 active:cursor-grabbing"
            aria-label={`Kéo ${title}`}
            title="Kéo để đổi thứ tự (trên xét trước)"
            {...grip}
          >
            <GripVertical className="size-4" />
          </button>
        )}
        <span className="flex size-6 shrink-0 items-center justify-center rounded-full bg-primary text-xs text-white">
          {number}
        </span>
        <Input
          aria-label={`Tên quy tắc ${number}`}
          className="h-8 grow border-transparent font-semibold shadow-none hover:border-input"
          value={rule.name}
          maxLength={80}
          disabled={!canEdit}
          placeholder={`Quy tắc ${number}`}
          onChange={(event) => onPatch({ name: event.target.value })}
        />
        <Select
          aria-label={`Mức độ của ${title}`}
          className="h-8 w-[120px]"
          value={rule.severity}
          disabled={!canEdit}
          onChange={(event) => onPatch({ severity: event.target.value as Severity | '' })}
        >
          <option value="">Mức độ…</option>
          {SEVERITY.map((s) => (
            <option key={s.value} value={s.value}>
              {s.label}
            </option>
          ))}
        </Select>
        {canEdit && (
          <>
            <Button size="icon-xs" variant="ghost" aria-label={`Đưa ${title} lên`} onClick={() => onMove(-1)}>
              <ArrowUp />
            </Button>
            <Button size="icon-xs" variant="ghost" aria-label={`Đưa ${title} xuống`} onClick={() => onMove(1)}>
              <ArrowDown />
            </Button>
          </>
        )}
        <Button size="icon-xs" variant="ghost" aria-label={folded ? `Mở ${title}` : `Thu ${title}`} onClick={onFold}>
          {folded ? <ChevronRight /> : <ChevronDown />}
        </Button>
        {canEdit && (
          <Button size="icon-xs" variant="ghost" aria-label={`Xóa ${title}`} onClick={onRemove}>
            <Trash2 className="text-red-600" />
          </Button>
        )}
      </header>

      {folded ? (
        <span className="muted text-sm">{ruleSummary(rule, draft.criteria, draft.rules)}</span>
      ) : (
        <>
          <div data-drop={`when:${rule.id}`} data-testid="when" className={cn(zone('when'), 'border-blue-200 bg-blue-50/50')}>
            <div className="mb-1 text-sm font-semibold">Nếu</div>
            {rule.when.length === 0 && <span className="muted text-xs">Luôn áp dụng</span>}
            <Conditions
              when={rule.when}
              title={title}
              criteria={draft.criteria}
              library={library}
              canEdit={canEdit}
              onChange={(when) => onPatch({ when, otherwise: when.length > 0 && rule.otherwise })}
              onPick={(index, pick) => onPick('when', index, pick)}
              onAdd={(pick) => onAdd('when', pick)}
            />
          </div>
          <div className="grid grid-cols-[repeat(auto-fit,minmax(260px,1fr))] gap-2">
            {branch('then')}
            {branch('elseThen')}
          </div>
          {rule.otherwise && (
            <label className="flex items-center gap-2 text-xs">
              <input type="checkbox" checked onChange={() => onPatch({ otherwise: false })} />
              Ngược lại kiểu cũ (đổi phải đúng ↔ phải sai)
            </label>
          )}
        </>
      )}
    </article>
  );
}

function TargetRow({
  target,
  label,
  picker,
  canEdit,
  legacyOtherwise,
  onChange,
  onRemove,
}: {
  target: TargetItem;
  label: string;
  picker: ReactNode;
  canEdit: boolean;
  legacyOtherwise: boolean;
  onChange: (patch: Partial<TargetItem>) => void;
  onRemove: () => void;
}) {
  return (
    <div className="flex flex-col gap-1 rounded border bg-white p-1.5" data-testid="target">
      <div className="flex flex-wrap items-center gap-1">
        {picker}
        {target.action === 'OPTIONAL' ? (
          <Select
            aria-label={`Yêu cầu · ${label}`}
            className="h-8 w-[124px]"
            value={target.action}
            disabled={!canEdit}
            onChange={(event) => onChange({ action: event.target.value as TargetItem['action'] })}
          >
            {ACTIONS.map((a) => (
              <option key={a.value} value={a.value}>
                {a.label}
              </option>
            ))}
          </Select>
        ) : (
          <TruthToggle
            label={`Yêu cầu · ${label}`}
            holds={target.action === 'REQUIRE'}
            words={['phải đúng', 'phải sai']}
            value={target.action}
            disabled={!canEdit}
            onToggle={() => onChange({ action: target.action === 'REQUIRE' ? 'FORBID' : 'REQUIRE' })}
          />
        )}
        {canEdit && (
          <Button size="icon-xs" variant="ghost" aria-label={`Bỏ · ${label}`} onClick={onRemove}>
            <X />
          </Button>
        )}
      </div>
      {target.action !== 'OPTIONAL' && (
        <Input
          aria-label={`Câu báo · ${label}`}
          className="h-8 text-sm"
          value={target.message}
          maxLength={300}
          disabled={!canEdit}
          placeholder="Câu báo (trống: tự ghi theo quy tắc)"
          onChange={(event) => onChange({ message: event.target.value })}
        />
      )}
      {legacyOtherwise && target.action !== 'OPTIONAL' && (
        <Input
          aria-label={`Câu báo ngược lại · ${label}`}
          className="h-8 text-sm"
          value={target.otherwiseMessage}
          maxLength={300}
          disabled={!canEdit}
          placeholder="Câu báo khi ngược lại (trống: tự ghi)"
          onChange={(event) => onChange({ otherwiseMessage: event.target.value })}
        />
      )}
    </div>
  );
}

/** CR-033: the rules as a flowchart, Nếu → Đúng / Sai → what is checked; display only. */
export function RuleDiagram({ draft }: { draft: ConditionalDraft }) {
  const nested = nestedIds(draft.rules);
  const label = (id: string) => draft.criteria.find((c) => c.id === id)?.label || id;
  const actionWord = (a: TargetItem['action']) => ACTIONS.find((x) => x.value === a)?.label ?? a;

  const node = (rule: RuleItem, number: string, seen: Set<string>): ReactNode => {
    const severity = SEVERITY.find((x) => x.value === rule.severity)?.label ?? 'Chưa chọn mức';
    const branch = (isElse: boolean) => {
      const targets = isElse ? rule.elseThen : rule.then;
      const children = isElse ? rule.elseRules : rule.thenRules;
      const tone = isElse ? 'border-red-200 bg-red-50/60' : 'border-green-200 bg-green-50/60';
      return (
        <div className="flex min-w-0 flex-col items-stretch">
          <div className={cn('mx-auto h-3 w-0.5', isElse ? 'bg-red-300' : 'bg-green-300')} />
          <span
            className={cn(
              'mx-auto flex items-center gap-1 rounded-full border px-2 py-0.5 text-xs font-semibold',
              isElse ? 'border-red-200 text-red-700' : 'border-green-200 text-green-700',
            )}
          >
            {isElse ? <CircleX className="size-3.5" /> : <CircleCheck className="size-3.5" />}
            {isElse ? 'Sai' : 'Đúng'}
          </span>
          <div className="mx-auto h-3 w-0.5 bg-slate-300" />
          <div className={cn('flex flex-col gap-2 rounded-lg border p-2', tone)}>
            {targets.length + children.length === 0 && <span className="muted text-xs">Không kiểm tra thêm</span>}
            {targets.map((t, i) => (
              <div key={i} className="rounded-md border bg-white px-2 py-1 text-xs" data-testid="diagram-target">
                <div>
                  Kiểm tra <strong>{label(t.criterion)}</strong>{' '}
                  {t.action === 'OPTIONAL' ? actionWord(t.action) : <TruthIcon holds={t.action === 'REQUIRE'} />}
                </div>
                <div className="muted">
                  Không đạt → {severity}
                  {t.message ? `: “${t.message}”` : ': câu tự ghi'}
                </div>
              </div>
            ))}
            {children.map((id, i) => {
              const child = draft.rules.find((r) => r.id === id);
              return child && !seen.has(id) ? (
                <div key={id}>{node(child, `${number}.${i + 1}`, new Set([...seen, id]))}</div>
              ) : null;
            })}
          </div>
        </div>
      );
    };
    const when =
      rule.when.length === 0 ? (
        'Luôn'
      ) : (
        rule.when.map((c, i) => (
          <span key={i}>
            {i > 0 && <em className="px-1 not-italic text-slate-500">{c.or ? 'HOẶC' : 'VÀ'}</em>}
            <strong>{label(c.criterion)}</strong> <TruthIcon holds={c.holds} />
          </span>
        ))
      );
    return (
      <div className="flex flex-col rounded-lg border bg-white p-3 shadow-xs" data-testid="diagram-node">
        <div className="flex items-center gap-2">
          <span className="flex size-5 shrink-0 items-center justify-center rounded-full bg-primary text-[10px] text-white">
            {number}
          </span>
          <strong className="truncate text-sm">{rule.name || `Quy tắc ${number}`}</strong>
          <Badge tone="muted">{severity}</Badge>
        </div>
        <div className="mx-auto mt-2 max-w-full rounded-md border border-blue-200 bg-blue-50 px-3 py-1.5 text-center text-sm">
          <span className="text-blue-700">Nếu</span> {when}
        </div>
        <div className="mx-auto h-3 w-0.5 bg-slate-300" />
        <div className="mx-[25%] h-0.5 bg-slate-300" />
        <div className="grid grid-cols-2 gap-3">
          {branch(false)}
          {branch(true)}
        </div>
      </div>
    );
  };

  const top = draft.rules.filter((r) => !nested.has(r.id));
  return (
    <div className="flex flex-col gap-1" aria-label="Sơ đồ quy tắc">
      {top.map((rule, i) => (
        <div key={rule.id} className="flex flex-col items-stretch gap-1">
          {i > 0 && <ArrowDown className="mx-auto size-5 text-slate-400" aria-label="rồi" />}
          {node(rule, String(i + 1), new Set([rule.id]))}
        </div>
      ))}
    </div>
  );
}

/**
 * CR-033 (Q-33.2): where a library criterion is used, in one line, with the
 * sets and workflows under "Chi tiết". Nothing when it is used nowhere.
 */
export function UsageNotice({ usage, warning }: { usage: CriterionUse[] | null; warning: string }) {
  const [open, setOpen] = useState(false);
  if (!usage || usage.length === 0) {
    return null;
  }
  const sets = usage.filter((u) => u.kind !== 'CLASSIFICATION').length;
  const workflows = new Set(usage.flatMap((u) => u.workflows.map((w) => w.key)));
  return (
    <div role="alert" data-testid="usage-notice" className="rounded-md border border-amber-300 bg-amber-50 p-2 text-sm">
      <div className="flex items-start gap-2">
        <AlertTriangle className="mt-0.5 size-4 shrink-0 text-amber-600" />
        <span className="grow">
          {warning} Đang dùng ở {sets} bộ tiêu chí,{usage.length > sets && ` ${usage.length - sets} bước Phân loại,`}{' '}
          {workflows.size} quy trình.
        </span>
        <Button size="xs" variant="ghost" aria-expanded={open} onClick={() => setOpen(!open)}>
          Chi tiết
        </Button>
      </div>
      {open && (
        <ul className="mt-1 ml-6 list-disc">
          {usage.map((u) => (
            <li key={u.set_key}>
              <strong>{u.set_name}</strong>
              {u.workflows.length > 0 ? (
                <span>
                  {' — '}
                  {u.workflows.map((w) => `${w.name} (v${w.versions.join(', v')})`).join('; ')}
                </span>
              ) : (
                <span className="muted"> — chưa có quy trình</span>
              )}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

/** CR-033: "đúng" as a green tick, "sai" as a red X; the word stays for screen readers. */
export function TruthIcon({ holds }: { holds: boolean }) {
  return holds ? (
    <Check className="inline size-4 align-text-bottom text-green-600" strokeWidth={3} aria-label="đúng" />
  ) : (
    <X className="inline size-4 align-text-bottom text-red-600" strokeWidth={3} aria-label="sai" />
  );
}

/** A đúng / sai switch drawn as the icon; a click flips it. */
function TruthToggle({
  label,
  holds,
  words,
  value,
  disabled,
  onToggle,
}: {
  label: string;
  holds: boolean;
  words: [string, string];
  value?: string;
  disabled: boolean;
  onToggle: () => void;
}) {
  const word = holds ? words[0] : words[1];
  return (
    <Button
      size="sm"
      variant="outline"
      className={cn('size-8 p-0', holds ? 'border-green-300 bg-green-50' : 'border-red-300 bg-red-50')}
      aria-label={label}
      aria-description={word}
      title={`${word} — bấm để đổi`}
      data-value={value ?? (holds ? 'yes' : 'no')}
      disabled={disabled}
      onClick={onToggle}
    >
      <TruthIcon holds={holds} />
    </Button>
  );
}
