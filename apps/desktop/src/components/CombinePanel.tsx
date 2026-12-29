import { useEffect, useId, useState } from "react";

import { listSourceSchemas } from "../api";
import { MAX_COMBINE_KEYS, fileTableColumns, schemaOf, tableSource, textList } from "../lib/tableFilter";
import type { Definition } from "../lib/workflowEditor";
import type { DefinitionVersion, SourceSchemaDefinition } from "../types";
import { Select } from "./Select";
import { Checkbox } from "./ui/checkbox";
import { Field, FieldDescription, FieldGroup, FieldLabel } from "./ui/field";

/** CMB-003: which column is the day and which tell an order; both fixed for an end-of-day report. */
export function CombinePanel({
  definition,
  nodeId,
  onChange,
}: {
  definition: Definition;
  nodeId: string;
  onChange: (params: Record<string, unknown>) => void;
}) {
  const id = useId();
  const [schemas, setSchemas] = useState<DefinitionVersion<SourceSchemaDefinition>[]>([]);
  useEffect(() => {
    listSourceSchemas()
      .then(setSchemas)
      .catch(() => setSchemas([]));
  }, []);
  const source = tableSource(definition, nodeId, "files")?.source;
  if (!source) {
    return <p className="finding-sub">Nối bước Lấy cả thư mục vào đây.</p>;
  }
  const schema = schemaOf(source, schemas);
  if (!schema) {
    return <p className="finding-sub">Khai báo cột ở bước Lấy cả thư mục trước.</p>;
  }
  const rule = (
    <FieldDescription>
      Đơn giống hệt: giữ một bản, bản kia vào Đơn trùng. Khác nội dung: dừng để bạn chọn tệp.
    </FieldDescription>
  );
  if (schema.definition.layout.kind === "KIOTVIET_DAILY_REPORT") {
    return (
      <div className="finding-sub">
        <p>Ngày là “Ngày bán”. Đơn trùng nhận ra theo mã chứng từ và Ngày bán.</p>
        {rule}
      </div>
    );
  }
  const params = definition.nodes.find((n) => n.id === nodeId)?.params ?? {};
  const columns = fileTableColumns(schema);
  const dates = columns.filter((c) => c.type === "DATE_TIME");
  const keys = textList(params.duplicate_key);
  // A column no longer declared stays listed, so it can be unticked.
  const offered = [
    ...columns.filter((c) => c.type === "CODE" || c.type === "TEXT" || c.type === "DATE_TIME"),
    ...keys.filter((key) => !columns.some((c) => c.key === key)).map((key) => ({ key, label: `${key} (không còn trong khai báo)` })),
  ];
  const set = (name: string, value: unknown) => {
    const { [name]: _old, ...rest } = params;
    onChange(value ? { ...rest, [name]: value } : rest);
  };
  const date = typeof params.date_column === "string" ? params.date_column : "";
  return (
    <FieldGroup className="mb-2.5">
      <Field data-invalid={date ? undefined : true}>
        <FieldLabel htmlFor={`${id}-date`}>Cột ngày *</FieldLabel>
        <Select id={`${id}-date`} value={date} onChange={(event) => set("date_column", event.target.value)}>
          <option value="">Chọn cột…</option>
          {dates.map((c) => (
            <option key={c.key} value={c.key}>
              {c.label ?? c.key}
            </option>
          ))}
          {date && !dates.some((c) => c.key === date) && <option value={date}>{date} (không còn trong khai báo)</option>}
        </Select>
        {dates.length === 0 && <FieldDescription>Khai báo cột chưa có cột Ngày giờ nào.</FieldDescription>}
      </Field>
      <fieldset aria-label="Nhận ra đơn trùng theo" className="m-0 border-0 p-0">
        <FieldLabel>Nhận ra đơn trùng theo * (1–{MAX_COMBINE_KEYS} cột)</FieldLabel>
        {offered.map((c) => (
          <Field key={c.key} orientation="horizontal">
            <Checkbox
              id={`${id}-${c.key}`}
              checked={keys.includes(c.key)}
              disabled={!keys.includes(c.key) && keys.length >= MAX_COMBINE_KEYS}
              onCheckedChange={(on) => {
                const next = on === true ? [...keys, c.key] : keys.filter((key) => key !== c.key);
                set("duplicate_key", next.length > 0 ? next : null);
              }}
            />
            <FieldLabel htmlFor={`${id}-${c.key}`}>{c.label ?? c.key}</FieldLabel>
          </Field>
        ))}
      </fieldset>
      {rule}
    </FieldGroup>
  );
}
