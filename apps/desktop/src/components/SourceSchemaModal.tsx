import { useEffect, useRef, useState } from "react";

import {
  chooseWorkbook,
  inspectWorkbookColumns,
  isDesktop,
  listSourceSchemas,
  previewSourceTable,
  saveSourceSchema,
} from "../api";
import { formatNumber } from "../lib/format";
import { messageLines } from "../lib/mapping";
import {
  COLUMN_TYPES,
  blankColumn,
  draftProblems,
  emptyDraft,
  fromDefinition,
  includedState,
  keyFromLabel,
  mergeInspection,
  setAllIncluded,
  toDefinition,
} from "../lib/sourceSchema";
import type { ColumnDraft, ReadMode, SchemaDraft } from "../lib/sourceSchema";
import type {
  ColumnType,
  DefinitionVersion,
  ReconcilePreviewSide,
  SourceSchemaDefinition,
  WorkbookColumns,
} from "../types";
import { Select } from "./Select";
import { TableIssues } from "./TableIssues";

type Saved = DefinitionVersion<SourceSchemaDefinition>;

const STATUS_LABEL: Record<string, string> = {
  DRAFT: "Nháp",
  VALIDATED: "Đã kiểm tra",
  APPROVED: "Đã duyệt",
  ACTIVE: "Đang dùng",
  DEPRECATED: "Ngừng dùng",
  ARCHIVED: "Lưu trữ",
  REJECTED: "Từ chối",
};

const MODES: { mode: ReadMode; label: string; hint: string }[] = [
  { mode: "HEADER", label: "Theo tên cột", hint: "Tệp có một dòng tiêu đề; mỗi cột tìm theo tên." },
  { mode: "POSITION", label: "Theo chữ cột", hint: "Tệp không có tiêu đề rõ; mỗi cột là một chữ A, B, C…" },
  {
    mode: "KIOTVIET_DAILY_REPORT",
    label: "Báo cáo cuối ngày KiotViet",
    hint: "Cách đọc sẵn, 18 cột cố định; chỉ cần đặt tên và mã.",
  },
];

interface SourceSchemaModalProps {
  /** The step's name as shown on the canvas. */
  stepTitle: string;
  /** The schema key the step uses, if any. */
  schemaKey: string | null;
  onSaved: (saved: Saved) => void;
  onClose: () => void;
}

/**
 * WF-073, WF-083: declares the columns of an Excel file over the canvas.
 * Choosing a file lists its columns with a suggested type (CR-003); example
 * values are shown, never stored. Every save is a new version; on success the
 * parent closes the modal and confirms.
 */
export function SourceSchemaModal({ stepTitle, schemaKey, onSaved, onClose }: SourceSchemaModalProps) {
  const [schemas, setSchemas] = useState<Saved[] | null>(null);
  const [draft, setDraft] = useState<SchemaDraft>(emptyDraft);
  const [keyTouched, setKeyTouched] = useState(false);
  /** Key of the stored schema being edited; null = a new one. */
  const [existingKey, setExistingKey] = useState<string | null>(null);
  const [found, setFound] = useState<WorkbookColumns | null>(null);
  // The end-of-day preset: what a chosen file gives (WF-087).
  const [checked, setChecked] = useState<ReconcilePreviewSide | null>(null);
  const [busy, setBusy] = useState<"reading" | "saving" | null>(null);
  const [errors, setErrors] = useState<string[] | null>(null);
  const close = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    close.current?.focus();
    listSourceSchemas()
      .then((all) => {
        setSchemas(all);
        const current = all.find((s) => s.key === schemaKey);
        if (current) {
          setDraft(fromDefinition(current.key, current.definition));
          setKeyTouched(true);
          setExistingKey(current.key);
        }
      })
      .catch((cause) => setErrors(messageLines(cause)));
  }, [schemaKey]);

  const editing = existingKey !== null;
  const problems = draftProblems(draft);
  const update = (patch: Partial<SchemaDraft>) => {
    setDraft((current) => ({ ...current, ...patch }));
  };
  const setColumn = (index: number, patch: Partial<ColumnDraft>) =>
    update({ columns: draft.columns.map((c, i) => (i === index ? { ...c, ...patch } : c)) });

  const pick = (key: string) => {
    const chosen = schemas?.find((s) => s.key === key);
    setFound(null);
    setChecked(null);
    setErrors(null);
    if (chosen) {
      setDraft(fromDefinition(chosen.key, chosen.definition));
      setKeyTouched(true);
      setExistingKey(chosen.key);
    } else {
      setDraft(emptyDraft());
      setKeyTouched(false);
      setExistingKey(null);
    }
  };

  const chooseFile = async () => {
    const path = await chooseWorkbook("excel");
    if (!path) {
      return;
    }
    setBusy("reading");
    if (draft.mode === "KIOTVIET_DAILY_REPORT") {
      // Fixed columns: read the file to show what the preset keeps and leaves out (WF-087).
      try {
        const definition = toDefinition(draft);
        setChecked(
          await previewSourceTable({
            path,
            schema: { ...definition, name: definition.name || "Báo cáo cuối ngày", code: definition.code || "BC" },
          }),
        );
        setErrors(null);
      } catch (cause) {
        setChecked(null);
        setErrors(messageLines(cause));
      } finally {
        setBusy(null);
      }
      return;
    }
    try {
      const read = await inspectWorkbookColumns(path);
      setFound(read);
      update(mergeInspection(draft, read));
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
      const result = await saveSourceSchema(draft.key.trim(), toDefinition(draft), null);
      setExistingKey(result.key);
      setErrors(null);
      setSchemas((all) => [...(all ?? []).filter((s) => s.key !== result.key), result]);
      onSaved(result);
    } catch (cause) {
      setErrors(messageLines(cause));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="wf-modal-layer">
      <div
        className="wf-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="wf-schema-title"
        onKeyDown={(event) => {
          // Keys typed in the modal never reach the canvas (Delete, arrows, undo).
          event.stopPropagation();
          if (event.key === "Escape") {
            event.preventDefault();
            onClose();
          }
        }}
      >
        <header className="wf-modal-head">
          <div>
            <p className="eyebrow">Khai báo cột</p>
            <h3 id="wf-schema-title">{stepTitle}</h3>
          </div>
          <button ref={close} type="button" className="wf-close" aria-label="Đóng khai báo cột" onClick={onClose}>
            ×
          </button>
        </header>

        <div className="wf-modal-body">
          {!schemas && !errors && <p className="muted">Đang tải…</p>}

          {schemas && (
            <>
              <label className="audit-field">
                <span className="aside-label">Khai báo</span>
                <Select value={existingKey ?? ""} onChange={(event) => pick(event.target.value)}>
                  <option value="">Tạo khai báo mới</option>
                  {schemas.map((s) => (
                    <option key={s.key} value={s.key}>
                      {s.definition.name} ({s.definition.code}) · v{s.version} ·{" "}
                      {STATUS_LABEL[s.status] ?? s.status}
                    </option>
                  ))}
                </Select>
              </label>

              <div className="schema-grid">
                <label className="audit-field">
                  <span className="aside-label">Tên tệp</span>
                  <input
                    type="text"
                    value={draft.name}
                    maxLength={80}
                    placeholder="Ví dụ: Hóa đơn chi tiết"
                    onChange={(event) => {
                      const name = event.target.value;
                      update(keyTouched ? { name } : { name, key: keyFromLabel(name, new Set(), 64) });
                    }}
                  />
                </label>
                <label className="audit-field">
                  <span className="aside-label">Mã ngắn</span>
                  <input
                    type="text"
                    value={draft.code}
                    maxLength={10}
                    placeholder="HDCT"
                    onChange={(event) => update({ code: event.target.value.toUpperCase() })}
                  />
                </label>
                <label className="audit-field">
                  <span className="aside-label">Mã lưu</span>
                  <input
                    type="text"
                    value={draft.key}
                    maxLength={64}
                    disabled={editing}
                    title="Định danh của khai báo; không đổi sau khi lưu."
                    onChange={(event) => {
                      setKeyTouched(true);
                      update({ key: event.target.value.toLowerCase() });
                    }}
                  />
                </label>
              </div>

              {draft.mode === "KIOTVIET_DAILY_REPORT" ? (
                <div className="mapping-file-bar">
                  <button type="button" className="button button-secondary" onClick={chooseFile} disabled={busy !== null}>
                    {busy === "reading" ? "Đang đọc tệp…" : checked ? "Chọn tệp khác…" : "Chọn tệp Excel…"}
                  </button>
                  <span className="finding-sub">
                    {checked
                      ? `${checked.fileName} · ${formatNumber(checked.records)} chứng từ đưa vào đối soát`
                      : "Đọc thử một báo cáo cuối ngày: chỉ dòng chứng từ (HD, TH, CHHD) vào đối soát, dòng tổng được liệt kê riêng."}
                  </span>
                  {!isDesktop && (
                    <span className="finding-sub">Bản xem trước trong trình duyệt dùng số liệu mẫu.</span>
                  )}
                </div>
              ) : (
                <div className="mapping-file-bar">
                  <button type="button" className="button button-secondary" onClick={chooseFile} disabled={busy !== null}>
                    {busy === "reading" ? "Đang đọc tệp…" : found ? "Chọn tệp khác…" : "Chọn tệp Excel…"}
                  </button>
                  {found ? (
                    <span className="finding-sub">
                      {found.fileName} ·{" "}
                      {found.headerRow === null
                        ? `không có dòng tiêu đề, đọc theo chữ cột từ dòng ${formatNumber(found.firstDataRow)}`
                        : `dòng tiêu đề ${formatNumber(found.headerRow)}`}{" "}
                      · {formatNumber(found.columns.length)} cột
                      {found.truncated ? " (tệp còn cột khác, chỉ hiện 200 cột đầu)" : ""}
                    </span>
                  ) : (
                    <span className="finding-sub">
                      App liệt kê các cột của tệp và gợi ý kiểu; giá trị ví dụ chỉ để nhận ra cột, không được lưu.
                    </span>
                  )}
                  {!isDesktop && (
                    <span className="finding-sub">
                      Bản xem trước trong trình duyệt không đọc được nội dung tệp: danh sách cột là dữ liệu mẫu. Mở app
                      desktop để đọc cột thật của tệp.
                    </span>
                  )}
                  {draft.mode === "POSITION" && (
                    <button
                      type="button"
                      className="button button-secondary"
                      onClick={() => update({ columns: [...draft.columns, blankColumn()] })}
                    >
                      Thêm cột
                    </button>
                  )}
                </div>
              )}

              <fieldset className="schema-modes">
                <legend className="aside-label">Cách đọc tệp</legend>
                {MODES.map((m) => (
                  <label key={m.mode} className="schema-mode">
                    <input
                      type="radio"
                      name="schema-mode"
                      checked={draft.mode === m.mode}
                      onChange={() => update({ mode: m.mode })}
                    />
                    <span>
                      <strong>{m.label}</strong>
                      <span className="finding-sub">{m.hint}</span>
                    </span>
                  </label>
                ))}
              </fieldset>

              {draft.mode === "KIOTVIET_DAILY_REPORT" && checked && (
                <TableIssues issues={checked.issues.map((issue) => ({ ...issue, file: checked.fileName }))} />
              )}

              {draft.mode !== "KIOTVIET_DAILY_REPORT" && (
                <>
                  {draft.mode === "POSITION" && (
                    <label className="audit-field schema-row-field">
                      <span className="aside-label">Số liệu bắt đầu từ dòng</span>
                      <input
                        type="number"
                        min={1}
                        value={draft.firstDataRow}
                        onChange={(event) => update({ firstDataRow: Math.max(1, Number(event.target.value) || 1) })}
                      />
                    </label>
                  )}

                  {draft.columns.length > 0 && (
                    <div className="table-frame mapping-table">
                      <table>
                        <thead>
                          <tr>
                            <th>
                              <SelectAll
                                state={includedState(draft.columns)}
                                onChange={(include) => update({ columns: setAllIncluded(draft.columns, include) })}
                              />
                            </th>
                            <th>Cột</th>
                            <th>Tên cột</th>
                            <th>Khóa</th>
                            <th>Kiểu</th>
                            <th title="Ô trống ở cột này được báo">Bắt buộc</th>
                            <th title="Các dòng cùng giá trị ở cột này là một nhóm, ví dụ cùng mã hóa đơn">Nhóm theo</th>
                            <th title="Giá trị chung của cả nhóm, ví dụ giảm giá hóa đơn; phải giống nhau trên mọi dòng của nhóm">
                              Giá trị của nhóm
                            </th>
                          </tr>
                        </thead>
                        <tbody>
                          {draft.columns.map((c, index) => (
                            <tr key={index} className={c.include ? undefined : "is-muted"}>
                              <td>
                                <input
                                  type="checkbox"
                                  aria-label={`Dùng cột ${c.label || c.letter}`}
                                  checked={c.include}
                                  onChange={(event) => setColumn(index, { include: event.target.checked })}
                                />
                              </td>
                              <td>
                                {draft.mode === "POSITION" ? (
                                  <input
                                    type="text"
                                    className="column-input"
                                    aria-label="Chữ cột"
                                    value={c.letter}
                                    maxLength={3}
                                    onChange={(event) => setColumn(index, { letter: event.target.value.toUpperCase() })}
                                  />
                                ) : (
                                  c.letter
                                )}
                              </td>
                              <td>
                                {draft.mode === "POSITION" ? (
                                  <input
                                    type="text"
                                    aria-label="Tên cột"
                                    value={c.label}
                                    maxLength={120}
                                    onChange={(event) => setColumn(index, { label: event.target.value })}
                                  />
                                ) : (
                                  c.label
                                )}
                                {c.examples.length > 0 && (
                                  <span className="finding-sub schema-examples">Ví dụ: {c.examples.join(" · ")}</span>
                                )}
                              </td>
                              <td>
                                <input
                                  type="text"
                                  aria-label="Khóa cột"
                                  value={c.key}
                                  maxLength={40}
                                  onChange={(event) => setColumn(index, { key: event.target.value.toLowerCase() })}
                                />
                              </td>
                              <td>
                                <Select
                                  aria-label="Kiểu cột"
                                  value={c.type}
                                  className={c.include && !c.type ? "is-invalid" : undefined}
                                  onChange={(event) =>
                                    setColumn(index, { type: event.target.value as ColumnType | "", suggested: false })
                                  }
                                >
                                  {!c.type && <option value="">Chọn kiểu…</option>}
                                  {COLUMN_TYPES.map((t) => (
                                    <option key={t.type} value={t.type}>
                                      {t.label}
                                    </option>
                                  ))}
                                </Select>
                                {c.suggested && (
                                  <span className="badge badge-amber schema-suggested" title="App gợi ý theo tên cột và số liệu; đổi nếu sai">
                                    Gợi ý
                                  </span>
                                )}
                              </td>
                              <td>
                                <input
                                  type="checkbox"
                                  aria-label="Bắt buộc"
                                  checked={c.required}
                                  onChange={(event) => setColumn(index, { required: event.target.checked })}
                                />
                              </td>
                              <td>
                                <input
                                  type="checkbox"
                                  aria-label="Nhóm theo cột này"
                                  checked={c.groupKey}
                                  onChange={(event) => setColumn(index, { groupKey: event.target.checked })}
                                />
                              </td>
                              <td>
                                <input
                                  type="checkbox"
                                  aria-label="Giá trị của nhóm"
                                  checked={c.groupValue}
                                  onChange={(event) => setColumn(index, { groupValue: event.target.checked })}
                                />
                              </td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  )}
                </>
              )}
            </>
          )}

          {errors && (
            <div className="notice notice-error" role="alert">
              <span className="notice-kicker">Chưa lưu được</span>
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
            className="button"
            disabled={problems.length > 0 || busy !== null || schemas === null || !draft.key.trim()}
            onClick={save}
          >
            {busy === "saving" ? "Đang lưu…" : "Lưu phiên bản mới"}
          </button>
        </footer>
      </div>
    </div>
  );
}

/** The "Chọn tất cả" box of the "Dùng" column: ticked, empty or partly ticked. */
function SelectAll({ state, onChange }: { state: "all" | "none" | "some"; onChange: (include: boolean) => void }) {
  const box = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (box.current) {
      box.current.indeterminate = state === "some";
    }
  }, [state]);
  return (
    <label className="schema-select-all" title="Chọn tất cả / bỏ chọn tất cả">
      <input
        ref={box}
        type="checkbox"
        aria-label="Chọn tất cả cột"
        checked={state === "all"}
        onChange={() => onChange(state !== "all")}
      />
      Dùng
    </label>
  );
}
