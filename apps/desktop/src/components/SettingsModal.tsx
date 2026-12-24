import { useEffect, useId, useState } from "react";

import { errorMessage, listSourceSchemas } from "../api";
import type { DefinitionVersion, SourceSchemaDefinition } from "../types";
import { Select } from "./Select";
import { TableReconcileModal } from "./TableReconcileModal";
import { Dialog, DialogTitle } from "./ui/dialog";
import { ModalCloseButton, ModalContent, ModalHeader } from "./Modal";
import { Field, FieldGroup, FieldLabel } from "./ui/field";
import { Alert, AlertDescription } from "./ui/alert";
import { useToast } from "../lib/toast";

interface SettingsModalProps {
  onClose: () => void;
}

/**
 * CR-006: the saved reconcile configurations, outside any workflow step. The
 * column choices come from the Excel file declarations chosen here. Criteria
 * sets are only set up in a "Kiểm tra" step (owner, 23/12/2026).
 */
export function SettingsModal({ onClose }: SettingsModalProps) {
  const [schemas, setSchemas] = useState<DefinitionVersion<SourceSchemaDefinition>[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useToast(error, "error");
  const [notice, setNotice] = useState<string | null>(null);
  useToast(notice, "success");
  // The two Excel file declarations whose columns are compared.
  const [left, setLeft] = useState("");
  const [right, setRight] = useState("");
  const id = useId();

  const load = () =>
    listSourceSchemas()
      .then(setSchemas)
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

  const saved = (result: { key: string; version: number }) => {
    setNotice(`Đã lưu cấu hình đối soát “${result.key}” v${result.version}.`);
    void load();
  };

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <ModalContent className="h-[min(860px,100%)] sm:max-w-[1180px]">
        <ModalHeader>
          <div>
            <p className="eyebrow">Cài đặt</p>
            <DialogTitle asChild>
              <h3 className="mt-0.5 mb-0">Cấu hình đối soát</h3>
            </DialogTitle>
          </div>
          <ModalCloseButton label="Đóng cài đặt" />
        </ModalHeader>

        <div className="flex min-h-0 flex-1 flex-col overflow-y-auto px-[18px] py-3">
          {schemas && schemas.length === 0 && (
            <Alert className="mt-4" role="status">
              <AlertDescription>
                Chưa có khai báo cột nào. Khai báo cột ở bước Tệp Excel của một quy trình trước.
              </AlertDescription>
            </Alert>
          )}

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
              onSaved={saved}
              onClose={onClose}
            />
          ) : (
            <p className="muted">
              Chọn khai báo cột của hai tệp để xem, sửa các cấu hình đã lưu hoặc tạo cấu hình mới.
            </p>
          )}
        </div>
      </ModalContent>
    </Dialog>
  );
}
