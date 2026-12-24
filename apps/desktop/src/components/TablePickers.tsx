import { useEffect, useId, useState } from 'react';
import { listSourceSchemas } from '../api';
import { DEFAULT_TABLES, readsWorkbook, tableParamOf } from '../lib/tableFilter';
import type { Definition } from '../lib/workflowEditor';
import type { DefinitionVersion, SourceSchemaDefinition } from '../types';
import { Select } from './Select';
import { Field, FieldLabel } from './ui/field';

const PORT_LABEL: Record<string, string> = {
  table: 'Bảng',
  left: 'Bảng trái',
  right: 'Bảng phải',
};

/**
 * CR-038 §3.4: "Bảng" for each input of a step that a "Tệp Excel" step with
 * several tables feeds directly. Empty = the file's first table.
 */
export function TablePickers({
  definition,
  nodeId,
  ports,
  onChange,
}: {
  definition: Definition;
  nodeId: string;
  ports: string[];
  onChange: (param: string, value: string | undefined) => void;
}) {
  const [schemas, setSchemas] = useState<DefinitionVersion<SourceSchemaDefinition>[]>([]);
  const uid = useId();
  useEffect(() => {
    listSourceSchemas()
      .then(setSchemas)
      .catch(() => setSchemas([]));
  }, []);
  const node = definition.nodes.find((n) => n.id === nodeId);
  if (!node) {
    return null;
  }
  return (
    <>
      {ports.map((port) => {
        const edge = definition.edges.find((e) => e.to.node === nodeId && e.to.port === port);
        const file = edge && definition.nodes.find((n) => n.id === edge.from.node);
        if (!file || !readsWorkbook(file.type)) {
          return null;
        }
        const pinned = file.params.schema_version;
        const schema = schemas
          .filter((s) => s.key === file.params.schema)
          .sort((a, b) => b.version - a.version)
          .find((s) => typeof pinned !== 'number' || s.version === pinned);
        const tables = schema?.tables ?? [];
        const param = tableParamOf(port);
        const value = typeof node.params[param] === 'string' ? (node.params[param] as string) : '';
        if (tables.length < 2 && !value) {
          return null;
        }
        const known = value === '' || tables.some((t) => t.key === value);
        const main = tables.find((t) => DEFAULT_TABLES.includes(t.key));
        return (
          <Field key={port}>
            <FieldLabel htmlFor={`${uid}-${port}`}>{PORT_LABEL[port] ?? port}</FieldLabel>
            <Select
              id={`${uid}-${port}`}
              value={value}
              className={known ? undefined : 'is-invalid'}
              onChange={(event) => onChange(param, event.target.value || undefined)}
            >
              <option value=''>
                {main ? `${main.name} (mặc định)` : 'Chứng từ (đang tắt trong khai báo)'}
              </option>
              {tables.filter((t) => t !== main || value === t.key).map((t) => (
                <option
                  key={t.key}
                  value={t.key}
                >
                  {t.name}
                </option>
              ))}
              {!known && <option value={value}>{value} (không còn trong tệp)</option>}
            </Select>
          </Field>
        );
      })}
    </>
  );
}
