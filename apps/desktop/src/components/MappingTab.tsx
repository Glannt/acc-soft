import { useEffect, useId, useState } from "react";
import type { ReactNode } from "react";

import { checkWithMapping, chooseWorkbook, getMapping, readWorkbookHeaders, saveMapping } from "../api";
import { formatDateTime, formatNumber } from "../lib/format";
import {
  autoMatch,
  fieldDescription,
  inFile,
  isColumnLetter,
  messageLines,
  newPair,
  pairFormula,
  pairingSentence,
  sameDefinition,
  unusedColumns,
  versionLabel,
} from "../lib/mapping";
import { cleanCode, withCodes } from "../lib/sourceCodes";
import type {
  ComparisonPair,
  DailyColumn,
  DailyProfile,
  InvoiceProfile,
  Mapping,
  MappingCatalog,
  MappingField,
  ProfileKind,
  ProfileSet,
  ReconcileProfile,
  ReportTerm,
  ReturnPairing,
  ReturnProfile,
  SourceCodes,
  ValidationReport,
  WorkbookHeaders,
} from "../types";
import { ValidationSummary } from "./ValidationSummary";
import { Select } from "./Select";

/**
 * WF-003: what the audit compares, written for an accountant. The workflow
 * steps come first; which column of each Excel file holds which value is
 * folded below because it rarely changes. Every save is a new version;
 * imports and audit runs keep the version they used. The Rust core validates.
 */
export function MappingTab() {
  const [mapping, setMapping] = useState<Mapping | null>(null);
  const [error, setError] = useState<string[] | null>(null);

  useEffect(() => {
    getMapping()
      .then(setMapping)
      .catch((cause) => setError(messageLines(cause)));
  }, []);

  if (!mapping) {
    return error ? <ErrorList lines={error} /> : <p className="muted">Đang tải cấu hình…</p>;
  }
  const codes = mapping.sourceCodes.active.definition.codes;
  const codeList = mapping.catalog.sourceKinds.map((source) => codes[source.kind] ?? source.defaultCode).join(", ");

  return (
    <div className="mapping">
      <header className="data-heading">
        <div>
          <p className="eyebrow">Cấu hình đối soát</p>
          <h2>Khi bấm “Chạy đối soát”, app kiểm tra gì?</h2>
        </div>
        <p className="data-note">
          Mỗi lần lưu tạo một phiên bản mới. Kết quả các lần đối soát trước không bị thay đổi.
        </p>
      </header>

      <WorkflowSteps rules={mapping.reconcile.active.definition} catalog={mapping.catalog} />

      <RulesEditor set={mapping.reconcile} catalog={mapping.catalog} onSaved={setMapping} />

      <details className="mapping-files panel">
        <summary>
          <span className="mapping-files-title">Đọc số liệu ở cột nào trong mỗi file Excel</span>
          <span className="finding-sub">
            Thường không cần sửa. Chỉ mở khi KiotViet đổi mẫu xuất file (thêm, bớt hoặc đổi tên cột).
          </span>
        </summary>
        <DailyEditor set={mapping.daily} catalog={mapping.catalog} onSaved={setMapping} />
        <HeaderEditor
          kind="INVOICE_DETAIL"
          title={withCodes("File hóa đơn chi tiết ({HDCT})", codes)}
          lede="File này có một dòng tiêu đề nên app tìm cột theo tên, thứ tự cột không quan trọng. Bấm “Đọc tiêu đề từ tệp…” để chọn cột từ chính tệp của bạn."
          fields={mapping.catalog.invoiceFields}
          set={mapping.invoice}
          catalog={mapping.catalog}
          onSaved={setMapping}
        />
        <HeaderEditor
          kind="RETURN_DETAIL"
          title={withCodes("File hóa đơn trả hàng ({HDTH})", codes)}
          lede="Mặc định theo tệp trả hàng chuẩn (40 cột, mỗi dòng một sản phẩm trả). Hai cột giảm giá là khác nhau: “Giảm giá phiếu trả” cho cả phiếu, “Giảm giá” cho từng sản phẩm. Hiện app chỉ kiểm tra tiêu đề và dữ liệu của file này; bước so với báo cáo cuối ngày chờ quy tắc được duyệt."
          fields={mapping.catalog.returnFields}
          set={mapping.returns}
          catalog={mapping.catalog}
          onSaved={setMapping}
        />
      </details>

      <details className="mapping-files panel">
        <summary>
          <span className="mapping-files-title">Mã các loại tệp ({codeList})</span>
          <span className="finding-sub">Mã viết tắt dùng trong tên và mô tả các bước của quy trình.</span>
        </summary>
        <SourceCodesEditor set={mapping.sourceCodes} catalog={mapping.catalog} onSaved={setMapping} />
      </details>
    </div>
  );
}

// ---------------------------------------------------------------------------
// Overview
// ---------------------------------------------------------------------------

function WorkflowSteps({ rules, catalog }: { rules: ReconcileProfile; catalog: MappingCatalog }) {
  const enabledPairs = rules.pairs.filter((pair) => pair.enabled).length;
  const steps = [
    {
      n: 1,
      title: "Kiểm tra giảm giá",
      files: "Chi tiết hóa đơn",
      body: "Sản phẩm có chữ SALE không được giảm giá. Mỗi hóa đơn chỉ được giảm ở từng sản phẩm hoặc ở tổng hóa đơn, không được cả hai.",
      status: "Luôn chạy · từ khóa SALE sửa ở tab Đối soát",
      tone: "teal",
    },
    {
      n: 2,
      title: "So hóa đơn với báo cáo cuối ngày",
      files: "Chi tiết hóa đơn ↔ Báo cáo cuối ngày",
      body: "Ghép theo mã hóa đơn rồi so từng khoản tiền. Hóa đơn chỉ có ở một file cũng được báo.",
      status: `${enabledPairs} phép so đang dùng`,
      tone: "teal",
    },
    {
      n: 3,
      title: "So file trả hàng với báo cáo cuối ngày",
      files: "Trả hàng ↔ Báo cáo cuối ngày",
      body: "So mã đơn trả, tên khách, tổng tiền hàng và ghi nợ.",
      status: "Chờ file mẫu · đã có mapping cột",
      tone: "amber",
    },
    {
      n: 4,
      title: "Báo cáo tự ghép đơn trả với đơn bán",
      files: "Báo cáo cuối ngày",
      body: pairingSentence(rules.return_pairing, catalog),
      status: rules.return_pairing.enabled ? "Đang dùng" : "Đang tắt",
      tone: rules.return_pairing.enabled ? "teal" : "muted",
    },
  ];

  return (
    <section className="workflow-steps" aria-label="Các bước đối soát">
      <ol>
        {steps.map((step) => (
          <li key={step.n} className="workflow-step">
            <span className="workflow-step-n" aria-hidden="true">
              {step.n}
            </span>
            <div>
              <h3>
                <span className="sr-only">Bước {step.n}: </span>
                {step.title}
              </h3>
              <p className="workflow-files">File: {step.files}</p>
              <p>{step.body}</p>
              <span className={`badge badge-${step.tone}`}>{step.status}</span>
            </div>
          </li>
        ))}
      </ol>
      <p className="finding-sub">
        Cả 4 bước đều chạy mỗi lần. Kết quả được xếp theo bước; nếu bước trước còn lỗi, nên sửa
        bước đó trước vì kết quả bước sau có thể thay đổi.
      </p>
    </section>
  );
}

// ---------------------------------------------------------------------------
// Shared pieces
// ---------------------------------------------------------------------------

function ErrorList({ lines }: { lines: string[] }) {
  return (
    <div className="notice notice-error" role="alert">
      <span className="notice-kicker">Chưa lưu được</span>
      <ul className="mapping-errors">
        {lines.map((line) => (
          <li key={line}>{line}</li>
        ))}
      </ul>
    </div>
  );
}

/** A labelled control with a help line under it. */
function Field({
  label,
  help,
  children,
  className = "",
}: {
  label: string;
  help?: ReactNode;
  children: (id: string, helpId: string | undefined) => ReactNode;
  className?: string;
}) {
  const id = useId();
  const helpId = help ? `${id}-help` : undefined;
  return (
    <div className={`field ${className}`}>
      <label className="field-label" htmlFor={id}>
        {label}
      </label>
      {children(id, helpId)}
      {help && (
        <p className="field-help" id={helpId}>
          {help}
        </p>
      )}
    </div>
  );
}

interface EditorProps<T> {
  set: ProfileSet<T>;
  catalog: MappingCatalog;
  onSaved: (mapping: Mapping) => void;
}

function useDraft<T>(set: ProfileSet<T>, kind: ProfileKind, onSaved: (mapping: Mapping) => void) {
  const [draft, setDraft] = useState<T>(() => structuredClone(set.active.definition));
  const [note, setNote] = useState("");
  const [saving, setSaving] = useState(false);
  const [errors, setErrors] = useState<string[] | null>(null);

  useEffect(() => {
    setDraft(structuredClone(set.active.definition));
  }, [set.active.version, set.active.definition]);

  const dirty = !sameDefinition(draft, set.active.definition);

  const save = async () => {
    setSaving(true);
    try {
      onSaved(await saveMapping(kind, draft, note.trim() || null));
      setNote("");
      setErrors(null);
    } catch (cause) {
      setErrors(messageLines(cause));
    } finally {
      setSaving(false);
    }
  };

  const load = (definition: T, restoreNote: string) => {
    setDraft(structuredClone(definition));
    setNote(restoreNote);
    setErrors(null);
  };

  return { draft, setDraft, note, setNote, saving, errors, dirty, save, load };
}

interface SectionProps<T> {
  title: string;
  lede: ReactNode;
  set: ProfileSet<T>;
  draft: ReturnType<typeof useDraft<T>>;
  actions?: ReactNode;
  children: ReactNode;
}

function Section<T>({ title, lede, set, draft, actions, children }: SectionProps<T>) {
  const builtin = set.history.find((version) => version.version === 1);
  return (
    <section className="panel mapping-section">
      <header className="mapping-section-head">
        <div>
          <h3>{title}</h3>
          <p className="panel-lede">{lede}</p>
        </div>
        <span className={`badge ${draft.dirty ? "badge-amber" : "badge-teal"}`}>
          {draft.dirty ? "Có thay đổi chưa lưu" : `Đang dùng ${versionLabel(set.active.version)}`}
        </span>
      </header>

      {children}

      {draft.errors && <ErrorList lines={draft.errors} />}

      <div className="mapping-save">
        <Field
          className="mapping-note"
          label="Ghi chú cho lần thay đổi này"
          help="Không bắt buộc. Giúp người sau hiểu vì sao cấu hình đổi."
        >
          {(id, helpId) => (
            <input
              id={id}
              aria-describedby={helpId}
              value={draft.note}
              placeholder="Ví dụ: tính cả phí ship vào đơn bán"
              onChange={(event) => draft.setNote(event.target.value)}
            />
          )}
        </Field>
        <div className="import-actions">
          <button
            type="button"
            className="button button-primary"
            onClick={draft.save}
            disabled={!draft.dirty || draft.saving}
          >
            {draft.saving ? "Đang lưu…" : "Lưu thay đổi"}
          </button>
          <button
            type="button"
            className="button button-secondary"
            onClick={() => draft.load(set.active.definition, "")}
            disabled={!draft.dirty}
          >
            Bỏ thay đổi
          </button>
          {builtin && set.active.version !== 1 && (
            <button
              type="button"
              className="link-button"
              onClick={() => draft.load(builtin.definition, "Về cấu hình mặc định")}
            >
              Về mặc định
            </button>
          )}
          {actions}
        </div>
      </div>

      <details className="mapping-history">
        <summary className="aside-label">Các phiên bản đã lưu · {set.history.length}</summary>
        <ol className="review-history">
          {set.history.map((version) => (
            <li key={version.version}>
              <span className="review-when">
                {versionLabel(version.version)} · {formatDateTime(version.createdAt)}
              </span>
              {version.version === set.active.version ? (
                <span className="badge badge-teal">đang dùng</span>
              ) : (
                <button
                  type="button"
                  className="link-button"
                  onClick={() =>
                    draft.load(version.definition, `Khôi phục phiên bản ${version.version}`)
                  }
                >
                  Dùng lại bản này
                </button>
              )}
              {version.note && <span className="review-note">{version.note}</span>}
            </li>
          ))}
        </ol>
      </details>
    </section>
  );
}

/** "Thử với một file": checks a workbook with the draft, writes nothing. */
function TryWithFile({ kind, definition }: { kind: ProfileKind; definition: unknown }) {
  const [report, setReport] = useState<ValidationReport | null>(null);
  const [error, setError] = useState<string[] | null>(null);
  const [busy, setBusy] = useState(false);
  const fileKind = kind === "DAILY_SUMMARY" ? "daily" : kind === "RETURN_DETAIL" ? "returns" : "invoices";

  const run = async () => {
    const path = await chooseWorkbook(fileKind);
    if (!path) {
      return;
    }
    setBusy(true);
    try {
      setReport(await checkWithMapping(kind, path, definition));
      setError(null);
    } catch (cause) {
      setReport(null);
      setError(messageLines(cause));
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <button
        type="button"
        className="button button-secondary"
        onClick={run}
        disabled={busy}
        title="Đọc thử một file bằng cấu hình đang sửa. Không nhập gì vào sổ."
      >
        {busy ? "Đang đọc thử…" : "Thử với một file…"}
      </button>
      {(report || error) && (
        <div className="mapping-try">
          {error && <ErrorList lines={error} />}
          {report && <ValidationSummary report={report} />}
        </div>
      )}
    </>
  );
}

/** A sum of end-of-day columns: each row is "cộng/trừ" + column. */
function TermList({
  terms,
  catalog,
  onChange,
  addLabel,
  describedBy,
}: {
  terms: ReportTerm[];
  catalog: MappingCatalog;
  onChange: (terms: ReportTerm[]) => void;
  addLabel: string;
  describedBy?: string;
}) {
  const update = (index: number, change: Partial<ReportTerm>) =>
    onChange(terms.map((term, i) => (i === index ? { ...term, ...change } : term)));
  const unused = catalog.reportFields.find((field) => !terms.some((term) => term.field === field.key));

  return (
    <div className="term-list" aria-describedby={describedBy}>
      {terms.map((term, index) => (
        <div key={index} className="term-row">
          <Select
            aria-label="Cộng hay trừ cột này"
            value={term.negate ? "-" : "+"}
            onChange={(event) => update(index, { negate: event.target.value === "-" })}
          >
            <option value="+">{index === 0 ? "lấy" : "cộng"}</option>
            <option value="-">{index === 0 ? "đổi dấu" : "trừ"}</option>
          </Select>
          <div className="term-field">
            <Select
              aria-label="Cột trong báo cáo cuối ngày"
              value={term.field}
              onChange={(event) => update(index, { field: event.target.value })}
            >
              {catalog.reportFields.map((field) => (
                <option key={field.key} value={field.key} title={field.description}>
                  {field.label}
                </option>
              ))}
            </Select>
            <span className="term-help">{fieldDescription(catalog.reportFields, term.field)}</span>
          </div>
          {terms.length > 1 && (
            <button
              type="button"
              className="link-button"
              onClick={() => onChange(terms.filter((_, i) => i !== index))}
            >
              Bỏ
            </button>
          )}
        </div>
      ))}
      {unused && (
        <button
          type="button"
          className="link-button"
          onClick={() => onChange([...terms, { field: unused.key, negate: false }])}
        >
          {addLabel}
        </button>
      )}
    </div>
  );
}

// ---------------------------------------------------------------------------
// Steps 2 and 4: comparison rules
// ---------------------------------------------------------------------------

export function RulesEditor({ set, catalog, onSaved }: EditorProps<ReconcileProfile>) {
  const draft = useDraft(set, "RECONCILE", onSaved);
  const { pairs, return_pairing: pairing } = draft.draft;
  const setPairs = (next: ComparisonPair[]) => draft.setDraft({ ...draft.draft, pairs: next });
  const setPairing = (change: Partial<ReturnPairing>) =>
    draft.setDraft({ ...draft.draft, return_pairing: { ...pairing, ...change } });

  return (
    <Section
      title="Quy tắc so sánh"
      lede="Chỉnh bước 2 và bước 4. Các thay đổi áp dụng cho lần chạy đối soát sau khi lưu."
      set={set}
      draft={draft}
    >
      <div className="step-block">
        <h4>
          <span className="step-tag">Bước 2</span> So hóa đơn với báo cáo cuối ngày
        </h4>
        <p className="panel-lede">
          App ghép hai file theo <strong>mã hóa đơn</strong> (vd. HD300227). Với mỗi hóa đơn có ở cả
          hai file, mỗi phép so dưới đây lấy số trong <strong>báo cáo cuối ngày</strong> (cộng mọi dòng
          của hóa đơn đó, vì một hóa đơn trả bằng nhiều cách sẽ nằm ở nhiều dòng) rồi so với số trong{" "}
          <strong>chi tiết hóa đơn</strong>. Lệch nhau thì báo lỗi.
        </p>

        <ol className="pair-list">
          {pairs.map((pair, index) => (
            <PairCard
              key={index}
              pair={pair}
              index={index}
              catalog={catalog}
              onChange={(next) => setPairs(pairs.map((p, i) => (i === index ? next : p)))}
              onRemove={() => setPairs(pairs.filter((_, i) => i !== index))}
            />
          ))}
        </ol>
        <button
          type="button"
          className="button button-secondary"
          disabled={pairs.length >= catalog.maxPairs}
          onClick={() => setPairs([...pairs, newPair(pairs, catalog)])}
        >
          + Thêm một phép so
        </button>
      </div>

      <div className="step-block">
        <h4>
          <span className="step-tag">Bước 4</span> Báo cáo cuối ngày tự ghép đơn trả với đơn bán
        </h4>
        <p className="panel-lede">
          Báo cáo cuối ngày có cả đơn bán (mã HD…, số tiền dương) và đơn trả (mã CHHD…, TH…, số tiền
          âm). Khi khách đổi hàng, đơn trả phải đi kèm một đơn bán mới. App tìm đơn bán đó và kiểm
          tra hai số tiền cộng lại bằng 0.
        </p>

        <label className="pair-toggle">
          <input
            type="checkbox"
            checked={pairing.enabled}
            onChange={(event) => setPairing({ enabled: event.target.checked })}
          />
          <span>Dùng bước này</span>
        </label>

        <fieldset className="pairing-keys" disabled={!pairing.enabled}>
          <legend className="field-label">Đơn bán được coi là đi kèm đơn trả khi</legend>
          <label className="pair-toggle">
            <input
              type="checkbox"
              checked={pairing.match_customer}
              onChange={(event) => setPairing({ match_customer: event.target.checked })}
            />
            <span>cùng tên khách hàng (cột Khách hàng)</span>
          </label>
          <label className="pair-toggle">
            <input
              type="checkbox"
              checked={pairing.match_staff}
              onChange={(event) => setPairing({ match_staff: event.target.checked })}
            />
            <span>cùng nhân viên ra đơn (cột Nhân viên)</span>
          </label>
          <p className="field-help">
            Tên được so không phân biệt chữ hoa/thường và khoảng trắng thừa.
          </p>
        </fieldset>

        <div className="pair-sides" aria-disabled={!pairing.enabled}>
          <div className="pair-side">
            <p className="field-label">Số tiền của đơn bán</p>
            <p className="field-help">
              Mặc định chỉ lấy Tổng tiền hàng. Muốn tính cả phí ship thì cộng thêm cột “Thu khác”.
            </p>
            <TermList
              terms={pairing.sale}
              catalog={catalog}
              onChange={(sale) => setPairing({ sale })}
              addLabel="+ Cộng thêm một cột vào đơn bán"
            />
          </div>
          <span className="pair-equals">cộng với</span>
          <div className="pair-side">
            <p className="field-label">Số tiền của đơn trả</p>
            <p className="field-help">Đơn trả thường không có phụ thu, nên mặc định chỉ lấy Tổng tiền hàng.</p>
            <TermList
              terms={pairing.return}
              catalog={catalog}
              onChange={(next) => setPairing({ return: next })}
              addLabel="+ Cộng thêm một cột vào đơn trả"
            />
          </div>
        </div>

        <p className="pair-formula">
          {pairingSentence(pairing, catalog)} Nếu có nhiều đơn bán phù hợp, app chọn đơn có số tiền
          khớp và gần giờ đơn trả nhất; mỗi đơn bán chỉ ghép với một đơn trả.
        </p>
        <p className="field-help">
          Ví dụ: đơn bán 367.000 (phí ship 25.000 ghi riêng ở Thu khác) và đơn trả −367.000 → khớp
          khi chỉ lấy Tổng tiền hàng; nếu cộng thêm Thu khác thì đơn bán thành 392.000 và bị báo lệch
          25.000.
        </p>
      </div>
    </Section>
  );
}

function PairCard({
  pair,
  index,
  catalog,
  onChange,
  onRemove,
}: {
  pair: ComparisonPair;
  index: number;
  catalog: MappingCatalog;
  onChange: (pair: ComparisonPair) => void;
  onRemove: () => void;
}) {
  const update = (change: Partial<ComparisonPair>) => onChange({ ...pair, ...change });
  const reportHelp = useId();

  return (
    <li className={`pair-card${pair.enabled ? "" : " is-off"}`}>
      <div className="pair-head">
        <label className="pair-toggle">
          <input
            type="checkbox"
            checked={pair.enabled}
            onChange={(event) => update({ enabled: event.target.checked })}
          />
          <span>{pair.enabled ? `Phép so ${index + 1} · đang dùng` : `Phép so ${index + 1} · đang tắt`}</span>
        </label>
        <button type="button" className="link-button" onClick={onRemove}>
          Xóa phép so này
        </button>
      </div>

      <div className="pair-names">
        <Field label="Tên phép so" help="Tên hiện trong kết quả đối soát khi hai số lệch nhau.">
          {(id, helpId) => (
            <input
              id={id}
              aria-describedby={helpId}
              value={pair.label}
              onChange={(event) => update({ label: event.target.value })}
            />
          )}
        </Field>
        <Field
          className="pair-code"
          label="Mã ngắn"
          help="Để tra cứu và lọc kết quả. 2–10 chữ in hoa hoặc số."
        >
          {(id, helpId) => (
            <input
              id={id}
              aria-describedby={helpId}
              value={pair.code}
              maxLength={10}
              onChange={(event) => update({ code: event.target.value.toUpperCase() })}
            />
          )}
        </Field>
      </div>

      <div className="pair-sides">
        <div className="pair-side">
          <p className="field-label">Số trong file Báo cáo cuối ngày</p>
          <p className="field-help" id={reportHelp}>
            Cộng các cột sau trên mọi dòng của hóa đơn.
          </p>
          <TermList
            terms={pair.report}
            catalog={catalog}
            onChange={(report) => update({ report })}
            addLabel="+ Cộng thêm một cột"
            describedBy={reportHelp}
          />
        </div>

        <span className="pair-equals">phải bằng</span>

        <Field
          className="pair-side"
          label="Số trong file Chi tiết hóa đơn"
          help={fieldDescription(catalog.detailFields, pair.detail)}
        >
          {(id, helpId) => (
            <Select
              id={id}
              aria-describedby={helpId}
              value={pair.detail}
              onChange={(event) => update({ detail: event.target.value })}
            >
              {catalog.detailFields.map((field) => (
                <option key={field.key} value={field.key} title={field.description}>
                  {field.label}
                </option>
              ))}
            </Select>
          )}
        </Field>
      </div>

      <p className="pair-formula">{pairFormula(pair, catalog)}</p>
    </li>
  );
}

// ---------------------------------------------------------------------------
// Where each file keeps its values
// ---------------------------------------------------------------------------

function ColumnInput({
  value,
  label,
  describedBy,
  onChange,
}: {
  value: string;
  label: string;
  describedBy?: string;
  onChange: (value: string) => void;
}) {
  const valid = isColumnLetter(value);
  return (
    <input
      className={`column-input${valid ? "" : " is-invalid"}`}
      aria-label={label}
      aria-invalid={!valid}
      aria-describedby={describedBy}
      value={value}
      maxLength={3}
      onChange={(event) => onChange(event.target.value.toUpperCase())}
    />
  );
}

export function DailyEditor({ set, catalog, onSaved }: EditorProps<DailyProfile>) {
  const draft = useDraft(set, "DAILY_SUMMARY", onSaved);
  const profile = draft.draft;
  const label = (key: string) => catalog.dailyFields.find((field) => field.key === key)?.label ?? key;

  const updateColumn = (index: number, change: Partial<DailyColumn>) =>
    draft.setDraft({
      ...profile,
      columns: profile.columns.map((column, i) => (i === index ? { ...column, ...change } : column)),
    });

  return (
    <Section
      title="File Báo cáo cuối ngày (BAO CAO CUOI NGAY …)"
      lede={
        <>
          Các cột tiền của file này không có tiêu đề riêng nên app đọc theo{" "}
          <strong>chữ cái cột Excel</strong> (A, B, C…). Để không đọc nhầm khi KiotViet chèn thêm
          cột, mỗi cột có một <strong>chữ để kiểm tra</strong>: app tìm chữ đó ở dòng tiêu đề; nếu
          chữ bị lệch sang cột khác, file bị chặn và app chỉ rõ chỗ lệch.
        </>
      }
      set={set}
      draft={draft}
      actions={<TryWithFile kind="DAILY_SUMMARY" definition={profile} />}
    >
      <div className="mapping-inline">
        <Field
          label="Chữ ở ô đầu bảng"
          help="Dòng có chữ này là dòng tiêu đề; số liệu bắt đầu ngay bên dưới."
        >
          {(id, helpId) => (
            <input
              id={id}
              aria-describedby={helpId}
              value={profile.header_label}
              onChange={(event) => draft.setDraft({ ...profile, header_label: event.target.value })}
            />
          )}
        </Field>
        <Field label="Cột mã hóa đơn" help="Cột chứa mã HD…, CHHD…, TH… (mặc định cột B).">
          {(_, helpId) => (
            <ColumnInput
              label="Cột mã hóa đơn"
              describedBy={helpId}
              value={profile.code_column}
              onChange={(value) => draft.setDraft({ ...profile, code_column: value })}
            />
          )}
        </Field>
      </div>

      <div className="table-frame mapping-table">
        <table>
          <thead>
            <tr>
              <th>Thông tin cần đọc</th>
              <th title="Chữ cái cột Excel chứa số liệu">Đọc ở cột</th>
              <th title="Chữ phải có ở dòng tiêu đề để chắc cột không bị lệch">Chữ để kiểm tra</th>
              <th title="Cột Excel nơi chữ kiểm tra phải nằm">Chữ đó nằm ở cột</th>
              <th aria-label="Thao tác" />
            </tr>
          </thead>
          <tbody>
            {profile.columns.map((column, index) => (
              <tr key={index}>
                <td>
                  <Select
                    aria-label="Thông tin cần đọc"
                    value={column.field}
                    onChange={(event) => updateColumn(index, { field: event.target.value })}
                  >
                    {catalog.dailyFields.map((field) => (
                      <option key={field.key} value={field.key} title={field.description}>
                        {field.label}
                        {field.required ? " *" : ""}
                      </option>
                    ))}
                  </Select>
                  <span className="term-help">{fieldDescription(catalog.dailyFields, column.field)}</span>
                </td>
                <td>
                  <ColumnInput
                    label={`Cột đọc ${label(column.field)}`}
                    value={column.column}
                    onChange={(value) => updateColumn(index, { column: value })}
                  />
                </td>
                <td>
                  <input
                    aria-label={`Chữ để kiểm tra cột ${label(column.field)}`}
                    placeholder="(không kiểm tra)"
                    value={column.header?.label ?? ""}
                    onChange={(event) => {
                      const text = event.target.value;
                      updateColumn(index, {
                        header: text
                          ? { label: text, column: column.header?.column ?? column.column }
                          : null,
                      });
                    }}
                  />
                </td>
                <td>
                  {column.header ? (
                    <ColumnInput
                      label={`Cột của chữ kiểm tra ${label(column.field)}`}
                      value={column.header.column}
                      onChange={(value) =>
                        updateColumn(index, {
                          header: { label: column.header?.label ?? "", column: value },
                        })
                      }
                    />
                  ) : (
                    <span className="muted">—</span>
                  )}
                </td>
                <td>
                  <button
                    type="button"
                    className="link-button"
                    onClick={() =>
                      draft.setDraft({
                        ...profile,
                        columns: profile.columns.filter((_, i) => i !== index),
                      })
                    }
                  >
                    Xóa
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className="finding-sub">
        * bắt buộc. Chữ kiểm tra có thể nằm lệch một cột so với số liệu vì file gộp ô tiêu đề (vd.
        “Tổng tiền hàng” ở cột L nhưng số ở cột M); mặc định đã đúng với file 3.12.26.
      </p>
      <button
        type="button"
        className="button button-secondary"
        onClick={() =>
          draft.setDraft({
            ...profile,
            columns: [...profile.columns, { field: catalog.dailyFields[0].key, column: "A", header: null }],
          })
        }
      >
        + Thêm cột
      </button>
    </Section>
  );
}

/**
 * Columns of an export with one header row (invoice detail, returns). The
 * user reads the header row of a real file and picks, for each field, one
 * of the file's columns; "Tự gán theo tên" fills the ones with the same name.
 * Only labels and column letters are read from the file, never data values.
 */
export function HeaderEditor<P extends InvoiceProfile | ReturnProfile>({
  kind,
  title,
  lede,
  fields: catalogFields,
  set,
  onSaved,
}: EditorProps<P> & { kind: ProfileKind; title: string; lede: string; fields: MappingField[] }) {
  const draft = useDraft(set, kind, onSaved);
  const fields = draft.draft.fields;
  const [headers, setHeaders] = useState<WorkbookHeaders | null>(null);
  const [reading, setReading] = useState(false);
  const [readError, setReadError] = useState<string[] | null>(null);
  const [matched, setMatched] = useState<string | null>(null);
  const labels = headers?.columns.map((column) => column.label) ?? [];
  const fileKind = kind === "RETURN_DETAIL" ? "returns" : "invoices";

  const setField = (key: string, value: string) =>
    draft.setDraft({ ...draft.draft, fields: { ...fields, [key]: value } });

  const readHeaders = async () => {
    const path = await chooseWorkbook(fileKind);
    if (!path) {
      return;
    }
    setReading(true);
    try {
      setHeaders(await readWorkbookHeaders(path));
      setReadError(null);
      setMatched(null);
    } catch (cause) {
      setReadError(messageLines(cause));
    } finally {
      setReading(false);
    }
  };

  const match = () => {
    const result = autoMatch(catalogFields, fields, labels);
    draft.setDraft({ ...draft.draft, fields: result.fields });
    setMatched(
      result.changed.length === 0
        ? "Không có trường nào cần đổi."
        : `Đã gán ${formatNumber(result.changed.length)} trường theo tên cột trong tệp.`,
    );
  };

  const unused = headers ? unusedColumns(headers.columns, fields) : [];
  /** The file's spelling of a mapped header, when the file has it. */
  const fileLabel = (value: string) => headers?.columns.find((column) => inFile(value, [column.label]))?.label;

  return (
    <Section
      title={title}
      lede={lede}
      set={set}
      draft={draft}
      actions={<TryWithFile kind={kind} definition={draft.draft} />}
    >
      <div className="mapping-file-bar">
        <button type="button" className="button button-secondary" onClick={readHeaders} disabled={reading}>
          {reading ? "Đang đọc tiêu đề…" : headers ? "Đọc tệp khác…" : "Đọc tiêu đề từ tệp…"}
        </button>
        {headers ? (
          <>
            <span className="finding-sub">
              {headers.fileName} · dòng tiêu đề {formatNumber(headers.headerRow)} ·{" "}
              {formatNumber(headers.columns.length)} cột
            </span>
            <button type="button" className="button button-secondary" onClick={match}>
              Tự gán theo tên
            </button>
          </>
        ) : (
          <span className="finding-sub">
            Chọn một tệp mẫu để chọn cột từ danh sách tiêu đề thật của tệp. App chỉ đọc dòng tiêu đề, không đọc số
            liệu.
          </span>
        )}
      </div>
      {readError && <ErrorList lines={readError} />}
      {matched && (
        <p className="mapping-matched" role="status">
          {matched}
        </p>
      )}

      <div className="table-frame mapping-table">
        <table>
          <thead>
            <tr>
              <th>Thông tin</th>
              <th>Thuộc về</th>
              <th title="Tên cột đúng như dòng tiêu đề trong file Excel">Cột trong file</th>
              {headers && <th>Trong tệp đã đọc</th>}
            </tr>
          </thead>
          <tbody>
            {catalogFields.map((field) => {
              const value = fields[field.key] ?? "";
              const missing = field.required && !value.trim();
              const found = value.trim() ? fileLabel(value) : undefined;
              return (
                <tr key={field.key}>
                  <td>
                    {field.label}
                    {field.required && <span className="required-mark"> * bắt buộc</span>}
                  </td>
                  <td className="muted">{field.level === "line" ? "Từng sản phẩm" : "Cả đơn"}</td>
                  <td>
                    {headers ? (
                      <Select
                        className={missing ? "is-invalid" : undefined}
                        aria-invalid={missing}
                        aria-label={`Cột của ${field.label}`}
                        value={found ?? value}
                        onChange={(event) => setField(field.key, event.target.value)}
                      >
                        <option value="">(không đọc)</option>
                        {value.trim() !== "" && !found && <option value={value}>{value} (không có trong tệp)</option>}
                        {headers.columns.map((column) => (
                          <option key={column.column} value={column.label}>
                            {column.column} · {column.label}
                          </option>
                        ))}
                      </Select>
                    ) : (
                      <input
                        className={missing ? "is-invalid" : undefined}
                        aria-invalid={missing}
                        aria-label={`Tên cột của ${field.label}`}
                        placeholder="(để trống = không đọc)"
                        value={value}
                        onChange={(event) => setField(field.key, event.target.value)}
                      />
                    )}
                  </td>
                  {headers && (
                    <td>
                      {!value.trim() ? (
                        <span className="muted">Không đọc</span>
                      ) : found ? (
                        <span className="badge badge-teal">Có</span>
                      ) : (
                        <span className="badge badge-amber">Không thấy</span>
                      )}
                    </td>
                  )}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>

      {headers && unused.length > 0 && (
        <details className="mapping-unused">
          <summary className="aside-label">Cột trong tệp chưa dùng · {formatNumber(unused.length)}</summary>
          <p className="finding-sub">
            App chưa có trường nào cho các cột này nên không đọc chúng. Muốn đọc thêm cột mới cần một yêu cầu thay đổi
            được duyệt.
          </p>
          <ul className="mapping-unused-list">
            {unused.map((column) => (
              <li key={column.column}>
                <span className="mono">{column.column}</span> {column.label}
              </li>
            ))}
          </ul>
        </details>
      )}
    </Section>
  );
}

/**
 * Short codes of the source files (owner, 05/12/2026). Written in step names
 * and descriptions; they never change how a file is read or compared.
 */
function SourceCodesEditor({ set, catalog, onSaved }: EditorProps<SourceCodes>) {
  const draft = useDraft(set, "SOURCE_CODES", onSaved);
  const codes = draft.draft.codes;
  return (
    <Section
      title="Mã các loại tệp"
      lede="Mã viết tắt app dùng khi gọi tên từng loại tệp trong quy trình và mô tả bước. Chỉ đổi cách hiển thị, không đổi cách đọc hay so số liệu."
      set={set}
      draft={draft}
    >
      <div className="table-frame mapping-table">
        <table>
          <thead>
            <tr>
              <th>Loại tệp</th>
              <th>Mã mặc định</th>
              <th title="Chữ in hoa A–Z và số, tối đa 10 ký tự, không trùng nhau">Mã đang dùng</th>
            </tr>
          </thead>
          <tbody>
            {catalog.sourceKinds.map((source) => (
              <tr key={source.kind}>
                <td>{source.name}</td>
                <td className="mono muted">{source.defaultCode}</td>
                <td>
                  <input
                    className="mono"
                    aria-label={`Mã của ${source.name}`}
                    value={codes[source.kind] ?? ""}
                    maxLength={10}
                    onChange={(event) =>
                      draft.setDraft({ codes: { ...codes, [source.kind]: cleanCode(event.target.value) } })
                    }
                  />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </Section>
  );
}
