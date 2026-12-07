// WF-088 (CR-004 §4.2, P-2): "Chỉ giữ dòng" in the Tệp Excel modal.
import { describe, expect, it } from "vitest";

import seed from "../seeds/hdct-bc-theo-don.json";
import type { SourceSchemaDefinition } from "../types";
import {
  blankColumn,
  draftProblems,
  emptyDraft,
  filterColumns,
  fromDefinition,
  offFilter,
  toDefinition,
  type SchemaDraft,
} from "./sourceSchema";

const invoice = (): SchemaDraft => ({
  ...emptyDraft(),
  key: "hdct",
  name: "Hóa đơn chi tiết",
  code: "HDCT",
  columns: [
    { ...blankColumn("A"), key: "invoice_code", label: "Mã hóa đơn", type: "CODE" },
    { ...blankColumn("B"), key: "amount", label: "Tiền", type: "MONEY" },
  ],
});

describe("row filter draft", () => {
  it("is off by default and then leaves no row_filter key", () => {
    const definition = toDefinition(invoice());
    expect(invoice().filter).toEqual(offFilter());
    expect("row_filter" in definition).toBe(false);
  });

  it("turns on and off; off keeps the fields but stores nothing", () => {
    const on: SchemaDraft = {
      ...invoice(),
      filter: { on: true, kind: "PREFIX_IN", column: "invoice_code", prefixes: " HD, chhd ,, " },
    };
    expect(toDefinition(on).row_filter).toEqual({
      kind: "PREFIX_IN",
      column: "invoice_code",
      prefixes: ["HD", "chhd"],
    });
    const off = { ...on, filter: { ...on.filter, on: false } };
    expect("row_filter" in toDefinition(off)).toBe(false);
    expect(off.filter.prefixes).toBe(" HD, chhd ,, ");
    // Off: the stored text is the same as a schema that never had one.
    expect(JSON.stringify(toDefinition(off))).toBe(JSON.stringify(toDefinition(invoice())));
  });

  it("round-trips both forms between draft and definition", () => {
    for (const filter of [
      { kind: "PREFIX_IN" as const, column: "invoice_code", prefixes: ["HD", "CHHD"] },
      { kind: "HAS_VALUE" as const, column: "amount" },
    ]) {
      const definition = { ...toDefinition(invoice()), row_filter: filter };
      const draft = fromDefinition("hdct", definition);
      expect(draft.filter.on).toBe(true);
      expect(toDefinition(draft)).toEqual(definition);
    }
  });

  it("keeps the seed end-of-day filter when the schema is edited", () => {
    const stored = (seed as unknown as { source_schemas: Record<string, SourceSchemaDefinition> }).source_schemas;
    const daily = Object.entries(stored).find(([, d]) => d.layout.kind === "KIOTVIET_DAILY_REPORT");
    expect(daily).toBeDefined();
    const [key, definition] = daily!;
    expect(toDefinition(fromDefinition(key, definition)).row_filter).toEqual(definition.row_filter);
  });

  it("reports what blocks saving", () => {
    const on = (patch: Partial<SchemaDraft["filter"]>): SchemaDraft => ({
      ...invoice(),
      filter: { on: true, kind: "PREFIX_IN", column: "invoice_code", prefixes: "HD", ...patch },
    });
    expect(draftProblems(on({}))).toEqual([]);
    expect(draftProblems(on({ column: "" }))).toContain("Chỉ giữ dòng: chọn cột.");
    expect(draftProblems(on({ prefixes: " , " }))).toContain(
      "Chỉ giữ dòng: nhập 1–50 tiền tố, cách nhau bởi dấu phẩy.",
    );
    expect(draftProblems(on({ kind: "HAS_VALUE", prefixes: "" }))).toEqual([]);
    const unticked = on({});
    unticked.columns[0].include = false;
    expect(draftProblems(unticked)).toContain("Chỉ giữ dòng: cột “invoice_code” không còn được dùng.");
    expect(draftProblems({ ...on({ column: "" }), filter: { ...offFilter(), column: "" } })).toEqual([]);
  });

  it("offers the used columns, or the preset ones for the end-of-day report", () => {
    expect(filterColumns(invoice(), []).map((c) => c.key)).toEqual(["invoice_code", "amount"]);
    const preset = [{ key: "document_code", label: "Mã chứng từ", type: "CODE" as const, required: false, group_value: false }];
    const daily: SchemaDraft = { ...emptyDraft(), mode: "KIOTVIET_DAILY_REPORT" };
    expect(filterColumns(daily, preset)).toEqual([{ key: "document_code", label: "Mã chứng từ" }]);
    // A stored column the list does not know stays offered.
    const unknown = { ...daily, filter: { ...offFilter(), on: true, column: "other" } };
    expect(filterColumns(unknown, []).map((c) => c.key)).toEqual(["other"]);
  });
});
