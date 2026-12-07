import { useEffect, useRef, useState } from "react";

import { chooseWorkbook, listReconcileSets, listSourceSchemas, previewReconcile, saveReconcileSet } from "../api";
import { severityLabels } from "../lib/audit";
import { fileName, formatNumber } from "../lib/format";
import type { Tone } from "../lib/format";
import { messageLines } from "../lib/mapping";
import {
  DEFAULT_MISSING_SEVERITY,
  MAX_COMPARISONS,
  MAX_KEYS,
  MAX_TERMS,
  amountColumns,
  missingColumnsHint,
  cellText,
  columnName,
  emptySetDraft,
  fromSetDefinition,
  keyColumns,
  newComparison,
  newTextComparison,
  oneSidedCounts,
  setProblems,
  textColumns,
  toSetDefinition,
} from "../lib/reconcileSet";
import type { ComparisonDraft, KeyDraft, SetDraft, TermDraft } from "../lib/reconcileSet";
import { defaultGrain, keyFromLabel, tableColumns } from "../lib/sourceSchema";
import type {
  Aggregation,
  DefinitionVersion,
  FindingSeverity,
  MatchOutcome,
  ReconcilePreview,
  ReconcileRow,
  ReconcileSetDefinition,
  SchemaColumn,
  SourceSchemaDefinition,
  TableGrain,
} from "../types";
import { Badge } from "./Badge";
import { Select } from "./Select";
import { TableIssues } from "./TableIssues";

type Saved = DefinitionVersion<ReconcileSetDefinition>;
type Schema = DefinitionVersion<SourceSchemaDefinition>;

const OUTCOME: Record<MatchOutcome, { label: string; tone: Tone }> = {
  FULL_MATCH: { label: "Full Match", tone: "teal" },
  PARTIAL_MATCH: { label: "Partial Match", tone: "amber" },
  NO_MATCH: { label: "No Match", tone: "danger" },
  INSUFFICIENT_DATA: { label: "Không đủ dữ liệu", tone: "muted" },
};

/** Rows drawn in the preview table. */
// shortcut: the preview draws the first 500 keys only; add paging if real files need more on screen.
const PREVIEW_ROWS = 500;

interface TableReconcileModalProps {
  stepTitle: string;
  /** The reconcile set the step uses, if any. */
  setKey: string | null;
  /** Schema keys of the Excel files connected to the left and right inputs. */
  leftSchemaKey: string | null;
  rightSchemaKey: string | null;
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
  onSaved,
  onOpenSchema,
  onClose,
  embedded = false,
}: TableReconcileModalProps) {
  const [schemas, setSchemas] = useState<Schema[] | null>(null);
  const [sets, setSets] = useState<Saved[] | null>(null);
  const [draft, setDraft] = useState<SetDraft>(emptySetDraft);
  const [keyTouched, setKeyTouched] = useState(false);
  const [existingKey, setExistingKey] = useState<string | null>(null);
  const [paths, setPaths] = useState<{ left: string | null; right: string | null }>({ left: null, right: null });
  const [preview, setPreview] = useState<ReconcilePreview | null>(null);
  const [busy, setBusy] = useState<"preview" | "saving" | null>(null);
  const [errors, setErrors] = useState<string[] | null>(null);
  const close = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    close.current?.focus();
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
  // WF-089: a file with a group column is read as its order table unless the set says otherwise.
  const leftGrain: TableGrain = draft.leftTable ?? defaultGrain(left);
  const rightGrain: TableGrain = draft.rightTable ?? defaultGrain(right);
  const leftColumns: SchemaColumn[] = left ? tableColumns(left, leftGrain) : [];
  const rightColumns: SchemaColumn[] = right ? tableColumns(right, rightGrain) : [];
  const definition = () => toSetDefinition({ ...draft, leftTable: leftGrain, rightTable: rightGrain });
  const leftCode = left?.definition.code ?? "trái";
  const leftName = left?.definition.name ?? leftCode;
  const rightName = right?.definition.name ?? "phải";
  const rightCode = right?.definition.code ?? "phải";
  const problems = left && right ? setProblems(draft, leftColumns, rightColumns) : [];
  const ready = Boolean(left && right);

  const update = (patch: Partial<SetDraft>) => {
    setDraft((current) => ({ ...current, ...patch }));
    setPreview(null);
  };
  const setKeyPair = (index: number, patch: Partial<KeyDraft>) =>
    update({ keys: draft.keys.map((k, i) => (i === index ? { ...k, ...patch } : k)) });
  const setComparison = (index: number, patch: Partial<ComparisonDraft>) =>
    update({ comparisons: draft.comparisons.map((c, i) => (i === index ? { ...c, ...patch } : c)) });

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

  const choose = async (side: "left" | "right") => {
    const path = await chooseWorkbook("excel");
    if (path) {
      setPaths((current) => ({ ...current, [side]: path }));
      setPreview(null);
    }
  };

  const runPreview = async () => {
    if (!left || !right || !paths.left || !paths.right) {
      return;
    }
    setBusy("preview");
    try {
      setPreview(
        await previewReconcile(
          { path: paths.left, schema: left.definition },
          { path: paths.right, schema: right.definition },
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
    setBusy("saving");
    try {
      const result = await saveReconcileSet(draft.key.trim(), definition(), null);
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

  const aggregationField = (side: "left" | "right", schema: Schema) => {
    const value = side === "left" ? draft.leftAggregation : draft.rightAggregation;
    const set = (next: Aggregation) =>
      update(side === "left" ? { leftAggregation: next } : { rightAggregation: next });
    const grain = side === "left" ? leftGrain : rightGrain;
    const setGrain = (next: TableGrain) => update(side === "left" ? { leftTable: next } : { rightTable: next });
    return (
      <fieldset className="schema-modes reconcile-aggregation">
        <legend className="aside-label">
          {schema.definition.name} ({schema.definition.code})
        </legend>
        {schema.orderColumns && schema.orderColumns.length > 0 &&
          (
            [
              ["ORDER", "Bảng theo đơn", "Mỗi mã một dòng, có các cột tính theo đơn."],
              ["LINE", "Bảng theo dòng hàng", "Mỗi dòng của tệp một dòng."],
            ] as const
          ).map(([option, label, hint]) => (
            <label key={option} className="schema-mode">
              <input
                type="radio"
                name={`table-${side}`}
                checked={grain === option}
                onChange={() => setGrain(option)}
              />
              <span>
                <strong>{label}</strong>
                <span className="finding-sub">{hint}</span>
              </span>
            </label>
          ))}
        {(
          [
            ["NONE", "So từng dòng", "Mỗi mã một dòng; mã lặp lại được báo, không gộp."],
            ["SUM_BY_KEY", "Cộng các dòng theo mã", "Cộng cột tiền / số lượng của các dòng cùng mã rồi mới so."],
          ] as const
        ).map(([option, label, hint]) => (
          <label key={option} className="schema-mode">
            <input
              type="radio"
              name={`aggregation-${side}`}
              checked={value === option}
              onChange={() => set(option)}
            />
            <span>
              <strong>{label}</strong>
              <span className="finding-sub">{hint}</span>
            </span>
          </label>
        ))}
      </fieldset>
    );
  };

  const termsField = (
    index: number,
    side: "left" | "right",
    terms: TermDraft[],
    columns: SchemaColumn[],
    code: string,
    text: boolean,
  ) => {
    const setTerms = (next: TermDraft[]) => setComparison(index, { [side]: next });
    // A text comparison is one column per side, no sign (WF-092).
    const options = text ? textColumns(columns) : amountColumns(columns);
    return (
      <div className="reconcile-terms">
        <span className="aside-label">{code}</span>
        {terms.map((term, t) => (
          <span key={t} className="reconcile-term">
            {!text && <Select
              aria-label="Dấu"
              value={term.negate ? "-" : "+"}
              onChange={(event) =>
                setTerms(terms.map((x, i) => (i === t ? { ...x, negate: event.target.value === "-" } : x)))
              }
            >
              <option value="+">+</option>
              <option value="-">−</option>
            </Select>}
            <Select
              aria-label={`Cột ${code}`}
              value={term.column}
              onChange={(event) => setTerms(terms.map((x, i) => (i === t ? { ...x, column: event.target.value } : x)))}
            >
              <option value="">Chọn cột</option>
              {options.map((c) => (
                <option key={c.key} value={c.key}>
                  {columnName(c)}
                </option>
              ))}
            </Select>
            {terms.length > 1 && (
              <button
                type="button"
                className="link-button"
                aria-label="Bỏ cột này"
                onClick={() => setTerms(terms.filter((_, i) => i !== t))}
              >
                Bỏ
              </button>
            )}
          </span>
        ))}
        {!text && terms.length < MAX_TERMS && (
          <button
            type="button"
            className="link-button"
            onClick={() => setTerms([...terms, { column: "", negate: false }])}
          >
            + cột
          </button>
        )}
      </div>
    );
  };

  const presenceText = (row: ReconcileRow) =>
    row.presence === "BOTH" ? "Cả hai" : row.presence === "LEFT_ONLY" ? `Chỉ ${leftCode}` : `Chỉ ${rightCode}`;

  return (
    <div className={embedded ? "settings-embed" : "wf-modal-layer"}>
      <div
        className={embedded ? "settings-embed-inner" : "wf-modal wf-modal-wide"}
        role={embedded ? undefined : "dialog"}
        aria-modal={embedded ? undefined : true}
        aria-labelledby={embedded ? undefined : "wf-reconcile-set-title"}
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
            <p className="eyebrow">Cấu hình đối soát</p>
            <h3 id="wf-reconcile-set-title">{stepTitle}</h3>
          </div>
          <button ref={close} type="button" className="wf-close" aria-label="Đóng cấu hình đối soát" onClick={onClose}>
            ×
          </button>
        </header>}

        <div className="wf-modal-body">
          {!schemas && !errors && <p className="muted">Đang tải…</p>}

          {schemas && !ready && (
            <div className="notice" role="status">
              Nối hai bước <strong>Tệp Excel</strong> đã khai báo cột vào bên trái và bên phải của bước này trước.
            </div>
          )}

          {sets && left && right && (
            <>
              <label className="audit-field">
                <span className="aside-label">Cấu hình</span>
                <Select value={existingKey ?? ""} onChange={(event) => pick(event.target.value)}>
                  <option value="">Tạo cấu hình mới</option>
                  {sets.map((s) => (
                    <option key={s.key} value={s.key}>
                      {s.definition.name} · v{s.version} 
                    </option>
                  ))}
                </Select>
              </label>

              <div className="schema-grid">
                <label className="audit-field">
                  <span className="aside-label">Tên cấu hình</span>
                  <input
                    type="text"
                    value={draft.name}
                    maxLength={80}
                    placeholder={`Ví dụ: ${leftCode} ↔ ${rightCode}`}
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
                    title="Định danh của cấu hình; không đổi sau khi lưu."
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
                    <div key={side} className="notice reconcile-missing" role="status">
                      <span className="notice-body">{hint}</span>
                      {onOpenSchema && (
                        <button
                          type="button"
                          className="button button-secondary"
                          onClick={() => onOpenSchema(schema.key)}
                        >
                          Cột của tệp {schema.definition.code}…
                        </button>
                      )}
                    </div>
                  )
                );
              })}

              <h4 className="reconcile-heading">Cột khóa để ghép</h4>
              {draft.keys.map((pair, index) => (
                <div key={index} className="reconcile-key-row">
                  <Select
                    aria-label={`Cột khóa ${leftCode}`}
                    value={pair.left}
                    onChange={(event) => setKeyPair(index, { left: event.target.value })}
                  >
                    <option value="">Cột của {leftCode}</option>
                    {keyColumns(leftColumns).map((c) => (
                      <option key={c.key} value={c.key}>
                        {columnName(c)}
                      </option>
                    ))}
                  </Select>
                  <span aria-hidden="true">↔</span>
                  <Select
                    aria-label={`Cột khóa ${rightCode}`}
                    value={pair.right}
                    onChange={(event) => setKeyPair(index, { right: event.target.value })}
                  >
                    <option value="">Cột của {rightCode}</option>
                    {keyColumns(rightColumns).map((c) => (
                      <option key={c.key} value={c.key}>
                        {columnName(c)}
                      </option>
                    ))}
                  </Select>
                  <label className="reconcile-check">
                    <input
                      type="checkbox"
                      checked={pair.trim}
                      onChange={(event) => setKeyPair(index, { trim: event.target.checked })}
                    />
                    Bỏ khoảng trắng hai đầu
                  </label>
                  <label className="reconcile-check">
                    <input
                      type="checkbox"
                      checked={pair.ignoreCase}
                      onChange={(event) => setKeyPair(index, { ignoreCase: event.target.checked })}
                    />
                    Không phân biệt hoa thường
                  </label>
                  {draft.keys.length > 1 && (
                    <button
                      type="button"
                      className="link-button"
                      onClick={() => update({ keys: draft.keys.filter((_, i) => i !== index) })}
                    >
                      Bỏ
                    </button>
                  )}
                </div>
              ))}
              {draft.keys.length < MAX_KEYS && (
                <button
                  type="button"
                  className="link-button"
                  onClick={() =>
                    update({ keys: [...draft.keys, { left: "", right: "", trim: true, ignoreCase: false }] })
                  }
                >
                  + cặp cột khóa
                </button>
              )}

              <h4 className="reconcile-heading">Gom dòng trước khi so</h4>
              <div className="reconcile-sides">
                {aggregationField("left", left)}
                {aggregationField("right", right)}
              </div>

              <h4 className="reconcile-heading">Phép so</h4>
              <p className="finding-sub">
                Mỗi phép so: tổng các cột bên {leftCode} so với tổng các cột bên {rightCode}, phải bằng nhau đúng
                từng đồng (chênh lệch cho phép: 0). Chênh lệch = {leftCode} − {rightCode}. Phép so chữ: một cột Chữ / Mã
                mỗi bên, Trái = Phải; ô trống hoặc không hợp lệ là chưa biết.
              </p>
              {draft.comparisons.map((c, index) => (
                <div key={index} className="reconcile-comparison" data-testid="reconcile-comparison">
                  <label className="audit-field">
                    <span className="aside-label">Mã phép so</span>
                    <input
                      type="text"
                      value={c.id}
                      maxLength={20}
                      onChange={(event) => setComparison(index, { id: event.target.value.toLowerCase() })}
                    />
                  </label>
                  {c.text && <span className="aside-label">Phép so chữ</span>}
                  {termsField(index, "left", c.left, leftColumns, leftCode, c.text !== null)}
                  <span aria-hidden="true">=</span>
                  {termsField(index, "right", c.right, rightColumns, rightCode, c.text !== null)}
                  {c.text ? (
                    <>
                      <label className="reconcile-check">
                        <input
                          type="checkbox"
                          checked={c.text.trim}
                          onChange={(event) => setComparison(index, { text: { ...c.text!, trim: event.target.checked } })}
                        />
                        Bỏ khoảng trắng hai đầu
                      </label>
                      <label className="reconcile-check">
                        <input
                          type="checkbox"
                          checked={c.text.ignoreCase}
                          onChange={(event) =>
                            setComparison(index, { text: { ...c.text!, ignoreCase: event.target.checked } })
                          }
                        />
                        Không phân biệt hoa thường
                      </label>
                    </>
                  ) : (
                    <label className="reconcile-check">
                      <input
                        type="checkbox"
                        checked={c.blankAsZero}
                        onChange={(event) => setComparison(index, { blankAsZero: event.target.checked })}
                      />
                      Ô trống tính là 0
                    </label>
                  )}
                  <button
                    type="button"
                    className="link-button"
                    onClick={() => update({ comparisons: draft.comparisons.filter((_, i) => i !== index) })}
                  >
                    Xóa phép so
                  </button>
                </div>
              ))}
              {draft.comparisons.length < MAX_COMPARISONS && (
                <div className="mapping-file-bar">
                  <button
                    type="button"
                    className="button button-secondary"
                    onClick={() =>
                      update({ comparisons: [...draft.comparisons, newComparison(draft, leftColumns, rightColumns)] })
                    }
                  >
                    Thêm phép so
                  </button>
                  <button
                    type="button"
                    className="button button-secondary"
                    onClick={() =>
                      update({
                        comparisons: [...draft.comparisons, newTextComparison(draft, leftColumns, rightColumns)],
                      })
                    }
                  >
                    Thêm phép so chữ
                  </button>
                </div>
              )}

              <h4 className="reconcile-heading">Đơn chỉ có ở một tệp</h4>
              <p className="finding-sub">
                Khi chạy, mỗi mã chỉ thấy ở một tệp thành một kết quả cần xác minh với chứng từ nguồn (dòng trống cột
                khóa không tính). Nối cổng “Kết quả” của bước này tới “Lưu lần đối soát”.
              </p>
              {(
                [
                  ["left", leftName, rightName, draft.missingLeft],
                  ["right", rightName, leftName, draft.missingRight],
                ] as const
              ).map(([side, found, absent, severity]) => {
                const setSeverity = (next: FindingSeverity | null) =>
                  update(side === "left" ? { missingLeft: next } : { missingRight: next });
                return (
                  <div key={side} className="reconcile-key-row" data-testid={`missing-${side}`}>
                    <label className="reconcile-check">
                      <input
                        type="checkbox"
                        checked={severity !== null}
                        onChange={(event) => setSeverity(event.target.checked ? DEFAULT_MISSING_SEVERITY : null)}
                      />
                      Báo đơn có ở {found} nhưng không có ở {absent}
                    </label>
                    {severity && (
                      <Select
                        aria-label={`Mức độ khi đơn chỉ có ở ${found}`}
                        value={severity}
                        onChange={(event) => setSeverity(event.target.value as FindingSeverity)}
                      >
                        {(Object.keys(severityLabels) as FindingSeverity[]).map((level) => (
                          <option key={level} value={level}>
                            {severityLabels[level]}
                          </option>
                        ))}
                      </Select>
                    )}
                  </div>
                );
              })}

              <h4 className="reconcile-heading">Xem bảng đối soát trên tệp mẫu</h4>
              <div className="mapping-file-bar">
                <button type="button" className="button button-secondary" onClick={() => choose("left")}>
                  {paths.left ? fileName(paths.left) : `Tệp mẫu ${leftCode}…`}
                </button>
                <button type="button" className="button button-secondary" onClick={() => choose("right")}>
                  {paths.right ? fileName(paths.right) : `Tệp mẫu ${rightCode}…`}
                </button>
                <button
                  type="button"
                  className="button button-secondary"
                  disabled={!paths.left || !paths.right || problems.length > 0 || busy !== null}
                  onClick={runPreview}
                >
                  {busy === "preview" ? "Đang đối soát…" : "Xem bảng đối soát"}
                </button>
                <span className="finding-sub">Chỉ để xem, không lưu kết quả.</span>
              </div>

              {preview && (
                <PreviewTable
                  preview={preview}
                  leftCode={leftCode}
                  rightCode={rightCode}
                  presenceText={presenceText}
                />
              )}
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

interface PreviewTableProps {
  preview: ReconcilePreview;
  leftCode: string;
  rightCode: string;
  presenceText: (row: ReconcileRow) => string;
}

function PreviewTable({ preview, leftCode, rightCode, presenceText }: PreviewTableProps) {
  const issues = [
    ...preview.left.issues.map((issue) => ({ ...issue, file: leftCode })),
    ...preview.right.issues.map((issue) => ({ ...issue, file: rightCode })),
  ];
  const table = preview.table;
  const ids = table?.rows[0]?.comparisons.map((c) => c.id) ?? [];
  const counts = new Map<MatchOutcome, number>();
  for (const row of table?.rows ?? []) {
    counts.set(row.outcome, (counts.get(row.outcome) ?? 0) + 1);
  }
  const oneSided = table ? oneSidedCounts(table) : null;
  return (
    <div className="reconcile-preview">
      <p className="finding-sub">
        {leftCode}: {preview.left.fileName} · {formatNumber(preview.left.records)} dòng · {rightCode}:{" "}
        {preview.right.fileName} · {formatNumber(preview.right.records)} dòng
      </p>
      <TableIssues issues={issues} />
      {!table ? (
        <p className="notice notice-error">Tệp mẫu có lỗi chặn nên chưa dựng được bảng đối soát.</p>
      ) : (
        <>
          <p className="reconcile-counts">
            {(Object.keys(OUTCOME) as MatchOutcome[]).map((outcome) => (
              <Badge key={outcome} tone={OUTCOME[outcome].tone}>
                {OUTCOME[outcome].label}: {formatNumber(counts.get(outcome) ?? 0)}
              </Badge>
            ))}
          </p>
          {oneSided && (
            <p className="finding-sub" data-testid="one-sided-counts">
              Mã chỉ có ở {leftCode}: {formatNumber(oneSided.leftOnly)} · chỉ có ở {rightCode}:{" "}
              {formatNumber(oneSided.rightOnly)}
            </p>
          )}
          {(table.keyless_left.length > 0 || table.keyless_right.length > 0) && (
            <p className="finding-sub">
              Dòng trống hoặc không hợp lệ ở cột khóa, không ghép: {leftCode} {formatNumber(table.keyless_left.length)} · {rightCode}{" "}
              {formatNumber(table.keyless_right.length)}.
            </p>
          )}
          <div className="table-frame">
            <table>
              <thead>
                <tr>
                  <th>Mã</th>
                  <th>Có ở</th>
                  {ids.map((id) => (
                    <th key={id} colSpan={3}>
                      {id}
                    </th>
                  ))}
                  <th>Kết quả</th>
                </tr>
                {ids.length > 0 && (
                  <tr>
                    <th />
                    <th />
                    {ids.map((id) => [
                      <th key={`${id}-l`} className="numeric">
                        {leftCode}
                      </th>,
                      <th key={`${id}-r`} className="numeric">
                        {rightCode}
                      </th>,
                      <th key={`${id}-d`} className="numeric">
                        Chênh lệch
                      </th>,
                    ])}
                    <th />
                  </tr>
                )}
              </thead>
              <tbody>
                {table.rows.slice(0, PREVIEW_ROWS).map((row) => (
                  <tr key={row.key.join("\u0001")}>
                    <td>
                      {row.key.join(" · ")}
                      {(row.left_duplicate || row.right_duplicate) && (
                        <>
                          {" "}
                          <Badge tone="amber">mã lặp</Badge>
                        </>
                      )}
                    </td>
                    <td title={`Dòng ${leftCode}: ${row.left_rows.join(", ") || "—"} · dòng ${rightCode}: ${row.right_rows.join(", ") || "—"}`}>
                      {presenceText(row)}
                    </td>
                    {row.comparisons.map((c) => [
                      <td key={`${c.id}-l`} className="numeric">
                        {cellText(c.left)}
                      </td>,
                      <td key={`${c.id}-r`} className="numeric">
                        {cellText(c.right)}
                      </td>,
                      <td key={`${c.id}-d`} className="numeric">
                        {cellText(c.difference)}
                      </td>,
                    ])}
                    <td>
                      <Badge tone={OUTCOME[row.outcome].tone}>{OUTCOME[row.outcome].label}</Badge>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {table.rows.length > PREVIEW_ROWS && (
            <p className="finding-sub">
              Đang hiện {formatNumber(PREVIEW_ROWS)} / {formatNumber(table.rows.length)} mã.
            </p>
          )}
        </>
      )}
    </div>
  );
}
