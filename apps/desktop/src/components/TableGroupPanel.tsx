import { useEffect, useState } from 'react';

import { errorMessage, listSourceSchemas } from '../api';
import { columnName } from '../lib/reconcileSet';
import { matchesSearch } from '../lib/search';
import { COLUMN_TYPES } from '../lib/sourceSchema';
import { columnsAfter, tableSource } from '../lib/tableFilter';
import {
  groupOf,
  groupParams,
  groupProblems,
  howOf,
  hows,
} from '../lib/tableGroup';
import type { GroupHow } from '../lib/tableGroup';
import type { Definition } from '../lib/workflowEditor';
import type {
  DefinitionVersion,
  SchemaColumn,
  SourceSchemaDefinition,
} from '../types';
import { SearchBox } from './SearchBox';
import { Select } from './Select';
import { Button } from './ui/button';
import { Dialog, DialogTitle } from "./ui/dialog";
import { ModalBody, ModalCloseButton, ModalContent, ModalFooter, ModalHeader } from "./Modal";
import { Alert, AlertDescription } from './ui/alert';

const HOW_LABELS: Record<GroupHow, string> = {
  drop: 'Bỏ',
  by: 'Nhóm theo',
  once: 'Lấy 1 lần',
  sum: 'Cộng dồn',
  join: 'Gộp chữ',
};

/**
 * CR-027: a "Gom nhóm" step in the inspector: what it groups by and takes,
 * in words, and a button to its dialog. The core groups the table when the
 * workflow runs; nothing is computed here.
 */
export function TableGroupPanel({
  definition,
  nodeId,
  technical,
  onChange,
}: {
  definition: Definition;
  nodeId: string;
  technical: boolean;
  onChange: (params: Record<string, unknown>) => void;
}) {
  const [open, setOpen] = useState(false);
  const node = definition.nodes.find((n) => n.id === nodeId);
  const group = groupOf(node?.params ?? {});
  if (!tableSource(definition, nodeId, 'table')) {
    return (
      <p className='finding-sub'>
        Nối một Tệp Excel (hoặc một bước Lọc bảng / Gom nhóm) vào bước này.
      </p>
    );
  }
  const taken =
    (group.once?.length ?? 0) +
    (group.sum?.length ?? 0) +
    (group.join?.length ?? 0);
  return (
    <div className='mb-2.5'>
      <p className='finding-sub'>
        {group.group_by.length === 0
          ? 'Chưa chọn cột nhóm theo.'
          : `Nhóm theo ${group.group_by.join(' + ')}; lấy ${taken} cột.`}
      </p>
      <Button
        variant="outline"
        onClick={() => setOpen(true)}
      >
        Chọn cách gom…
      </Button>
      {open && (
        <TableGroupModal
          definition={definition}
          nodeId={nodeId}
          technical={technical}
          onSave={(params) => {
            onChange(params);
            setOpen(false);
          }}
          onClose={() => setOpen(false)}
        />
      )}
    </div>
  );
}

/** The step's dialog: one line per input column with what the step does with it. Works on a copy. */
function TableGroupModal({
  definition,
  nodeId,
  technical,
  onSave,
  onClose,
}: {
  definition: Definition;
  nodeId: string;
  technical: boolean;
  onSave: (params: Record<string, unknown>) => void;
  onClose: () => void;
}) {
  const node = definition.nodes.find((n) => n.id === nodeId);
  const upstream = tableSource(definition, nodeId, 'table');
  const [schemas, setSchemas] = useState<
    DefinitionVersion<SourceSchemaDefinition>[] | null
  >(null);
  const [error, setError] = useState<string | null>(null);
  const [choice, setChoice] = useState<Record<string, GroupHow>>({});
  const [query, setQuery] = useState('');
  useEffect(() => {
    listSourceSchemas()
      .then(setSchemas)
      .catch((cause) => setError(errorMessage(cause)));
  }, []);

  const schemaKey =
    typeof upstream?.source.params.schema === 'string'
      ? upstream.source.params.schema
      : '';
  const pinned =
    typeof upstream?.source.params.schema_version === 'number'
      ? upstream.source.params.schema_version
      : null;
  const schema = schemas
    ?.filter((s) => s.key === schemaKey)
    .sort((a, b) => b.version - a.version)
    .find((s) => pinned === null || s.version === pinned);
  const columns: SchemaColumn[] =
    schema && upstream
      ? columnsAfter(
          schema.columns ?? schema.definition.columns,
          upstream.steps,
        )
      : [];
  const saved = groupOf(node?.params ?? {});
  const how = (key: string) => choice[key] ?? howOf(saved, key);
  const params = groupParams(
    Object.fromEntries(columns.map((c) => [c.key, how(c.key)])),
    columns.map((c) => c.key),
  );
  const problems = groupProblems(groupOf(params));
  // The search only hides rows; hidden columns keep their choice.
  const shown = columns.filter(
    (c) =>
      matchesSearch(query, [columnName(c), c.key]),
  );

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
    >
      <ModalContent className='sm:max-w-[900px]'>
        <ModalHeader>
          <div>
            <p className='eyebrow'>Gom nhóm</p>
            <DialogTitle asChild>
              <h3 className='mt-0.5 mb-0'>
                Gom các dòng thành một dòng mỗi nhóm
              </h3>
            </DialogTitle>
          </div>
          <ModalCloseButton label='Đóng' />
        </ModalHeader>
        <ModalBody>
          {error && (
            <Alert
              className='mt-4' variant='destructive'
              role='alert'
            ><AlertDescription>
              {error}
            </AlertDescription></Alert>
          )}
          {!schemas && !error && (
            <p className='muted'>Đang đọc khai báo cột…</p>
          )}
          {schemas && !schema && (
            <p className='finding-sub'>
              Tệp Excel nối vào chưa có khai báo cột.
            </p>
          )}
          {schema && (
            <>
              <div className='finding-sub mb-2'>
                <p className='m-0'>
                  Ví dụ hóa đơn HD300381 có 3 dòng hàng.{' '}
                  <strong>Nhóm theo</strong> Mã hóa đơn: ra một dòng HD300381.
                </p>
                <ul className='my-1'>
                  <li>
                    <strong>Lấy 1 lần</strong>: cột có cùng giá trị ở mọi dòng
                    của đơn (tổng tiền hàng, giảm giá hóa đơn). Các dòng ghi
                    khác nhau thì ô đó báo không hợp lệ, không tự chọn một giá
                    trị.
                  </li>
                  <li>
                    <strong>Cộng dồn</strong>: cột tiền / số lượng của từng dòng
                    (thành tiền) được cộng lại. Một dòng trống thì tổng là “chưa
                    biết”, không coi là 0.
                  </li>
                  <li>
                    <strong>Gộp chữ</strong>: các chữ khác nhau của đơn nối bằng
                    dấu phẩy (tên hàng), để tiêu chí “có chứa SALE” xét cả đơn.
                  </li>
                  <li>
                    <strong>Bỏ</strong>: cột không có trong bảng sau bước này.
                  </li>
                </ul>
                <p className='m-0'>
                  Dòng trống ở cột nhóm theo không vào nhóm nào và được liệt kê
                  khi chạy.
                </p>
              </div>
              <div className='table-tools'>
                <SearchBox
                  value={query}
                  onChange={setQuery}
                  label='Tìm cột'
                  placeholder='Tìm cột theo tên'
                />
              </div>
              <div className='table-frame'>
                <table aria-label='Cách gom từng cột'>
                  <thead>
                    <tr>
                      <th scope='col'>Cột</th>
                      <th scope='col'>Kiểu</th>
                      <th scope='col'>Cách lấy</th>
                    </tr>
                  </thead>
                  <tbody>
                    {shown.length === 0 && (
                      <tr>
                        <td
                          colSpan={3}
                          className='muted'
                        >
                          Không có cột nào khớp “{query.trim()}”.
                        </td>
                      </tr>
                    )}
                    {shown.map((column) => (
                      <tr key={column.key}>
                        <td>
                          {columnName(column)}
                          {technical && <code> {column.key}</code>}
                        </td>
                        <td>
                          {COLUMN_TYPES.find((t) => t.type === column.type)
                            ?.label ?? column.type}
                        </td>
                        <td>
                          <Select
                            aria-label={`Cách lấy cột ${columnName(column)}`}
                            value={how(column.key)}
                            onChange={(event) =>
                              setChoice((current) => ({
                                ...current,
                                [column.key]: event.target.value as GroupHow,
                              }))
                            }
                          >
                            {hows(column.type).map((h) => (
                              <option
                                key={h}
                                value={h}
                              >
                                {HOW_LABELS[h]}
                              </option>
                            ))}
                          </Select>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              {problems.length > 0 && (
                <ul className='finding-sub'>
                  {problems.map((p) => (
                    <li key={p}>{p}</li>
                  ))}
                </ul>
              )}
            </>
          )}
        </ModalBody>
        <ModalFooter>
          <Button
            variant="outline"
            onClick={onClose}
          >
            Hủy
          </Button>
          <Button
            variant="default"
            disabled={!schema || problems.length > 0}
            onClick={() => onSave(params)}
          >
            Lưu
          </Button>
        </ModalFooter>
      </ModalContent>
    </Dialog>
  );
}
