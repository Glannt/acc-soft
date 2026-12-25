import { useEffect, useId, useState } from "react";

import { listSourceSchemas } from "../api";
import { folderModes } from "../lib/plainWorkflow";
import { mergesDays } from "../lib/tableFilter";
import type { DefinitionVersion, SourceSchemaDefinition } from "../types";
import { Select } from "./Select";
import { Field, FieldDescription, FieldLabel } from "./ui/field";
import { Tabs, TabsList, TabsTrigger } from "./ui/tabs";

/** CR-044 §3: one run per day or the days as one table, and the column a repeated code is looked for in. */
export function FolderModeFields({
  params,
  onChange,
}: {
  params: Record<string, unknown>;
  onChange: (params: Record<string, unknown>) => void;
}) {
  const id = useId();
  const [schemas, setSchemas] = useState<DefinitionVersion<SourceSchemaDefinition>[]>([]);
  useEffect(() => {
    listSourceSchemas()
      .then(setSchemas)
      .catch(() => setSchemas([]));
  }, []);
  const merged = mergesDays({ type: "source.folder", params });
  const schema = schemas
    .filter((s) => s.key === params.schema)
    .sort((a, b) => b.version - a.version)
    .find((s) => typeof params.schema_version !== "number" || s.version === params.schema_version);
  const lists = schema?.tables?.length ? schema.tables.map((t) => t.columns) : [schema?.columns ?? schema?.definition.columns ?? []];
  const columns = [...new Map(lists.flat().filter((c) => c.type === "CODE" || c.type === "TEXT").map((c) => [c.key, c])).values()];
  const value = typeof params.code_column === "string" ? params.code_column : "";
  return (
    <>
      <Field>
        <FieldLabel>Cách chạy</FieldLabel>
        <Tabs
          value={merged ? "merged" : "each_day"}
          onValueChange={(mode) => {
            const { mode: _mode, code_column: _column, ...rest } = params;
            onChange(mode === "merged" ? { ...rest, mode } : rest);
          }}
        >
          <TabsList aria-label="Cách chạy">
            {Object.entries(folderModes).map(([mode, label]) => (
              <TabsTrigger key={mode} value={mode}>
                {label}
              </TabsTrigger>
            ))}
          </TabsList>
        </Tabs>
        <FieldDescription>
          {merged
            ? "Các tệp trong khoảng ngày thành một bảng, chạy một lần. Dùng khi đơn và phiếu trả nằm ở các ngày khác nhau."
            : "Mỗi ngày một lần chạy riêng, mỗi ngày một tệp."}
        </FieldDescription>
      </Field>
      {merged && (
        <Field data-invalid={value ? undefined : true}>
          <FieldLabel htmlFor={`${id}-code`}>Cột mã đơn *</FieldLabel>
          <Select
            id={`${id}-code`}
            value={value}
            onChange={(event) => {
              const { code_column: _column, ...rest } = params;
              onChange(event.target.value ? { ...rest, code_column: event.target.value } : rest);
            }}
          >
            <option value="">Chọn cột…</option>
            {columns.map((column) => (
              <option key={column.key} value={column.key}>
                {column.label ?? column.key}
              </option>
            ))}
            {value && !columns.some((c) => c.key === value) && <option value={value}>{value} (không còn trong khai báo)</option>}
          </Select>
          <FieldDescription>Mã có ở nhiều tệp sẽ được báo để kiểm tra; không dòng nào bị gộp hay bỏ.</FieldDescription>
        </Field>
      )}
    </>
  );
}
