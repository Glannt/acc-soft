import { useEffect, useId, useState } from "react";

import { matchesSearch } from "../lib/search";
import { SearchBox } from "./SearchBox";

import { chooseWorkbook, errorMessage, listSourceSchemas, readSourceRows } from "../api";
import { fileName } from "../lib/format";
import { rowsLabel, sourceCellText } from "../lib/sourceRows";
import { rangeColumn } from "../lib/dayRange";
import { FILTER_KIND, columnsAfter, fileTableColumns, filterParams, parseValues, noSampleAfter, tableSource, textList } from "../lib/tableFilter";
import { GROUP_KIND } from "../lib/tableGroup";
import type { Definition } from "../lib/workflowEditor";
import type { DefinitionVersion, SchemaColumn, SourceRows, SourceSchemaDefinition } from "../types";
import { Select } from "./Select";
import { StepGuide } from "./StepGuide";
import { Button } from "./ui/button";
import { Dialog, DialogTitle } from "./ui/dialog";
import { ModalBody, ModalCloseButton, ModalContent, ModalFooter, ModalHeader } from "./Modal";
import { Textarea } from "./ui/textarea";
import { Checkbox } from "./ui/checkbox";
import { Field, FieldDescription, FieldGroup, FieldLabel } from "./ui/field";
import { useToast } from "../lib/toast";

/** Sample lines shown under the column heads. */
const SAMPLE_ROWS = 20;

/**
 * CR-023 §3.3: a "Lọc bảng" step in the inspector: what it keeps, in words,
 * and a button to its dialog. The core applies the filter when the workflow
 * runs; nothing is computed here.
 */
export function TableFilterPanel({
  definition,
  nodeId,
  technical,
  onChange,
}: {
  definition: Definition;
  nodeId: string;
  technical: boolean;
  /** The step's new parameters (columns, row_column, row_values). */
  onChange: (params: Record<string, unknown>) => void;
}) {
  const [open, setOpen] = useState(false);
  const node = definition.nodes.find((n) => n.id === nodeId);
  const kept = textList(node?.params.columns);
  const rowColumn = typeof node?.params.row_column === "string" ? node.params.row_column : "";
  const values = textList(node?.params.row_values);
  const ranged = rangeColumn(FILTER_KIND, node?.params ?? {});
  const upstream = tableSource(definition, nodeId, "table");
  if (!upstream) {
    return <p className="finding-sub">Nối một Tệp Excel (hoặc một bước Lọc dòng / Gom dòng) vào bước này.</p>;
  }
  return (
    <div className="mb-2.5">
      <p className="finding-sub">
        {kept.length === 0 ? "Chưa chọn cột nào." : `Giữ ${kept.length} cột.`}{" "}
        {rowColumn && values.length > 0 ? `Chỉ giữ dòng có ${rowColumn} là ${values.join(", ")}.` : ranged ? "" : "Giữ mọi dòng."}
        {ranged && " Theo khoảng ngày, chọn khi chạy."}
      </p>
      <Button variant="outline" onClick={() => setOpen(true)}>
        Chọn cột và dòng…
      </Button>
      {open && (
        <TableFilterModal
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

/**
 * The step's dialog: the incoming table as an ordinary table (every column
 * a head with a tick, sample lines from a file you pick below it), and an
 * optional "keep lines whose value is…". Works on a copy: "Xong" keeps it,
 * Đóng / Hủy drops it.
 */
function TableFilterModal({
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
  const id = useId();
  const [kept, setKept] = useState(() => textList(node?.params.columns));
  const [rowColumn, setRowColumn] = useState(() => (typeof node?.params.row_column === "string" ? node.params.row_column : ""));
  const [valuesText, setValuesText] = useState(() => textList(node?.params.row_values).join("\n"));
  const [dayColumn, setDayColumn] = useState(() => rangeColumn(FILTER_KIND, node?.params ?? {}));
  const [schemas, setSchemas] = useState<DefinitionVersion<SourceSchemaDefinition>[] | null>(null);
  const [sample, setSample] = useState<SourceRows | null>(null);
  const [path, setPath] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  useToast(error, "error");
  const [query, setQuery] = useState("");
  useEffect(() => {
    listSourceSchemas()
      .then(setSchemas)
      .catch((cause) => setError(errorMessage(cause)));
  }, []);

  const upstream = tableSource(definition, nodeId, "table");
  const schemaKey = typeof upstream?.source.params.schema === "string" ? upstream.source.params.schema : "";
  const pinned = typeof upstream?.source.params.schema_version === "number" ? upstream.source.params.schema_version : null;
  const schema = schemas
    ?.filter((s) => s.key === schemaKey)
    .sort((a, b) => b.version - a.version)
    .find((s) => pinned === null || s.version === pinned);

  const fileColumns: SchemaColumn[] = schema ? fileTableColumns(schema, upstream?.tableKey) : [];
  const all = upstream ? columnsAfter(fileColumns, upstream.steps, schemas ?? []) : fileColumns;
  // The search only hides columns; a hidden column keeps its tick.
  const shownColumns = all.filter(
    (c) => matchesSearch(query, [c.label, c.key]),
  );
  // shortcut: the sample shows the file's lines; after a "Gom nhóm" step its values are not grouped here.
  const grouped = upstream?.steps.some((step) => step.type === GROUP_KIND) ?? false;
  const lines = all;
  const dateColumns = all.filter((c) => c.type === "DATE_TIME");
  const past = noSampleAfter(upstream?.steps ?? []);
  const toggle = (key: string, on: boolean) => setKept(all.map((c) => c.key).filter((k) => (k === key ? on : kept.includes(k))));

  const pickSample = async () => {
    const chosen = await chooseWorkbook("excel");
    if (!chosen || !schemaKey) {
      return;
    }
    setPath(chosen);
    try {
      setSample(await readSourceRows(chosen, schemaKey, pinned, 0, SAMPLE_ROWS, null, upstream?.tableKey ?? null));
      setError(null);
    } catch (cause) {
      setSample(null);
      setError(errorMessage(cause));
    }
  };

  const keptCount = kept.filter((k) => all.some((c) => c.key === k)).length;
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <ModalContent className="sm:max-w-[1180px]">
        <ModalHeader>
          <div>
            <p className="eyebrow">Lọc dòng</p>
            <DialogTitle asChild>
              <h3 className="mt-0.5 mb-0">Chọn cột và dòng giữ lại</h3>
            </DialogTitle>
          </div>
          <ModalCloseButton label="Đóng" guide={<StepGuide kind="table.filter" />} />
        </ModalHeader>
        <ModalBody>
          {!schemas && !error && <p className="muted">Đang đọc khai báo cột…</p>}
          {schemas && !schema && <p className="finding-sub">Tệp Excel nối vào chưa có khai báo cột.</p>}
          {schema && (
            <>
              <div className="mb-2 flex flex-wrap items-center gap-2">
                <span className="aside-label">
                  Cột giữ lại: {keptCount}/{all.length}
                </span>
                <Button variant="outline" onClick={() => setKept(all.map((c) => c.key))}>
                  Chọn tất cả
                </Button>
                <Button variant="outline" onClick={() => setKept([])}>
                  Bỏ tất cả
                </Button>
                {past ? (
                  <span className="finding-sub">Bảng vào đi qua bước {past}: dùng “Chạy thử” để xem dữ liệu.</span>
                ) : (
                  <>
                    <Button variant="outline" onClick={pickSample}>
                      {path ? `Tệp mẫu: ${fileName(path)}` : "Chọn tệp mẫu để xem dữ liệu…"}
                    </Button>
                    <span className="finding-sub">Tệp mẫu chỉ để xem, không lưu.</span>
                  </>
                )}
              </div>
              <div className="table-tools">
                <SearchBox value={query} onChange={setQuery} label="Tìm cột" placeholder="Tìm cột theo tên" />
              </div>
              {shownColumns.length === 0 && <p className="muted">Không có cột nào khớp “{query.trim()}”.</p>}
              <div className="table-frame">
                <table aria-label="Cột của bảng vào">
                  <thead>
                    <tr>
                      <th scope="col">Dòng</th>
                      {shownColumns.map((column) => (
                        <th key={column.key} scope="col" className={kept.includes(column.key) ? "" : "opacity-50"}>
                          <label className="flex items-center gap-1.5 normal-case">
                            <Checkbox
                              checked={kept.includes(column.key)}
                              aria-label={`Giữ cột ${column.label ?? column.key}`}
                              onCheckedChange={(checked) => toggle(column.key, checked === true)}
                            />
                            {column.label ?? column.key}
                            {technical && <code> {column.key}</code>}
                          </label>
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {!sample ? (
                      <tr>
                        <td colSpan={shownColumns.length + 1} className="muted">
                          {past ? "Không có dữ liệu mẫu ở đây." : "Chọn tệp mẫu để xem dữ liệu của từng cột."}
                        </td>
                      </tr>
                    ) : (
                      sample.rows.map((record) => (
                        <tr key={String(record.row)}>
                          <td>{rowsLabel([record.row])}</td>
                          {shownColumns.map((column) => (
                            <td key={column.key} className={kept.includes(column.key) ? "" : "opacity-50"}>
                              {sourceCellText(record.cells[column.key])}
                            </td>
                          ))}
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>
              {sample && (
                <p className="finding-sub">
                  {sample.rows.length} dòng đầu của {sample.total} dòng
                  {grouped ? " của tệp, chưa gom nhóm: bảng vào bước này có một dòng mỗi nhóm." : "."}
                </p>
              )}
              {keptCount === 0 && <p className="finding-sub">Chọn ít nhất một cột.</p>}

              <FieldGroup className="mt-3 gap-3">
                <Field>
                  <FieldLabel htmlFor={`${id}-column`}>Lọc dòng theo cột (không bắt buộc)</FieldLabel>
                  <Select id={`${id}-column`} value={rowColumn} onChange={(event) => setRowColumn(event.target.value)} aria-label="Lọc dòng theo cột">
                    <option value="">(giữ mọi dòng)</option>
                    {lines.map((column) => (
                      <option key={column.key} value={column.key}>
                        {column.label ?? column.key}
                      </option>
                    ))}
                  </Select>
                </Field>
                {rowColumn && (
                  <Field>
                    <FieldLabel htmlFor={`${id}-values`}>Giữ dòng có giá trị (mỗi dòng một giá trị)</FieldLabel>
                    <Textarea
                      id={`${id}-values`}
                      rows={3}
                      value={valuesText}
                      placeholder={"Hóa đơn\nTrả hàng"}
                      onChange={(event) => setValuesText(event.target.value)}
                    />
                    <FieldDescription>
                      So đúng chữ như trong tệp, không phân biệt hoa thường và khoảng trắng hai đầu. Để tách một bảng thành
                      nhiều bảng (ví dụ Hóa đơn và Trả hàng), dùng nhiều bước Lọc dòng nối từ cùng một bảng.
                    </FieldDescription>
                  </Field>
                )}
                <Field>
                  <FieldLabel htmlFor={`${id}-days`}>Lọc theo khoảng ngày (không bắt buộc)</FieldLabel>
                  <Select id={`${id}-days`} value={dayColumn} onChange={(event) => setDayColumn(event.target.value)} aria-label="Lọc theo khoảng ngày">
                    <option value="">(giữ mọi ngày)</option>
                    {dayColumn && !dateColumns.some((c) => c.key === dayColumn) && (
                      <option value={dayColumn}>Cột đã chọn không còn: chọn lại</option>
                    )}
                    {dateColumns.map((column) => (
                      <option key={column.key} value={column.key}>
                        {column.label ?? column.key}
                      </option>
                    ))}
                  </Select>
                  {dayColumn && <FieldDescription>Từ ngày, Đến ngày chọn mỗi lần chạy, tính cả hai đầu.</FieldDescription>}
                </Field>
              </FieldGroup>
            </>
          )}
        </ModalBody>
        <ModalFooter>
          <Button variant="outline" onClick={onClose}>
            Hủy
          </Button>
          <Button
            variant="default"
            disabled={!schema || keptCount === 0}
            onClick={() =>
              onSave(filterParams(kept.filter((k) => all.some((c) => c.key === k)), rowColumn, parseValues(valuesText), dayColumn))
            }
          >
            Xong
          </Button>
        </ModalFooter>
      </ModalContent>
    </Dialog>
  );
}
