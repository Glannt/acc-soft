import { useEffect, useState } from "react";
import type { ReactNode } from "react";

import { checkWithMapping, chooseWorkbook, getMapping, saveMapping } from "../api";
import { formatDateTime } from "../lib/format";
import {
  isColumnLetter,
  messageLines,
  newPair,
  pairFormula,
  sameDefinition,
  versionLabel,
} from "../lib/mapping";
import type {
  ComparisonPair,
  DailyColumn,
  DailyProfile,
  InvoiceProfile,
  Mapping,
  MappingCatalog,
  ProfileKind,
  ProfileSet,
  ReconcileProfile,
  ValidationReport,
} from "../types";
import { ValidationSummary } from "./ValidationSummary";

/**
 * WF-003: where each field of the two KiotViet exports is read, and which
 * end-of-day field is compared with which invoice-detail field. Every save is
 * a new version; imports and audit runs record the version they used. The
 * Rust core validates; this screen only edits a draft.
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

  return (
    <div className="mapping">
      <header className="data-heading">
        <div>
          <p className="eyebrow">Cấu hình đối soát</p>
          <h2>Đối chiếu cái gì với cái gì</h2>
        </div>
        <p className="data-note">
          Mỗi lần lưu tạo phiên bản mới. Lần nhập và lần đối soát cũ giữ phiên bản đã dùng.
        </p>
      </header>

      <PairsEditor set={mapping.reconcile} catalog={mapping.catalog} onSaved={setMapping} />
      <DailyEditor set={mapping.daily} catalog={mapping.catalog} onSaved={setMapping} />
      <InvoiceEditor set={mapping.invoice} catalog={mapping.catalog} onSaved={setMapping} />
    </div>
  );
}

// ---------------------------------------------------------------------------
// Shared: draft, save, history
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
          {draft.dirty ? "Bản nháp chưa lưu" : `Đang dùng ${versionLabel(set.active.version)}`}
        </span>
      </header>

      {children}

      {draft.errors && <ErrorList lines={draft.errors} />}

      <div className="mapping-save">
        <label className="mapping-note">
          <span className="aside-label">Ghi chú thay đổi</span>
          <input
            value={draft.note}
            placeholder="Ví dụ: KiotViet thêm cột “Mã vận đơn”"
            onChange={(event) => draft.setNote(event.target.value)}
          />
        </label>
        <div className="import-actions">
          <button
            type="button"
            className="button button-primary"
            onClick={draft.save}
            disabled={!draft.dirty || draft.saving}
          >
            {draft.saving ? "Đang lưu…" : "Lưu phiên bản mới"}
          </button>
          <button
            type="button"
            className="button button-secondary"
            onClick={() => draft.load(set.active.definition, "")}
            disabled={!draft.dirty}
          >
            Hoàn tác
          </button>
          {builtin && set.active.version !== 1 && (
            <button
              type="button"
              className="link-button"
              onClick={() => draft.load(builtin.definition, "Về mặc định (v1)")}
            >
              Về mặc định
            </button>
          )}
          {actions}
        </div>
      </div>

      <details className="mapping-history">
        <summary className="aside-label">Lịch sử · {set.history.length} phiên bản</summary>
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
                  Nạp vào bản nháp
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

/** "Kiểm tra thử với tệp…": validates a workbook with the draft, writes nothing. */
function TryWithFile({ kind, definition }: { kind: ProfileKind; definition: unknown }) {
  const [report, setReport] = useState<ValidationReport | null>(null);
  const [error, setError] = useState<string[] | null>(null);
  const [busy, setBusy] = useState(false);

  const run = async () => {
    const path = await chooseWorkbook(kind === "DAILY_SUMMARY" ? "daily" : "invoices");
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
      <button type="button" className="button button-secondary" onClick={run} disabled={busy}>
        {busy ? "Đang kiểm tra…" : "Kiểm tra thử với tệp…"}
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

// ---------------------------------------------------------------------------
// Comparison pairs
// ---------------------------------------------------------------------------

function PairsEditor({ set, catalog, onSaved }: EditorProps<ReconcileProfile>) {
  const draft = useDraft(set, "RECONCILE", onSaved);
  const pairs = draft.draft.pairs;

  const update = (index: number, change: Partial<ComparisonPair>) =>
    draft.setDraft({
      pairs: pairs.map((pair, i) => (i === index ? { ...pair, ...change } : pair)),
    });
  const remove = (index: number) => draft.setDraft({ pairs: pairs.filter((_, i) => i !== index) });

  return (
    <Section
      title="Cặp đối soát"
      lede={
        <>
          Với mỗi mã hóa đơn có ở cả hai tệp, tổng các trường bên trái (cộng mọi dòng của chứng từ
          trong báo cáo) phải bằng trường bên phải. <code>BC01</code> (hóa đơn chỉ có ở một tệp)
          luôn chạy.
        </>
      }
      set={set}
      draft={draft}
    >
      <ol className="pair-list">
        {pairs.map((pair, index) => (
          <li key={index} className={`pair-card${pair.enabled ? "" : " is-off"}`}>
            <div className="pair-head">
              <label className="pair-toggle">
                <input
                  type="checkbox"
                  checked={pair.enabled}
                  onChange={(event) => update(index, { enabled: event.target.checked })}
                />
                <span>{pair.enabled ? "Đang bật" : "Đang tắt"}</span>
              </label>
              <label className="pair-code">
                <span className="sr-only">Mã quy tắc</span>
                <input
                  value={pair.code}
                  maxLength={10}
                  onChange={(event) => update(index, { code: event.target.value.toUpperCase() })}
                />
              </label>
              <label className="pair-label">
                <span className="sr-only">Tên cặp</span>
                <input value={pair.label} onChange={(event) => update(index, { label: event.target.value })} />
              </label>
              <button type="button" className="link-button" onClick={() => remove(index)}>
                Xóa
              </button>
            </div>

            <div className="pair-sides">
              <div className="pair-side">
                <span className="aside-label">Báo cáo cuối ngày</span>
                {pair.report.map((term, termIndex) => (
                  <span key={termIndex} className="pair-term">
                    <select
                      aria-label="Dấu"
                      value={term.negate ? "-" : "+"}
                      onChange={(event) =>
                        update(index, {
                          report: pair.report.map((t, i) =>
                            i === termIndex ? { ...t, negate: event.target.value === "-" } : t,
                          ),
                        })
                      }
                    >
                      <option value="+">+</option>
                      <option value="-">−</option>
                    </select>
                    <select
                      aria-label="Trường báo cáo"
                      value={term.field}
                      onChange={(event) =>
                        update(index, {
                          report: pair.report.map((t, i) =>
                            i === termIndex ? { ...t, field: event.target.value } : t,
                          ),
                        })
                      }
                    >
                      {catalog.reportFields.map((field) => (
                        <option key={field.key} value={field.key}>
                          {field.label}
                        </option>
                      ))}
                    </select>
                    {pair.report.length > 1 && (
                      <button
                        type="button"
                        className="link-button"
                        aria-label="Bỏ trường này"
                        onClick={() =>
                          update(index, { report: pair.report.filter((_, i) => i !== termIndex) })
                        }
                      >
                        ×
                      </button>
                    )}
                  </span>
                ))}
                <button
                  type="button"
                  className="link-button"
                  onClick={() =>
                    update(index, {
                      report: [
                        ...pair.report,
                        {
                          field:
                            catalog.reportFields.find(
                              (field) => !pair.report.some((term) => term.field === field.key),
                            )?.key ?? catalog.reportFields[0].key,
                          negate: false,
                        },
                      ],
                    })
                  }
                >
                  + cộng thêm trường
                </button>
              </div>

              <span className="pair-equals" aria-hidden="true">
                =
              </span>

              <label className="pair-side">
                <span className="aside-label">Chi tiết hóa đơn</span>
                <select value={pair.detail} onChange={(event) => update(index, { detail: event.target.value })}>
                  {catalog.detailFields.map((field) => (
                    <option key={field.key} value={field.key}>
                      {field.label}
                    </option>
                  ))}
                </select>
              </label>
            </div>
            <p className="pair-formula">{pairFormula(pair, catalog)}</p>
          </li>
        ))}
      </ol>
      <button
        type="button"
        className="button button-secondary"
        disabled={pairs.length >= catalog.maxPairs}
        onClick={() => draft.setDraft({ pairs: [...pairs, newPair(pairs, catalog)] })}
      >
        + Thêm cặp đối soát
      </button>
    </Section>
  );
}

// ---------------------------------------------------------------------------
// End-of-day report: column letters
// ---------------------------------------------------------------------------

function ColumnInput({
  value,
  label,
  onChange,
}: {
  value: string;
  label: string;
  onChange: (value: string) => void;
}) {
  const valid = isColumnLetter(value);
  return (
    <input
      className={`column-input${valid ? "" : " is-invalid"}`}
      aria-label={label}
      aria-invalid={!valid}
      value={value}
      maxLength={3}
      onChange={(event) => onChange(event.target.value.toUpperCase())}
    />
  );
}

function DailyEditor({ set, catalog, onSaved }: EditorProps<DailyProfile>) {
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
      title="Báo cáo cuối ngày · vị trí cột"
      lede={
        <>
          Tệp này không có tiêu đề rõ cho từng cột tiền nên đọc theo <strong>chữ cái cột</strong>.
          Mỗi cột có một tiêu đề kiểm tra: nếu KiotViet chèn thêm cột, tiêu đề lệch chỗ và tệp bị
          chặn thay vì đọc sai.
        </>
      }
      set={set}
      draft={draft}
      actions={<TryWithFile kind="DAILY_SUMMARY" definition={profile} />}
    >
      <div className="mapping-inline">
        <label>
          <span className="aside-label">Tiêu đề dòng bắt đầu</span>
          <input
            value={profile.header_label}
            onChange={(event) => draft.setDraft({ ...profile, header_label: event.target.value })}
          />
        </label>
        <label>
          <span className="aside-label">Cột mã chứng từ</span>
          <ColumnInput
            label="Cột mã chứng từ"
            value={profile.code_column}
            onChange={(value) => draft.setDraft({ ...profile, code_column: value })}
          />
        </label>
      </div>

      <div className="table-frame mapping-table">
        <table>
          <thead>
            <tr>
              <th>Trường</th>
              <th>Cột dữ liệu</th>
              <th>Tiêu đề kiểm tra</th>
              <th>Ô tiêu đề</th>
              <th aria-label="Thao tác" />
            </tr>
          </thead>
          <tbody>
            {profile.columns.map((column, index) => (
              <tr key={index}>
                <td>
                  <select
                    aria-label="Trường"
                    value={column.field}
                    onChange={(event) => updateColumn(index, { field: event.target.value })}
                  >
                    {catalog.dailyFields.map((field) => (
                      <option key={field.key} value={field.key}>
                        {field.label}
                        {field.required ? " *" : ""}
                      </option>
                    ))}
                  </select>
                </td>
                <td>
                  <ColumnInput
                    label={`Cột dữ liệu của ${label(column.field)}`}
                    value={column.column}
                    onChange={(value) => updateColumn(index, { column: value })}
                  />
                </td>
                <td>
                  <input
                    aria-label={`Tiêu đề kiểm tra của ${label(column.field)}`}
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
                      label={`Ô tiêu đề của ${label(column.field)}`}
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
        * trường bắt buộc. “SL (dòng tổng)” có thể có nhiều cột; ô có số đầu tiên được dùng.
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

// ---------------------------------------------------------------------------
// Invoice detail: header labels
// ---------------------------------------------------------------------------

function InvoiceEditor({ set, catalog, onSaved }: EditorProps<InvoiceProfile>) {
  const draft = useDraft(set, "INVOICE_DETAIL", onSaved);
  const fields = draft.draft.fields;

  return (
    <Section
      title="Chi tiết hóa đơn · tên cột"
      lede={
        <>
          Tệp này có một dòng tiêu đề nên đọc theo <strong>tên cột</strong>; thứ tự cột không quan
          trọng. Khi KiotViet đổi tên cột, sửa tên ở đây. Để trống = không đọc trường đó.
        </>
      }
      set={set}
      draft={draft}
      actions={<TryWithFile kind="INVOICE_DETAIL" definition={draft.draft} />}
    >
      <div className="table-frame mapping-table">
        <table>
          <thead>
            <tr>
              <th>Trường</th>
              <th>Cấp</th>
              <th>Tên cột trong tệp</th>
            </tr>
          </thead>
          <tbody>
            {catalog.invoiceFields.map((field) => {
              const value = fields[field.key] ?? "";
              const missing = field.required && !value.trim();
              return (
                <tr key={field.key}>
                  <td>
                    {field.label}
                    {field.required && <span className="required-mark"> *</span>}
                  </td>
                  <td className="muted">{field.level === "line" ? "Dòng hàng" : "Hóa đơn"}</td>
                  <td>
                    <input
                      className={missing ? "is-invalid" : undefined}
                      aria-invalid={missing}
                      aria-label={`Tên cột của ${field.label}`}
                      placeholder="(không đọc)"
                      value={value}
                      onChange={(event) =>
                        draft.setDraft({ fields: { ...fields, [field.key]: event.target.value } })
                      }
                    />
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </Section>
  );
}
