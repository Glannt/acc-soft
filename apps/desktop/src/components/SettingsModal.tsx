import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

import { errorMessage, listReconcileSets, listSourceSchemas } from "../api";
import type { DefinitionVersion, ReconcileSetDefinition, SourceSchemaDefinition } from "../types";
import { CriteriaModal } from "./CriteriaModal";
import type { CheckSource } from "./CriteriaModal";
import { Select } from "./Select";
import { TableReconcileModal } from "./TableReconcileModal";

type Section = "reconcile" | "criteria";

const SECTIONS: { id: Section; label: string; hint: string }[] = [
  { id: "reconcile", label: "Cấu hình đối soát", hint: "So hai tệp Excel theo mã" },
  { id: "criteria", label: "Bộ tiêu chí kiểm tra", hint: "Tiêu chí trên một tệp hoặc bảng đối soát" },
];

interface SettingsModalProps {
  onClose: () => void;
}

/**
 * CR-006: the saved reconcile configurations and criteria sets, outside any
 * workflow step. Pick one to edit (saving makes a new version) or create a
 * new one; a workflow step then picks any of them by name. The column
 * choices come from the Excel file declarations chosen here.
 */
export function SettingsModal({ onClose }: SettingsModalProps) {
  const [section, setSection] = useState<Section>("reconcile");
  const [schemas, setSchemas] = useState<DefinitionVersion<SourceSchemaDefinition>[] | null>(null);
  const [sets, setSets] = useState<DefinitionVersion<ReconcileSetDefinition>[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  // Reconcile: the two Excel file declarations whose columns are compared.
  const [left, setLeft] = useState("");
  const [right, setRight] = useState("");
  // Criteria: what the set reads.
  const [reads, setReads] = useState<"FILE" | "RECONCILE">("FILE");
  const [file, setFile] = useState("");
  const [setKey, setSetKey] = useState("");
  const close = useRef<HTMLButtonElement>(null);

  const load = () =>
    Promise.all([listSourceSchemas(), listReconcileSets()])
      .then(([nextSchemas, nextSets]) => {
        setSchemas(nextSchemas);
        setSets(nextSets);
      })
      .catch((cause) => setError(errorMessage(cause)));

  useEffect(() => {
    close.current?.focus();
    void load();
  }, []);

  const schemaSelect = (label: string, value: string, onChange: (key: string) => void) => (
    <label className="audit-field">
      <span className="aside-label">{label}</span>
      <Select value={value} onChange={(event) => onChange(event.target.value)} disabled={!schemas}>
        <option value="">Chọn khai báo cột</option>
        {(schemas ?? []).map((s) => (
          <option key={s.key} value={s.key}>
            {s.definition.name} ({s.definition.code}) · v{s.version}
          </option>
        ))}
      </Select>
    </label>
  );

  const saved = (what: string) => (result: { key: string; version: number }) => {
    setNotice(`Đã lưu ${what} “${result.key}” v${result.version}.`);
    void load();
  };

  const criteriaSource: CheckSource | null =
    reads === "FILE"
      ? file
        ? { kind: "FILE", schemaKey: file }
        : null
      : setKey && left && right
        ? { kind: "RECONCILE", setKey, leftSchemaKey: left, rightSchemaKey: right }
        : null;

  return createPortal(
    <div className="wf-modal-layer is-page">
      <div
        className="wf-modal wf-modal-wide settings-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="settings-title"
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            event.preventDefault();
            onClose();
          }
        }}
      >
        <header className="wf-modal-head">
          <div>
            <p className="eyebrow">Cài đặt</p>
            <h3 id="settings-title">{SECTIONS.find((s) => s.id === section)?.label}</h3>
          </div>
          <button ref={close} type="button" className="wf-close" aria-label="Đóng cài đặt" onClick={onClose}>
            ×
          </button>
        </header>

        <div className="settings-layout">
          <nav className="settings-nav" aria-label="Mục cài đặt">
            {SECTIONS.map((item) => (
              <button
                key={item.id}
                type="button"
                className={section === item.id ? "is-active" : undefined}
                aria-current={section === item.id ? "page" : undefined}
                onClick={() => {
                  setSection(item.id);
                  setNotice(null);
                }}
              >
                <strong>{item.label}</strong>
                <span className="finding-sub">{item.hint}</span>
              </button>
            ))}
          </nav>

          <div className="settings-content">
            {error && (
              <div className="notice notice-error" role="alert">
                <span className="notice-body">{error}</span>
              </div>
            )}
            {notice && (
              <div className="notice" role="status">
                <span className="notice-body">{notice}</span>
              </div>
            )}
            {schemas && schemas.length === 0 && (
              <div className="notice" role="status">
                <span className="notice-body">
                  Chưa có khai báo cột nào. Khai báo cột ở bước Tệp Excel của một quy trình trước.
                </span>
              </div>
            )}

            {section === "reconcile" && (
              <>
                <div className="settings-pickers">
                  {schemaSelect("Tệp bên trái", left, setLeft)}
                  {schemaSelect("Tệp bên phải", right, setRight)}
                </div>
                {left && right ? (
                  <TableReconcileModal
                    key={`${left}|${right}`}
                    embedded
                    stepTitle="Cấu hình đối soát"
                    setKey={null}
                    leftSchemaKey={left}
                    rightSchemaKey={right}
                    onSaved={saved("cấu hình đối soát")}
                    onClose={onClose}
                  />
                ) : (
                  <p className="muted">
                    Chọn khai báo cột của hai tệp để xem, sửa các cấu hình đã lưu hoặc tạo cấu hình mới.
                  </p>
                )}
              </>
            )}

            {section === "criteria" && (
              <>
                <fieldset className="schema-modes settings-reads">
                  <legend className="aside-label">Bộ tiêu chí đọc</legend>
                  <label className="schema-mode">
                    <input type="radio" name="settings-reads" checked={reads === "FILE"} onChange={() => setReads("FILE")} />
                    <span>
                      <strong>Một tệp Excel</strong>
                    </span>
                  </label>
                  <label className="schema-mode">
                    <input
                      type="radio"
                      name="settings-reads"
                      checked={reads === "RECONCILE"}
                      onChange={() => setReads("RECONCILE")}
                    />
                    <span>
                      <strong>Bảng đối soát của hai tệp</strong>
                    </span>
                  </label>
                </fieldset>
                <div className="settings-pickers">
                  {reads === "FILE" ? (
                    schemaSelect("Tệp Excel", file, setFile)
                  ) : (
                    <>
                      <label className="audit-field">
                        <span className="aside-label">Cấu hình đối soát</span>
                        <Select value={setKey} onChange={(event) => setSetKey(event.target.value)}>
                          <option value="">Chọn cấu hình</option>
                          {sets.map((s) => (
                            <option key={s.key} value={s.key}>
                              {s.definition.name} · v{s.version}
                            </option>
                          ))}
                        </Select>
                      </label>
                      {schemaSelect("Tệp bên trái", left, setLeft)}
                      {schemaSelect("Tệp bên phải", right, setRight)}
                    </>
                  )}
                </div>
                {criteriaSource ? (
                  <CriteriaModal
                    key={JSON.stringify(criteriaSource)}
                    embedded
                    stepTitle="Bộ tiêu chí kiểm tra"
                    criteriaKey={null}
                    source={criteriaSource}
                    onSaved={saved("bộ tiêu chí")}
                    onClose={onClose}
                  />
                ) : (
                  <p className="muted">
                    Chọn dữ liệu bộ tiêu chí đọc để xem, sửa các bộ đã lưu hoặc tạo bộ mới.
                  </p>
                )}
              </>
            )}
          </div>
        </div>
      </div>
    </div>,
    document.body,
  );
}
