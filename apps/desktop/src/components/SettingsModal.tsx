import { useEffect, useState } from "react";

import { errorMessage, listReconcileSets, listSourceSchemas } from "../api";
import { cn } from "../lib/utils";
import type { DefinitionVersion, ReconcileSetDefinition, SourceSchemaDefinition } from "../types";
import { CriteriaModal } from "./CriteriaModal";
import type { CheckSource } from "./CriteriaModal";
import { Select } from "./Select";
import { TableReconcileModal } from "./TableReconcileModal";
import { Dialog, DialogCloseButton, DialogContent, DialogHeader, DialogTitle } from "./ui/dialog";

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

  const load = () =>
    Promise.all([listSourceSchemas(), listReconcileSets()])
      .then(([nextSchemas, nextSets]) => {
        setSchemas(nextSchemas);
        setSets(nextSets);
      })
      .catch((cause) => setError(errorMessage(cause)));

  useEffect(() => {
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

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="h-[min(860px,100%)] max-w-[1180px]">
        <DialogHeader>
          <div>
            <p className="eyebrow">Cài đặt</p>
            <DialogTitle asChild>
              <h3 className="mt-0.5 mb-0">{SECTIONS.find((s) => s.id === section)?.label}</h3>
            </DialogTitle>
          </div>
          <DialogCloseButton label="Đóng cài đặt" />
        </DialogHeader>

        <div className="grid min-h-0 flex-1 grid-cols-[220px_minmax(0,1fr)]">
          <nav className="grid content-start gap-0.5 border-r border-rule px-2 py-2.5" aria-label="Mục cài đặt">
            {SECTIONS.map((item) => (
              <button
                key={item.id}
                type="button"
                className={cn(
                  "grid cursor-pointer gap-0.5 rounded-[3px] border-0 border-l-3 border-transparent bg-transparent px-2.5 py-2 text-left text-ink hover:bg-accent-wash focus-visible:bg-accent-wash",
                  section === item.id && "border-l-accent bg-accent-wash",
                )}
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

          <div className="flex min-h-0 flex-col overflow-y-auto px-[18px] py-3">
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
                <div className="mb-3 grid grid-cols-[repeat(auto-fit,minmax(220px,1fr))] gap-3">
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
                <fieldset className="schema-modes mb-3">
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
                <div className="mb-3 grid grid-cols-[repeat(auto-fit,minmax(220px,1fr))] gap-3">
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
      </DialogContent>
    </Dialog>
  );
}
