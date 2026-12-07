import { useEffect, useRef, useState } from "react";

import {
  chooseWorkbook,
  listCriteriaSets,
  listReconcileSets,
  listSourceSchemas,
  previewCriteria,
  reconcileTableColumns,
  saveCriteriaSet,
} from "../api";
import { fileName, formatNumber } from "../lib/format";
import type { Tone } from "../lib/format";
import { messageLines } from "../lib/mapping";
import {
  GROUP_TESTS,
  MAX_RULES,
  criteriaProblems,
  emptyCriteriaDraft,
  fromCriteriaDefinition,
  needsQuantifier,
  newCriterion,
  newRule,
  operandOf,
  outcomesFor,
  pickTarget,
  suggestedSeverity,
  targetOf,
  testsFor,
  toCriteriaDefinition,
  TESTS,
  usableGroups,
} from "../lib/criteriaSet";
import type { CriteriaDraft, CriterionDraft, RuleDraft } from "../lib/criteriaSet";
import { columnName } from "../lib/reconcileSet";
import { emptyPrefixTable } from "../lib/staffPrefix";
import { checkItemFromPreview } from "../lib/resultTable";
import { COLUMN_TYPES, keyFromLabel } from "../lib/sourceSchema";
import type {
  CheckInput,
  CheckPreview,
  CriteriaOp,
  CriteriaSetDefinition,
  DefinitionVersion,
  OnMissing,
  Quantifier,
  ReconcileSetDefinition,
  SchemaColumn,
  Severity,
  SourceSchemaDefinition,
} from "../types";
import { Badge } from "./Badge";
import { Select } from "./Select";
import { CheckResultTable } from "./ResultTable";
import { StaffPrefixTable } from "./StaffPrefixTable";
import { TableIssues } from "./TableIssues";

type Saved = DefinitionVersion<CriteriaSetDefinition>;

/** What the check step reads, from the canvas connections. */
export type CheckSource =
  | { kind: "FILE"; schemaKey: string }
  | { kind: "RECONCILE"; setKey: string; leftSchemaKey: string; rightSchemaKey: string };

const SEVERITY: { value: Severity; label: string; tone: Tone }[] = [
  { value: "ERROR", label: "Lỗi", tone: "danger" },
  { value: "WARNING", label: "Cảnh báo", tone: "amber" },
  { value: "INFO", label: "Thông tin", tone: "accent" },
];

/** A preview with the definition it ran (the draft may change afterwards). */
type Previewed = CheckPreview & { definition: CriteriaSetDefinition };

const typeLabel = (type: SchemaColumn["type"]) => COLUMN_TYPES.find((t) => t.type === type)?.label ?? type;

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
  const [busy, setBusy] = useState<"preview" | "saving" | null>(null);
  const [errors, setErrors] = useState<string[] | null>(null);
  const close = useRef<HTMLButtonElement>(null);
  const onReconcile = source?.kind === "RECONCILE";
  // The editor builds `source` on every render; reload only when it really changes.
  const sourceKey = JSON.stringify(source);

  useEffect(() => {
    close.current?.focus();
    const load = async () => {
      const [allSets, allSchemas, reconcileSets] = await Promise.all([
        listCriteriaSets(),
        listSourceSchemas(),
        source?.kind === "RECONCILE" ? listReconcileSets() : Promise.resolve([]),
      ]);
      setSets(allSets);
      const schema = (key: string) => allSchemas.find((s) => s.key === key);
      let found: SchemaColumn[] = [];
      let groupKey: string[] = [];
      if (source?.kind === "FILE") {
        const file = schema(source.schemaKey);
        if (file) {
          setSchemas({ file: file.definition });
          found = file.columns ?? file.definition.columns;
          groupKey = file.definition.group_key;
          setOrderColumns(file.orderColumns?.length ? file.orderColumns : null);
        }
      } else if (source?.kind === "RECONCILE") {
        const set = reconcileSets.find((s) => s.key === source.setKey);
        const left = schema(source.leftSchemaKey);
        const right = schema(source.rightSchemaKey);
        if (set && left && right) {
          setSchemas({ left: left.definition, right: right.definition, set: set.definition });
          found = await reconcileTableColumns(set.definition, left.definition);
        }
      }
      setColumns(found);
      const current = allSets.find((s) => s.key === criteriaKey);
      if (current) {
        setDraft(fromCriteriaDefinition(current.key, current.definition));
        setSuggest(false);
        setKeyTouched(true);
        setExistingKey(current.key);
      } else {
        setDraft(emptyCriteriaDraft(groupKey));
      }
    };
    load().catch((cause) => setErrors(messageLines(cause)));
  }, [criteriaKey, sourceKey]);

  const cols = (draft.table === "ORDER" && orderColumns) || columns || [];
  // WF-090: column groups of the file schema; a reconciliation table has none.
  const groups = (!onReconcile && schemas.file?.column_groups) || [];
  const offeredGroups = usableGroups(groups, cols);
  const problems = columns && columns.length > 0 ? criteriaProblems(draft, cols, groups) : [];
  const ready = cols.length > 0;
  const groupValue = new Set(cols.filter((c) => c.group_value).map((c) => c.key));

  const update = (patch: Partial<CriteriaDraft>) => {
    setDraft((current) => ({ ...current, ...patch }));
    setPreview(null);
  };
  const setCriterion = (index: number, patch: Partial<CriterionDraft>) =>
    update({ criteria: draft.criteria.map((c, i) => (i === index ? { ...c, ...patch } : c)) });

  const setRule = (index: number, patch: Partial<RuleDraft>) =>
    update({ rules: draft.rules.map((r, i) => (i === index ? { ...r, ...patch } : r)) });

  const pick = (key: string) => {
    const chosen = sets?.find((s) => s.key === key);
    setErrors(null);
    setPreview(null);
    if (chosen) {
      setDraft(fromCriteriaDefinition(chosen.key, chosen.definition));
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

  const setCombination = (combination: CriteriaDraft["combination"]) =>
    update(suggest ? { combination, severity: suggestedSeverity(combination) } : { combination });

  // WF-105: a prefix table checks each row; its message is the "không đủ dữ liệu" text.
  const setPrefixMode = (on: boolean) =>
    update(
      on
        ? {
            prefixTable: draft.prefixTable ?? emptyPrefixTable(),
            grain: "ROW",
            message: draft.message || "Dữ liệu chưa đủ để kết luận — cần xác minh với chứng từ nguồn",
          }
        : { prefixTable: null },
    );

  const toggleSuggest = (on: boolean) => {
    setSuggest(on);
    update({ severity: on ? suggestedSeverity(draft.combination) : {} });
  };

  const choose = async (index: number) => {
    const path = await chooseWorkbook("excel");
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
            kind: "RECONCILE",
            left: { path: paths[0], schema: schemas.left },
            right: { path: paths[1], schema: schemas.right },
            set: schemas.set,
          }
        : null;
    }
    return schemas.file && paths[0] ? { kind: "FILE", source: { path: paths[0], schema: schemas.file } } : null;
  };

  const runPreview = async () => {
    const chosen = input();
    if (!chosen) {
      return;
    }
    setBusy("preview");
    try {
      const definition = toCriteriaDefinition(draft, cols, groups);
      const result = await previewCriteria(chosen, definition);
      // WF-105: a prefix table's results name the rules it compiles into.
      const shown: CriteriaSetDefinition = result.rules
        ? { ...definition, combination: { kind: "RULES", rules: result.rules } }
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
    setBusy("saving");
    try {
      const result = await saveCriteriaSet(draft.key.trim(), toCriteriaDefinition(draft, cols, groups), null);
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

  const fileLabels = onReconcile
    ? [`Tệp mẫu ${schemas.left?.code ?? "trái"}…`, `Tệp mẫu ${schemas.right?.code ?? "phải"}…`]
    : [`Tệp mẫu ${schemas.file?.code ?? ""}…`];

  return (
    <div className={embedded ? "settings-embed" : "wf-modal-layer"}>
      <div
        className={embedded ? "settings-embed-inner" : "wf-modal wf-modal-wide"}
        role={embedded ? undefined : "dialog"}
        aria-modal={embedded ? undefined : true}
        aria-labelledby={embedded ? undefined : "wf-criteria-title"}
        onKeyDown={
          embedded
            ? undefined
            : (event) => {
                event.stopPropagation();
                if (event.key === "Escape") {
                  event.preventDefault();
                  onClose();
                }
              }
        }
      >
        {!embedded && <header className="wf-modal-head">
          <div>
            <p className="eyebrow">Bộ tiêu chí kiểm tra</p>
            <h3 id="wf-criteria-title">{stepTitle}</h3>
          </div>
          <button ref={close} type="button" className="wf-close" aria-label="Đóng bộ tiêu chí" onClick={onClose}>
            ×
          </button>
        </header>}

        <div className="wf-modal-body">
          {!columns && !errors && <p className="muted">Đang tải…</p>}

          {columns && !ready && (
            <div className="notice" role="status">
              Nối bước này với <strong>một</strong> Tệp Excel đã khai báo cột, hoặc với một bước Đối soát đã có cấu
              hình, trước.
            </div>
          )}

          {sets && ready && (
            <>
              <p className="finding-sub">
                {onReconcile
                  ? `Đọc bảng đối soát ${schemas.set?.name ?? ""} (chỉ đọc, không sửa bảng).`
                  : `Đọc tệp ${schemas.file?.name ?? ""} (${schemas.file?.code ?? ""}).`}
              </p>
              {!onReconcile && orderColumns && (
                <fieldset className="schema-modes reconcile-aggregation">
                  <legend className="aside-label">Bảng của tệp</legend>
                  {(
                    [
                      ["LINE", "Bảng theo dòng hàng", "Mỗi dòng của tệp một dòng."],
                      ["ORDER", "Bảng theo đơn", "Mỗi mã một dòng, có các cột tính theo đơn."],
                    ] as const
                  ).map(([option, label, hint]) => (
                    <label key={option} className="schema-mode">
                      <input
                        type="radio"
                        name="criteria-table"
                        checked={draft.table === option}
                        onChange={() => update({ table: option })}
                      />
                      <span>
                        <strong>{label}</strong>
                        <span className="finding-sub">{hint}</span>
                      </span>
                    </label>
                  ))}
                </fieldset>
              )}
              <label className="audit-field">
                <span className="aside-label">Bộ tiêu chí</span>
                <Select value={existingKey ?? ""} onChange={(event) => pick(event.target.value)}>
                  <option value="">Tạo bộ tiêu chí mới</option>
                  {sets.map((s) => (
                    <option key={s.key} value={s.key}>
                      {s.definition.name} · v{s.version}
                    </option>
                  ))}
                </Select>
              </label>

              <div className="schema-grid">
                <label className="audit-field">
                  <span className="aside-label">Tên bộ tiêu chí</span>
                  <input
                    type="text"
                    value={draft.name}
                    maxLength={80}
                    placeholder="Ví dụ: SALE không giảm giá dòng"
                    onChange={(event) => {
                      const name = event.target.value;
                      update(keyTouched ? { name } : { name, key: keyFromLabel(name, new Set(), 64) });
                    }}
                  />
                </label>
                <label className="audit-field">
                  <span className="aside-label">Mã lưu</span>
                  <input
                    type="text"
                    value={draft.key}
                    maxLength={64}
                    disabled={existingKey !== null}
                    title="Định danh của bộ tiêu chí; không đổi sau khi lưu."
                    onChange={(event) => {
                      setKeyTouched(true);
                      update({ key: event.target.value.toLowerCase() });
                    }}
                  />
                </label>
              </div>

              <fieldset className="schema-modes reconcile-aggregation">
                <legend className="aside-label">Cách kiểm tra</legend>
                {(
                  [
                    [false, "Theo tiêu chí", "Tiêu chí, cách kết hợp và luật tự khai báo."],
                    [true, "Kiểm tra theo mã nhân viên", "Bảng mẫu mã: cột phải khác 0, cột phải bằng 0."],
                  ] as const
                ).map(([on, label, hint]) => (
                  <label key={label} className="schema-mode">
                    <input
                      type="radio"
                      name="criteria-mode"
                      checked={!!draft.prefixTable === on}
                      onChange={() => setPrefixMode(on)}
                    />
                    <span>
                      <strong>{label}</strong>
                      <span className="finding-sub">{hint}</span>
                    </span>
                  </label>
                ))}
              </fieldset>

              {draft.prefixTable ? (
                <StaffPrefixTable
                  table={draft.prefixTable}
                  columns={cols}
                  onChange={(prefixTable) => update({ prefixTable })}
                />
              ) : (
                <>
              {!onReconcile && (
                <>
                  <h4 className="reconcile-heading">Cấp độ kiểm tra</h4>
                  <fieldset className="schema-modes reconcile-aggregation">
                    <legend className="aside-label">Kiểm tra</legend>
                    {(
                      [
                        ["ROW", "Từng dòng", "Mỗi dòng của tệp là một kết quả."],
                        ["GROUP", "Theo nhóm", "Các dòng cùng mã (ví dụ cùng hóa đơn) là một kết quả."],
                      ] as const
                    ).map(([grain, label, hint]) => (
                      <label key={grain} className="schema-mode">
                        <input
                          type="radio"
                          name="criteria-grain"
                          checked={draft.grain === grain}
                          onChange={() => update({ grain })}
                        />
                        <span>
                          <strong>{label}</strong>
                          <span className="finding-sub">{hint}</span>
                        </span>
                      </label>
                    ))}
                  </fieldset>
                  {draft.grain === "GROUP" && (
                    <div className="reconcile-key-row">
                      <span className="aside-label">Nhóm theo</span>
                      {cols
                        .filter((c) => c.type === "TEXT" || c.type === "CODE")
                        .map((c) => (
                          <label key={c.key} className="reconcile-check">
                            <input
                              type="checkbox"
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

              <h4 className="reconcile-heading">Tiêu chí</h4>
              {draft.criteria.map((c, index) => {
                const column = cols.find((col) => col.key === c.column);
                const operand = operandOf(c.op);
                const hint = TESTS.find((t) => t.op === c.op)?.hint;
                return (
                  <div key={index} className="reconcile-comparison criteria-row">
                    <label className="audit-field criteria-id">
                      <span className="aside-label">Mã</span>
                      <input
                        type="text"
                        value={c.id}
                        maxLength={20}
                        onChange={(event) => setCriterion(index, { id: event.target.value.toLowerCase() })}
                      />
                    </label>
                    {draft.grain === "GROUP" && !onReconcile && (column || c.group) && needsQuantifier(c, cols, groups) && (
                      <label className="audit-field">
                        <span className="aside-label">Trong nhóm</span>
                        <Select
                          value={c.quantifier}
                          onChange={(event) => setCriterion(index, { quantifier: event.target.value as Quantifier })}
                        >
                          <option value="ANY_LINE">có dòng nào</option>
                          <option value="ALL_LINES">mọi dòng</option>
                        </Select>
                      </label>
                    )}
                    <label className="audit-field">
                      <span className="aside-label">Cột</span>
                      <Select
                        aria-label={`Cột của tiêu chí ${c.id}`}
                        value={targetOf(c)}
                        onChange={(event) => setCriterion(index, pickTarget(event.target.value, c.op, cols))}
                      >
                        <option value="">Chọn cột</option>
                        {cols.map((col) => (
                          <option key={col.key} value={col.key}>
                            {columnName(col)} · {typeLabel(col.type)}
                            {groupValue.has(col.key) ? " · giá trị của nhóm" : ""}
                          </option>
                        ))}
                        {offeredGroups.map((g) => (
                          <option key={g.name} value={targetOf({ column: "", group: g.name })}>
                            Nhóm cột: {g.name} · {g.columns.length} cột
                          </option>
                        ))}
                      </Select>
                    </label>
                    <label className="audit-field">
                      <span className="aside-label">Phép thử</span>
                      <Select
                        aria-label={`Phép thử của tiêu chí ${c.id}`}
                        value={c.op}
                        disabled={!column && !c.group}
                        onChange={(event) => setCriterion(index, { op: event.target.value as CriteriaOp })}
                      >
                        {(c.group ? GROUP_TESTS : testsFor(column?.type)).map((t) => (
                          <option key={t.op} value={t.op}>
                            {t.label}
                          </option>
                        ))}
                      </Select>
                    </label>
                    {(operand === "list" || operand === "value") && (
                      <label className="audit-field criteria-operand" title={hint}>
                        <span className="aside-label">{operand === "list" ? "Các giá trị" : "Giá trị"}</span>
                        <input
                          type="text"
                          value={c.text}
                          maxLength={2000}
                          placeholder={c.op === "CONTAINS_KEYWORD" ? "SALE" : c.op === "PREFIX_IN" ? "HD, CHHD" : ""}
                          onChange={(event) => setCriterion(index, { text: event.target.value })}
                        />
                      </label>
                    )}
                    {operand === "range" && (
                      <>
                        <label className="audit-field">
                          <span className="aside-label">Từ</span>
                          <input type="text" value={c.min} onChange={(event) => setCriterion(index, { min: event.target.value })} />
                        </label>
                        <label className="audit-field">
                          <span className="aside-label">Đến</span>
                          <input type="text" value={c.max} onChange={(event) => setCriterion(index, { max: event.target.value })} />
                        </label>
                      </>
                    )}
                    {c.op !== "HAS_VALUE" && c.op !== "IS_EMPTY" && (
                      <label className="audit-field">
                        <span className="aside-label">Ô trống</span>
                        <Select
                          value={c.onMissing}
                          onChange={(event) => setCriterion(index, { onMissing: event.target.value as OnMissing })}
                        >
                          <option value="UNKNOWN">chưa biết</option>
                          <option value="FALSE">tính là không thỏa</option>
                          <option value="TRUE">tính là thỏa</option>
                        </Select>
                      </label>
                    )}
                    <button
                      type="button"
                      className="link-button"
                      onClick={() => update({ criteria: draft.criteria.filter((_, i) => i !== index) })}
                    >
                      Xóa
                    </button>
                  </div>
                );
              })}
              {draft.criteria.length < 50 && (
                <button
                  type="button"
                  className="button button-secondary"
                  onClick={() => update({ criteria: [...draft.criteria, newCriterion(draft)] })}
                >
                  Thêm tiêu chí
                </button>
              )}

              <h4 className="reconcile-heading">Kết hợp tiêu chí</h4>
              <fieldset className="schema-modes reconcile-aggregation">
                <legend className="aside-label">Cách kết hợp</legend>
                {(
                  [
                    ["EXPRESSION", "Biểu thức", "Báo khi biểu thức đúng, ví dụ c1 VÀ (c2 HOẶC c3)."],
                    ["CLASSIFY", "Phân loại", "Full / Partial / No Match theo số tiêu chí thỏa."],
                  ] as const
                ).map(([combination, label, hint]) => (
                  <label key={combination} className="schema-mode">
                    <input
                      type="radio"
                      name="criteria-combination"
                      checked={draft.combination === combination}
                      onChange={() => setCombination(combination)}
                    />
                    <span>
                      <strong>{label}</strong>
                      <span className="finding-sub">{hint}</span>
                    </span>
                  </label>
                ))}
              </fieldset>
              {draft.combination === "EXPRESSION" && (
                <label className="audit-field">
                  <span className="aside-label">Biểu thức (VÀ, HOẶC, KHÔNG, dấu ngoặc)</span>
                  <input
                    type="text"
                    value={draft.expression}
                    maxLength={500}
                    placeholder="c1 VÀ (c2 HOẶC c3)"
                    onChange={(event) => update({ expression: event.target.value })}
                  />
                </label>
              )}
                </>
              )}

              <h4 className="reconcile-heading">Mức độ</h4>
              <label className="reconcile-check">
                <input type="checkbox" checked={suggest} onChange={(event) => toggleSuggest(event.target.checked)} />
                Gợi ý mức độ
              </label>
              <div className="criteria-severity">
                {(draft.prefixTable
                  ? [{ outcome: "INSUFFICIENT_DATA" as const, label: "Không đủ dữ liệu" }]
                  : outcomesFor(draft.combination, draft.rules.length > 0)
                ).map(({ outcome, label }) => (
                  <label key={outcome} className="audit-field">
                    <span className="aside-label">{label}</span>
                    <Select
                      value={draft.severity[outcome] ?? ""}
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
                      <option value="">Không báo</option>
                      {SEVERITY.map((s) => (
                        <option key={s.value} value={s.value}>
                          {s.label}
                        </option>
                      ))}
                    </Select>
                  </label>
                ))}
              </div>

              <label className="audit-field">
                <span className="aside-label">Câu thông báo (trung tính)</span>
                <input
                  type="text"
                  value={draft.message}
                  maxLength={300}
                  placeholder="Ví dụ: Chênh lệch cần kiểm tra"
                  onChange={(event) => update({ message: event.target.value })}
                />
              </label>

              {draft.combination === "EXPRESSION" && !draft.prefixTable && (
                <>
                  <h4 className="reconcile-heading">Luật</h4>
                  <p className="finding-sub">
                    Luật r1 là biểu thức, mức độ và câu thông báo ở trên. Mỗi luật thêm có biểu thức, câu thông báo và mức
                    độ riêng; một dòng / nhóm không đạt khi có ít nhất một luật đúng.
                  </p>
                  {draft.rules.map((rule, index) => (
                    <div key={rule.id} className="reconcile-comparison criteria-row" data-testid="criteria-rule">
                      <label className="audit-field criteria-id">
                        <span className="aside-label">Mã</span>
                        <input type="text" value={rule.id} readOnly aria-label={`Mã luật ${rule.id}`} />
                      </label>
                      <label className="audit-field">
                        <span className="aside-label">Tên luật</span>
                        <input
                          type="text"
                          aria-label={`Tên luật ${rule.id}`}
                          value={rule.name}
                          maxLength={80}
                          onChange={(event) => setRule(index, { name: event.target.value })}
                        />
                      </label>
                      <label className="audit-field">
                        <span className="aside-label">Biểu thức</span>
                        <input
                          type="text"
                          aria-label={`Biểu thức luật ${rule.id}`}
                          value={rule.expression}
                          maxLength={500}
                          placeholder="c1 VÀ KHÔNG c2"
                          onChange={(event) => setRule(index, { expression: event.target.value })}
                        />
                      </label>
                      <label className="audit-field">
                        <span className="aside-label">Câu thông báo</span>
                        <input
                          type="text"
                          aria-label={`Câu thông báo luật ${rule.id}`}
                          value={rule.message}
                          maxLength={300}
                          onChange={(event) => setRule(index, { message: event.target.value })}
                        />
                      </label>
                      <label className="audit-field">
                        <span className="aside-label">Mức độ</span>
                        <Select
                          aria-label={`Mức độ luật ${rule.id}`}
                          value={rule.severity}
                          onChange={(event) => setRule(index, { severity: event.target.value as Severity | "" })}
                        >
                          <option value="">Chọn mức độ</option>
                          {SEVERITY.map((s) => (
                            <option key={s.value} value={s.value}>
                              {s.label}
                            </option>
                          ))}
                        </Select>
                      </label>
                      <button
                        type="button"
                        className="link-button"
                        aria-label={`Bỏ luật ${rule.id}`}
                        onClick={() => update({ rules: draft.rules.filter((_, i) => i !== index) })}
                      >
                        Bỏ
                      </button>
                    </div>
                  ))}
                  {draft.rules.length + 1 < MAX_RULES && (
                    <button
                      type="button"
                      className="button button-secondary"
                      onClick={() =>
                        update({ rules: [...draft.rules, newRule(draft, suggest ? (draft.severity.FULL_MATCH ?? "") : "")] })
                      }
                    >
                      Thêm luật
                    </button>
                  )}
                </>
              )}

              <h4 className="reconcile-heading">Xem trước trên tệp mẫu</h4>
              <div className="mapping-file-bar">
                {fileLabels.map((label, index) => (
                  <button key={index} type="button" className="button button-secondary" onClick={() => choose(index)}>
                    {paths[index] ? fileName(paths[index] ?? "") : label}
                  </button>
                ))}
                <button
                  type="button"
                  className="button button-secondary"
                  disabled={paths.slice(0, neededFiles).some((p) => !p) || problems.length > 0 || busy !== null}
                  onClick={runPreview}
                >
                  {busy === "preview" ? "Đang kiểm tra…" : "Xem kết quả"}
                </button>
                <span className="finding-sub">Chỉ để xem, không lưu kết quả.</span>
              </div>

              {preview && <CheckPreviewTable preview={preview} />}
            </>
          )}

          {errors && (
            <div className="notice notice-error" role="alert">
              <span className="notice-kicker">Chưa làm được</span>
              <ul className="mapping-errors">
                {errors.map((line) => (
                  <li key={line}>{line}</li>
                ))}
              </ul>
            </div>
          )}
        </div>
        <footer className="wf-modal-foot">
          <span className="finding-sub">
            {problems.length > 0 ? problems.join(" ") : "Mỗi lần lưu là một phiên bản mới."}
          </span>
          <button type="button" className="button button-secondary" onClick={onClose}>
            Đóng
          </button>
          <button
            type="button"
            className="button button-primary"
            disabled={!ready || problems.length > 0 || busy !== null || sets === null || !draft.key.trim()}
            onClick={save}
          >
            {busy === "saving" ? "Đang lưu…" : "Lưu phiên bản mới"}
          </button>
        </footer>
      </div>
    </div>
  );
}

function CheckPreviewTable({ preview }: { preview: Previewed }) {
  const results = preview.results;
  const counts = new Map<string, number>();
  for (const row of results ?? []) {
    const key = row.severity ?? "NONE";
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  const issues = preview.sides.flatMap((side) => side.issues.map((issue) => ({ ...issue, file: side.fileName })));
  return (
    <div className="reconcile-preview">
      <p className="finding-sub">
        {preview.sides.map((s) => `${s.fileName} · ${formatNumber(s.records)} dòng`).join(" · ")} · Quy tắc do bạn
        tạo
      </p>
      <TableIssues issues={issues} />
      {!results ? (
        <p className="notice notice-error">Tệp mẫu có lỗi chặn nên chưa kiểm tra được.</p>
      ) : (
        <>
          <p className="reconcile-counts">
            {SEVERITY.map((s) => (
              <Badge key={s.value} tone={s.tone}>
                {s.label}: {formatNumber(counts.get(s.value) ?? 0)}
              </Badge>
            ))}
            <Badge tone="muted">Không báo: {formatNumber(counts.get("NONE") ?? 0)}</Badge>
          </p>
          <CheckResultTable items={results.map((row) => checkItemFromPreview(row, preview.definition))} />
        </>
      )}
    </div>
  );
}
