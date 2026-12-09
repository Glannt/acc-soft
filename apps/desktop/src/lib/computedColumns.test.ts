// WF-089: computed columns per group in the Excel-file editor, and the choice
// of line / order table in reconcile and check definitions.
import { describe, expect, it } from "vitest";

import { emptyConditionalDraft, fromConditionalDefinition, toConditionalDefinition } from "./conditionalDraft";
import { emptySetDraft, fromSetDefinition, toSetDefinition } from "./reconcileSet";
import {
  blankColumn,
  defaultGrain,
  draftProblems,
  emptyDraft,
  fromDefinition,
  groupValueColumns,
  newComputed,
  sumColumns,
  withPaymentLabel,
  tableColumns,
  toDefinition,
} from "./sourceSchema";
import type { SchemaDraft } from "./sourceSchema";
import type { DefinitionVersion, SchemaColumn, SourceSchemaDefinition } from "../types";

const invoice = (): SchemaDraft => ({
  ...emptyDraft(),
  key: "hdct",
  name: "Hóa đơn chi tiết",
  code: "HDCT",
  columns: [
    { ...blankColumn("A"), key: "invoice", label: "Mã hóa đơn", type: "CODE", groupKey: true },
    { ...blankColumn("B"), key: "line_total", label: "Thành tiền", type: "MONEY" },
    { ...blankColumn("C"), key: "qty", label: "Số lượng", type: "QUANTITY" },
    { ...blankColumn("D"), key: "discount", label: "Giảm giá hóa đơn", type: "MONEY", groupValue: true },
    { ...blankColumn("E"), key: "cash", label: "Tiền mặt", type: "MONEY", groupValue: true },
    { ...blankColumn("F"), key: "note", label: "Ghi chú", type: "TEXT", groupValue: true },
  ],
});

describe("computed columns (WF-089)", () => {
  it("offers line Tiền / Số lượng columns to sum and group values of one type as terms", () => {
    const draft = invoice();
    expect(sumColumns(draft).map((c) => c.key)).toEqual(["line_total", "qty"]);
    expect(groupValueColumns(draft, "MONEY").map((c) => c.key)).toEqual(["discount", "cash"]);
    expect(groupValueColumns(draft, "QUANTITY")).toEqual([]);
  });

  it("adds a sum and a payment label with keys no column uses", () => {
    const draft = invoice();
    const sum = newComputed(draft, "GROUP_SUM");
    expect(sum).toEqual({
      key: "tong_tien_don",
      name: "Tổng tiền đơn",
      formula: { kind: "GROUP_SUM", column: "line_total", terms: [], blank_as_zero: false },
    });
    const label = newComputed({ ...draft, computed: [sum] }, "PAYMENT_LABEL");
    expect(label.formula).toEqual({ kind: "PAYMENT_LABEL", columns: ["discount", "cash"] });
    expect(label.key).toBe("phuong_thuc_thanh_toan");
  });

  it("stores computed columns and reads them back; a draft without any stores no field", () => {
    const draft = invoice();
    expect("computed_columns" in toDefinition(draft)).toBe(false);
    const withSum: SchemaDraft = {
      ...draft,
      computed: [
        {
          key: "tong",
          name: " Tổng tiền đơn ",
          formula: {
            kind: "GROUP_SUM",
            column: "line_total",
            terms: [{ column: "discount", negate: true }],
            blank_as_zero: false,
          },
        },
      ],
    };
    const stored = toDefinition(withSum);
    expect(stored.computed_columns).toEqual([{ ...withSum.computed[0], name: "Tổng tiền đơn" }]);
    expect(fromDefinition("hdct", stored).computed).toEqual(stored.computed_columns);
  });

  it("reads a schema saved before WF-089 with no computed columns", () => {
    const old = toDefinition(invoice());
    delete old.computed_columns;
    expect(fromDefinition("hdct", old).computed).toEqual([]);
  });

  it("blocks saving computed columns without a group column or with columns not chosen", () => {
    const draft = invoice();
    const sum = newComputed(draft, "GROUP_SUM");
    const ungrouped: SchemaDraft = {
      ...draft,
      columns: draft.columns.map((c) => ({ ...c, groupKey: false, groupValue: false })),
      computed: [sum],
    };
    expect(draftProblems(ungrouped)).toContain("Cột tính theo đơn cần chọn cột nhóm.");
    const unpicked: SchemaDraft = {
      ...draft,
      computed: [{ ...sum, formula: { kind: "PAYMENT_LABEL", columns: [] } }],
    };
    expect(draftProblems(unpicked)).toEqual(["Cột tính “Tổng tiền đơn”: chọn ít nhất một cột tiền."]);
    expect(draftProblems({ ...draft, computed: [sum] })).toEqual([]);
  });
});

describe("payment labels per column (07/12/2026)", () => {
  const withLabels = (labels: Record<string, string>): SchemaDraft => {
    const draft = invoice();
    const pay = newComputed(draft, "PAYMENT_LABEL");
    return { ...draft, computed: [{ ...pay, formula: { kind: "PAYMENT_LABEL", columns: ["discount", "cash"], labels } }] };
  };

  it("sets and clears a label; no labels key when none is left", () => {
    const f = { kind: "PAYMENT_LABEL" as const, columns: ["cash"] };
    const set = withPaymentLabel(f, "cash", "TM");
    expect(set).toEqual({ ...f, labels: { cash: "TM" } });
    expect(withPaymentLabel(set, "cash", "")).toEqual(f);
  });

  it("stores trimmed labels of chosen columns, reads them back, and stores none for an old formula", () => {
    const stored = toDefinition(withLabels({ cash: " TM ", discount: "  ", note: "X" }));
    expect(stored.computed_columns?.[0].formula).toEqual({
      kind: "PAYMENT_LABEL",
      columns: ["discount", "cash"],
      labels: { cash: "TM" },
    });
    expect(fromDefinition("hdct", stored).computed).toEqual(stored.computed_columns);
    expect(JSON.stringify(toDefinition(withLabels({})).computed_columns)).not.toContain("labels");
  });

  it("blocks labels that are too long, reserved or alike (case ignored, column names included)", () => {
    expect(draftProblems(withLabels({ cash: "TM" }))).toEqual([]);
    const name = "Phương thức thanh toán";
    expect(draftProblems(withLabels({ cash: "x".repeat(41) }))).toEqual([
      `Cột tính “${name}”: nhãn “${"x".repeat(41)}” dài quá 40 ký tự.`,
    ]);
    expect(draftProblems(withLabels({ cash: "không có thanh toán" }))).toEqual([
      `Cột tính “${name}”: nhãn “không có thanh toán” trùng kết quả cố định.`,
    ]);
    expect(draftProblems(withLabels({ discount: "TM", cash: "tm" }))).toEqual([
      `Cột tính “${name}”: hai cột cùng ra nhãn “tm”.`,
    ]);
    expect(draftProblems(withLabels({ cash: "GIẢM GIÁ HÓA ĐƠN" }))).toEqual([
      `Cột tính “${name}”: hai cột cùng ra nhãn “GIẢM GIÁ HÓA ĐƠN”.`,
    ]);
  });
});

describe("line or order table (WF-089)", () => {
  const col = (key: string): SchemaColumn => ({ key, type: "MONEY", required: false, group_value: false });
  const schema = (orderColumns?: SchemaColumn[]): DefinitionVersion<SourceSchemaDefinition> => ({
    key: "hdct",
    version: 1,
    status: "DRAFT",
    definition: toDefinition(invoice()),
    sha256: "x",
    changeReason: null,
    createdAt: "",
    columns: [col("line_total")],
    ...(orderColumns ? { orderColumns } : {}),
  });

  it("reads the order table by default when the file has one", () => {
    expect(defaultGrain(schema([col("tong")]))).toBe("ORDER");
    expect(defaultGrain(schema())).toBe("LINE");
    expect(defaultGrain(null)).toBe("LINE");
    expect(tableColumns(schema([col("tong")]), "ORDER").map((c) => c.key)).toEqual(["tong"]);
    expect(tableColumns(schema([col("tong")]), "LINE").map((c) => c.key)).toEqual(["line_total"]);
  });

  it("writes only an ORDER choice, so a set saved before keeps its content", () => {
    const draft = { ...emptySetDraft(), name: "HDCT ↔ BC", leftAggregation: "NONE" as const, rightAggregation: "NONE" as const };
    const line = toSetDefinition({ ...draft, leftTable: "LINE", rightTable: "LINE" });
    expect("left_table" in line || "right_table" in line).toBe(false);
    const order = toSetDefinition({ ...draft, leftTable: "ORDER", rightTable: "LINE" });
    expect(order.left_table).toBe("ORDER");
    expect(fromSetDefinition("k", line)).toMatchObject({ leftTable: "LINE", rightTable: "LINE" });
    expect(fromSetDefinition("k", order).leftTable).toBe("ORDER");
  });

  it("a check on a file keeps the line table unless ORDER is chosen", () => {
    const draft = { ...emptyConditionalDraft(), name: "Kiểm tra" };
    expect("table" in toConditionalDefinition(draft, [])).toBe(false);
    const order = toConditionalDefinition({ ...draft, table: "ORDER" }, []);
    expect(order.table).toBe("ORDER");
    expect(fromConditionalDefinition("k", order).table).toBe("ORDER");
    expect(fromConditionalDefinition("k", toConditionalDefinition(draft, [])).table).toBe("LINE");
  });
});
