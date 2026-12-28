import { SPLIT_OTHER, groupOf } from "../lib/tableGroup";
import { LINK_OPS, linkDraft, linkedColumns } from "../lib/tableLink";
import { useEffect, useState } from "react";

import { listClassifications, listCriteriaSets, listReconcileSets, listSourceSchemas } from "../api";
import { severityLabels } from "../lib/audit";
import { useRunDefinitions, withRunDefinitions } from "../lib/runDefinitions";
import { paramValueText } from "../lib/plainWorkflow";
import { classifyDraft } from "../lib/classify";
import { GROUP_PASS, rowGroupsOf } from "../lib/rowGroups";
import { rangeColumn } from "../lib/dayRange";
import { whenSummary } from "../lib/conditionalDraft";
import { CLASSIFY_KIND, LINK_KIND, EXCEL_KIND, COMBINE_KIND, FILES_KIND, FOLDER_KIND, mergesDays, readsWorkbook, textList } from "../lib/tableFilter";
import { COLUMN_TYPES } from "../lib/sourceSchema";
import type {
  DefinitionVersion,
  ReconcileTerm,
  Severity,
  StepDefinitions,
  WorkflowEdge,
  WorkflowNode,
} from "../types";

/** How many columns or rules are listed before "và n nữa". */
const LIST_LIMIT = 12;

/** The version a step uses: its pinned one, else the newest (CR-005). */
function used<T>(all: DefinitionVersion<T>[], key: unknown, version: unknown): DefinitionVersion<T> | null {
  if (typeof key !== "string" || !key) {
    return null;
  }
  const versions = all.filter((item) => item.key === key);
  if (typeof version === "number") {
    return versions.find((item) => item.version === version) ?? null;
  }
  return versions.reduce<DefinitionVersion<T> | null>((best, item) => (!best || item.version > best.version ? item : best), null);
}

const severityText = (severity: Severity | undefined) => (severity ? severityLabels[severity] : "không báo");
const typeText = (type: string) => COLUMN_TYPES.find((item) => item.type === type)?.label ?? type;

function Limited({ items }: { items: string[] }) {
  const shown = items.slice(0, LIST_LIMIT);
  return (
    <ul className="wf-summary-list">
      {shown.map((item, index) => (
        <li key={index}>{item}</li>
      ))}
      {items.length > shown.length && <li className="muted">và {items.length - shown.length} mục nữa</li>}
    </ul>
  );
}

/**
 * CR-019: what a step does, in words, for the read-only diagram: the saved
 * definition it uses (columns, keys, rules) and the steps it reads from and
 * sends to. Display only; nothing is computed here.
 */
export function StepSummary({
  node,
  nodes,
  edges,
}: {
  node: WorkflowNode;
  nodes: WorkflowNode[];
  edges: WorkflowEdge[];
}) {
  const [saved, setSaved] = useState<StepDefinitions | null>(null);
  const run = useRunDefinitions();
  useEffect(() => {
    let live = true;
    Promise.all([listSourceSchemas(), listReconcileSets(), listCriteriaSets(), listClassifications()])
      .then(
        ([schemas, sets, criteria, classifications]) =>
          live && setSaved(withRunDefinitions({ schemas, sets, criteria, classifications }, run)),
      )
      .catch(() => live && setSaved(run ?? { schemas: [], sets: [], criteria: [], classifications: [] }));
    return () => {
      live = false;
    };
  }, [node.id, node.params, run]);

  const from = edges.filter((edge) => edge.toNode === node.id);
  const to = edges.filter((edge) => edge.fromNode === node.id);
  // Column names by key, from every saved file schema.
  const columnLabel = new Map<string, string>();
  for (const schema of saved?.schemas ?? []) {
    // Preset columns too, not only the declared ones.
    for (const column of [...schema.definition.columns, ...(schema.columns ?? [])]) {
      columnLabel.set(column.key, column.label ?? column.key);
    }
  }
  // CR-044 §4: the columns a "Ghép bảng" step names and adds.
  for (const other of nodes.filter((n) => n.kind === LINK_KIND)) {
    linkedColumns(other.params, [], []).forEach((c) => columnLabel.set(c.key, c.label ?? c.key));
    linkDraft(other.params)?.columns.forEach((c) => {
      if (c.key !== c.column) columnLabel.set(c.key, c.name);
    });
  }
  // Columns of a reconciliation table: presence and each comparison's result.
  columnLabel.set("presence", "Có ở cả hai tệp");
  for (const set of saved?.sets ?? []) {
    for (const comparison of set.definition.comparisons) {
      columnLabel.set(`${comparison.id}_result`, `Kết quả so sánh “${comparison.id}”`);
    }
  }
  const col = (key: string) => columnLabel.get(key) ?? key;
  /** A step by its label and, when it uses one, the name of its saved definition. */
  const labelOf = (id: string) => {
    const other = nodes.find((item) => item.id === id);
    if (!other) {
      return id;
    }
    const name =
      saved &&
      (readsWorkbook(other.kind)
        ? used(saved.schemas, other.params.schema, other.params.schema_version)
        : other.kind === "reconcile.tables"
          ? used(saved.sets, other.params.set, other.params.set_version)
          : other.kind === "check.criteria"
            ? used(saved.criteria, other.params.criteria, other.params.criteria_version)
            : other.kind === CLASSIFY_KIND
              ? used(saved.classifications, other.params.classification, other.params.classification_version)
              : null)?.definition.name;
    return name ? `${other.label} “${name}”` : other.label;
  };
  const terms = (items: ReconcileTerm[]) =>
    items.map((term, index) => `${term.negate ? "− " : index > 0 ? "+ " : ""}${col(term.column)}`).join(" ");

  let body: React.ReactNode = null;
  if (node.kind === "trigger.manual") {
    body = <p>Quy trình bắt đầu khi bạn bấm “Chạy” và chọn tệp, thư mục cho từng bước nguồn.</p>;
  } else if (node.kind === "flow.merge_findings") {
    body = <p>Gộp kết quả của {from.length} bước nối vào thành một danh sách.</p>;
  } else if (node.kind === "output.excel") {
    body = (
      <p>
        Ghi kết quả ra Excel, kiểu <strong>{paramValueText("mode", node.params.mode ?? "report")}</strong>, tên{" "}
        <strong>“{String(node.params.name ?? "Kết quả kiểm tra")}”</strong> kèm ngày bán. Không sửa tệp đã nạp.
      </p>
    );
  } else if (node.kind === "output.store_run") {
    body = <p>Lưu kết quả vào Lịch sử để xem và xác minh; lần chạy ghi lại tệp và phiên bản đã dùng.</p>;
  } else if (readsWorkbook(node.kind)) {
    const schema = saved && used(saved.schemas, node.params.schema, node.params.schema_version);
    body = !saved ? (
      <p className="muted">Đang đọc khai báo cột…</p>
    ) : !schema ? (
      <p>Chưa khai báo cột cho tệp này.</p>
    ) : (
      <>
        <p>
          {mergesDays({ type: node.kind, params: node.params })
            ? "Gộp các tệp trong khoảng ngày thành một bảng, đọc"
            : node.kind === FOLDER_KIND
              ? "Mỗi ngày đọc một tệp trong thư mục"
              : node.kind === FILES_KIND
                ? "Đọc mọi tệp trong thư mục"
                : "Đọc tệp"} theo khai báo <strong>“{schema.definition.name}”</strong> (v{schema.version}).
        </p>
        <dl className="wf-facts">
          <div>
            <dt>Trang tính</dt>
            <dd>{schema.definition.sheet.kind === "NAMED" ? schema.definition.sheet.name : "Trang đầu tiên"}</dd>
          </div>
          <div>
            <dt>Dòng tiêu đề</dt>
            <dd>
              {schema.definition.layout.kind === "HEADER"
                ? (schema.definition.layout.header_row ?? "Tự tìm")
                : schema.definition.layout.kind === "POSITION"
                  ? `Không có; dữ liệu từ dòng ${schema.definition.layout.first_data_row}`
                  : "Báo cáo cuối ngày KiotViet"}
            </dd>
          </div>
        </dl>
        <h4>Cột dùng ({schema.definition.columns.length})</h4>
        <Limited
          items={schema.definition.columns.map(
            (column) => `${column.label ?? column.key} · ${typeText(column.type)}${column.required ? " · bắt buộc" : ""}`,
          )}
        />
      </>
    );
  } else if (node.kind === "table.filter") {
    // CR-023: what the step keeps, from its own parameters.
    const columns = Array.isArray(node.params.columns) ? node.params.columns.map(String) : [];
    const values = Array.isArray(node.params.row_values) ? node.params.row_values.map(String) : [];
    const rowColumn = typeof node.params.row_column === "string" ? node.params.row_column : "";
    body = (
      <>
        <p>
          {rowColumn && values.length > 0 ? (
            <>
              Chỉ giữ dòng có <strong>{col(rowColumn)}</strong> là {values.map((v) => `“${v}”`).join(", ")}
              {" "}(không phân biệt hoa thường).
            </>
          ) : (
            "Giữ mọi dòng."
          )}{" "}
          {rangeColumn(node.kind, node.params) && (
            <>
              Lọc <strong>{col(rangeColumn(node.kind, node.params))}</strong> theo khoảng ngày chọn khi chạy.{" "}
            </>
          )}
          Không đổi giá trị nào.
        </p>
        <h4>Cột giữ lại ({columns.length})</h4>
        <Limited items={columns.map(col)} />
      </>
    );
  } else if (node.kind === "table.group") {
    // CR-027: how the step groups, from its own parameters.
    const list = (value: unknown) => (Array.isArray(value) ? value.map(String) : []);
    const parts: [string, string[]][] = [
      ["Lấy 1 lần", list(node.params.once)],
      ["Cộng dồn", list(node.params.sum)],
      ["Gộp chữ", list(node.params.join)],
      ["Nhỏ nhất", list(node.params.min)],
      ["Lớn nhất", list(node.params.max)],
    ];
    const { split } = groupOf(node.params);
    const by = list(node.params.group_by).map(
      (key) =>
        col(key) +
        (list(node.params.by_day).includes(key) ? " (theo ngày)" : list(node.params.by_month).includes(key) ? " (theo tháng)" : ""),
    );
    body = (
      <>
        <p>
          Mỗi nhóm <strong>{by.join(" + ") || "(chưa chọn)"}</strong> thành một dòng;
          mỗi dòng giữ các dòng nguồn của nó.{node.params.count === "lines" && " Có đếm số dòng của nhóm."}
          {split && ` Tách ${col(split.column)} thành cột: ${split.values.map((v) => v.value).join(", ")}, ${SPLIT_OTHER}.`}
        </p>
        <div className="wf-summary-blocks">
          {parts
            .filter(([, keys]) => keys.length > 0)
            .map(([label, keys]) => (
              <section key={label} className="wf-summary-block">
                <h4>
                  {label} ({keys.length})
                </h4>
                <Limited items={keys.map(col)} />
              </section>
            ))}
        </div>
      </>
    );
  } else if (node.kind === LINK_KIND) {
    // CR-044 §4: the sentence of the step, from its own parameters.
    const link = linkDraft(node.params);
    const op = Object.fromEntries(LINK_OPS.map((o) => [o.op, o.label]));
    body = !link ? (
      <p>Chưa có cách ghép.</p>
    ) : (
      <>
        <p>
          Ghép vào <strong>“{link.name}”</strong>: mỗi dòng bảng trái với mọi dòng bảng phải thỏa các điều kiện sau.
        </p>
        <ul className="wf-summary-list">
          {link.keys.map((k, i) => (
            <li key={`k${i}`}>
              {col(k.left)} bằng {col(k.right)}
            </li>
          ))}
          {link.conditions.map((c, i) => (
            <li key={`c${i}`}>
              {col(c.left)} {op[c.op]} {col(c.right)}
            </li>
          ))}
          {link.time && (
            <li>
              {col(link.time.right)} từ {link.time.before || "không giới hạn"} phút trước đến{" "}
              {link.time.after || "không giới hạn"} phút sau {col(link.time.left)}
            </li>
          )}
        </ul>
        <h4>Cột lấy ra ({link.columns.length})</h4>
        <Limited items={link.columns.map((c) => c.name)} />
      </>
    );
  } else if (node.kind === COMBINE_KIND) {
    const keys = textList(node.params.duplicate_key);
    body = (
      <p>
        Nối các tệp thành một bảng, thêm cột Tên tệp và Ngày giao dịch. Đơn trùng nhận ra theo{" "}
        <strong>{keys.length > 0 ? keys.map(col).join(" + ") : "mã chứng từ và Ngày bán"}</strong>: giống hệt thì giữ một, khác nội dung thì dừng để chọn tệp.
      </p>
    );
  } else if (node.kind === CLASSIFY_KIND) {
    // CR-044 §5: the classes in the order they are tried.
    const conditions =
      saved && used(saved.classifications, node.params.classification, node.params.classification_version);
    const draft = classifyDraft(node.params, conditions?.definition ?? null);
    body = !saved ? (
      <p className="muted">Đang đọc các loại…</p>
    ) : draft.classes.length === 0 ? (
      <p>Chưa có loại nào.</p>
    ) : (
      <>
        <p>
          Thêm cột <strong>“{draft.name}”</strong>. Mỗi dòng nhận loại đầu tiên khớp, xét từ trên xuống; không khớp loại
          nào thì vào “Chưa phân loại”, thiếu dữ liệu để xét thì vào “Chưa đủ dữ liệu”.
        </p>
        <h4>Các loại ({draft.classes.length})</h4>
        <ol className="wf-summary-list">
          {draft.classes.map((c) => (
            <li key={c.id}>
              <strong>{c.name}</strong>: {whenSummary(c.when, draft.criteria)}
            </li>
          ))}
        </ol>
      </>
    );
  } else if (node.kind === "reconcile.tables") {
    const set = saved && used(saved.sets, node.params.set, node.params.set_version);
    body = !saved ? (
      <p className="muted">Đang đọc cấu hình đối soát…</p>
    ) : !set ? (
      <p>Chưa có cấu hình đối soát.</p>
    ) : (
      <>
        <p>
          Ghép hai tệp theo cấu hình <strong>“{set.definition.name}”</strong> (v{set.version}).
        </p>
        <div className="wf-summary-blocks">
          <section className="wf-summary-block">
            <h4>Ghép theo</h4>
            <Limited items={set.definition.keys.map((key) => `${col(key.left)} ↔ ${col(key.right)}`)} />
          </section>
          <section className="wf-summary-block">
            <h4>So sánh ({set.definition.comparisons.length})</h4>
            <Limited
          items={set.definition.comparisons.map(
            (c) => `${terms(c.left)} ${c.text ? "giống" : "="} ${terms(c.right)}${c.blank_as === "ZERO" ? " (ô trống tính là 0)" : ""}${c.report ? ` · không khớp thì báo: ${severityText(c.report)}` : ""}`,
          )}
            />
          </section>
        </div>
        <dl className="wf-facts">
          <div>
            <dt>Chỉ có ở bên trái</dt>
            <dd>{severityText(set.definition.missing?.left_only)}</dd>
          </div>
          <div>
            <dt>Chỉ có ở bên phải</dt>
            <dd>{severityText(set.definition.missing?.right_only)}</dd>
          </div>
        </dl>
      </>
    );
  } else if (node.kind === "check.criteria") {
    const set = saved && used(saved.criteria, node.params.criteria, node.params.criteria_version);
    const combination = set?.definition.combination;
    const groups = rowGroupsOf(node.params);
    body = !saved ? (
      <p className="muted">Đang đọc bộ tiêu chí…</p>
    ) : !set || !combination ? (
      <p>Chưa có bộ tiêu chí.</p>
    ) : (
      <>
        <p>
          Kiểm tra {groups ? "các dòng của bảng vào theo nhóm" : "từng dòng của bảng vào"} theo bộ tiêu chí{" "}
          <strong>“{set.definition.name}”</strong> (v{set.version}).
        </p>
        {groups && (
          <p>
            Nhóm theo <strong>{col(groups.column)}</strong>, đạt khi {GROUP_PASS[groups.pass].toLowerCase()}.
          </p>
        )}
        {combination.kind === "CONDITIONAL" || combination.kind === "RULES" ? (
          <>
            <h4>Quy tắc ({combination.rules.length})</h4>
            <Limited items={combination.rules.map((rule) => `${rule.name} · ${severityLabels[rule.severity]}`)} />
          </>
        ) : combination.kind === "PREFIX_TABLE" ? (
          <>
            <h4>Theo mã nhân viên ({col(combination.staff_column)})</h4>
            <Limited
              items={combination.rows.map(
                (row) => `${row.prefix}…: ${col(row.non_zero)} khác 0, ${col(row.zero)} bằng 0 · ${severityLabels[row.severity]}`,
              )}
            />
          </>
        ) : combination.kind === "DECISION_TABLE" ? (
          <p>
            Bảng quyết định theo {col(combination.key_column)}: {combination.rows.length} dòng, {combination.columns.length} cột điều kiện.
          </p>
        ) : (
          <>
            <h4>Tiêu chí ({set.definition.criteria.length})</h4>
            <Limited items={set.definition.criteria.map((c) => c.label ?? col(c.column))} />
          </>
        )}
        {set.definition.message && (
          <p className="finding-sub">Nội dung kết quả: {set.definition.message}</p>
        )}
      </>
    );
  }

  // CR-041: a run older than its own copies shows today's configuration; say so.
  const kept: Record<string, [{ key: string }[], unknown] | undefined> = run
    ? {
        [EXCEL_KIND]: [run.schemas, node.params.schema],
        [FOLDER_KIND]: [run.schemas, node.params.schema],
        [FILES_KIND]: [run.schemas, node.params.schema],
        "reconcile.tables": [run.sets, node.params.set],
        "check.criteria": [run.criteria, node.params.criteria],
        [CLASSIFY_KIND]: [run.classifications, node.params.classification],
      }
    : {};
  const ref = kept[node.kind];
  const notKept = ref !== undefined && !ref[0].some((item) => item.key === ref[1]);

  return (
    <div className="wf-summary">
      {body}
      {notKept && (
        <p className="muted">Lần chạy này không giữ cấu hình của bước; phần trên là cấu hình hiện tại, có thể khác lúc chạy.</p>
      )}
      <dl className="wf-facts">
        <div>
          <dt>Nhận từ</dt>
          <dd>{from.length === 0 ? "Không" : from.map((edge) => (edge.branch || edge.dataLabel ? `${labelOf(edge.fromNode)} (${edge.branch || edge.dataLabel})` : labelOf(edge.fromNode))).join(", ")}</dd>
        </div>
        <div>
          <dt>Gửi tới</dt>
          <dd>{to.length === 0 ? "Không" : [...new Set(to.map((edge) => labelOf(edge.toNode)))].join(", ")}</dd>
        </div>
      </dl>
    </div>
  );
}
