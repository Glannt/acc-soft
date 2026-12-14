import { useEffect, useId, useState } from "react";

import { errorMessage, listReconcileSets, listSourceSchemas } from "../api";
import { cn } from "../lib/utils";
import type { DefinitionVersion, ReconcileSetDefinition, SourceSchemaDefinition } from "../types";
import { CriteriaModal } from "./CriteriaModal";
import type { CheckSource } from "./CriteriaModal";
import { Select } from "./Select";
import { TableReconcileModal } from "./TableReconcileModal";
import { Dialog, DialogTitle } from "./ui/dialog";
import { ModalCloseButton, ModalContent, ModalHeader } from "./Modal";
import { Field, FieldGroup, FieldLabel, FieldLegend, FieldSet } from "./ui/field";
import { RadioGroup, RadioGroupItem } from "./ui/radio-group";
import { Alert, AlertDescription } from "./ui/alert";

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
  const id = useId();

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

  const schemaSelect = (name: string, label: string, value: string, onChange: (key: string) => void) => (
    <Field>
      <FieldLabel htmlFor={`${id}-${name}`}>{label}</FieldLabel>
      <Select id={`${id}-${name}`} value={value} onChange={(event) => onChange(event.target.value)} disabled={!schemas}>
        <option value="">Chọn khai báo cột</option>
        {(schemas ?? []).map((s) => (
          <option key={s.key} value={s.key}>
            {s.definition.name} ({s.definition.code}) · v{s.version}
          </option>
        ))}
      </Select>
    </Field>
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
      <ModalContent className="h-[min(860px,100%)] sm:max-w-[1180px]">
        <ModalHeader>
          <div>
            <p className="eyebrow">Cài đặt</p>
            <DialogTitle asChild>
              <h3 className="mt-0.5 mb-0">{SECTIONS.find((s) => s.id === section)?.label}</h3>
            </DialogTitle>
          </div>
          <ModalCloseButton label="Đóng cài đặt" />
        </ModalHeader>

        <div className="grid min-h-0 flex-1 grid-cols-[220px_minmax(0,1fr)]">
          <nav className="grid content-start gap-0.5 border-r border-line px-2 py-2.5" aria-label="Mục cài đặt">
            {SECTIONS.map((item) => (
              <button
                key={item.id}
                type="button"
                className={cn(
                  "grid cursor-pointer gap-0.5 rounded-[3px] border-0 border-l-3 border-transparent bg-transparent px-2.5 py-2 text-left text-navy hover:bg-blue-wash focus-visible:bg-blue-wash",
                  section === item.id && "border-l-blue bg-blue-wash",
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
              <Alert className="mt-4" variant="destructive" role="alert">
                <AlertDescription>{error}</AlertDescription>
              </Alert>
            )}
            {notice && (
              <Alert className="mt-4" role="status">
                <AlertDescription>{notice}</AlertDescription>
              </Alert>
            )}
            {schemas && schemas.length === 0 && (
              <Alert className="mt-4" role="status">
                <AlertDescription>
                  Chưa có khai báo cột nào. Khai báo cột ở bước Tệp Excel của một quy trình trước.
                </AlertDescription>
              </Alert>
            )}

            {section === "reconcile" && (
              <>
                <FieldGroup className="mb-3 grid grid-cols-[repeat(auto-fit,minmax(220px,1fr))] gap-3">
                  {schemaSelect("left", "Tệp bên trái", left, setLeft)}
                  {schemaSelect("right", "Tệp bên phải", right, setRight)}
                </FieldGroup>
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
                <FieldSet className="mb-3">
                  <FieldLegend variant="label">Bộ tiêu chí đọc</FieldLegend>
                  <RadioGroup value={reads} onValueChange={(value) => setReads(value as typeof reads)} className="flex gap-6">
                    <Field orientation="horizontal" className="w-auto">
                      <RadioGroupItem value="FILE" id={`${id}-reads-file`} />
                      <FieldLabel htmlFor={`${id}-reads-file`}>Một tệp Excel</FieldLabel>
                    </Field>
                    <Field orientation="horizontal" className="w-auto">
                      <RadioGroupItem value="RECONCILE" id={`${id}-reads-reconcile`} />
                      <FieldLabel htmlFor={`${id}-reads-reconcile`}>Bảng đối soát của hai tệp</FieldLabel>
                    </Field>
                  </RadioGroup>
                </FieldSet>
                <FieldGroup className="mb-3 grid grid-cols-[repeat(auto-fit,minmax(220px,1fr))] gap-3">
                  {reads === "FILE" ? (
                    schemaSelect("file", "Tệp Excel", file, setFile)
                  ) : (
                    <>
                      <Field>
                        <FieldLabel htmlFor={`${id}-set`}>Cấu hình đối soát</FieldLabel>
                        <Select id={`${id}-set`} value={setKey} onChange={(event) => setSetKey(event.target.value)}>
                          <option value="">Chọn cấu hình</option>
                          {sets.map((s) => (
                            <option key={s.key} value={s.key}>
                              {s.definition.name} · v{s.version}
                            </option>
                          ))}
                        </Select>
                      </Field>
                      {schemaSelect("left", "Tệp bên trái", left, setLeft)}
                      {schemaSelect("right", "Tệp bên phải", right, setRight)}
                    </>
                  )}
                </FieldGroup>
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
      </ModalContent>
    </Dialog>
  );
}
