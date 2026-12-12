import { describe, expect, it } from "vitest";
import { cellOf, cellProblem, cellTest, emptyCell, rightText } from "./cells";
import type { OpOption } from "./cells";
import type { SchemaColumn } from "../types";

// CR-024: the right side of a comparison is terms each + or −, like a reconcile comparison.
const columns = [
  { key: "can_tra", label: "Cần trả khách", type: "MONEY", required: false },
  { key: "da_tra", label: "Đã trả khách", type: "MONEY", required: false },
  { key: "phi", label: "Phí", type: "MONEY", required: false },
] as SchemaColumn[];
const options: OpOption[] = [{ op: "CMP_EQ", label: "= bằng", types: ["MONEY"], operand: "value", caseOption: false }];
const name = (k: string) => columns.find((c) => c.key === k)?.label ?? k;

describe("terms on the right side of a criterion", () => {
  it("Cần trả khách = − Đã trả khách", () => {
    const cell = { ...emptyCell("CMP_EQ"), right: "da_tra", negate: true };
    const test = cellTest(cell);
    expect(test).toEqual({
      op: "COMPARE",
      cmp: "EQ",
      right: { op: "SUB", left: { const: "0" }, right: { column: "da_tra" } },
    });
    expect(cellOf(test)).toEqual(cell);
    expect(rightText(cell, name)).toBe("− cột Đã trả khách");
  });

  it("three terms fold left and read back", () => {
    const cell = {
      ...emptyCell("CMP_EQ"),
      right: "da_tra",
      negate: true,
      more: [
        { negate: false, column: "phi", text: "" },
        { negate: true, column: "", text: "500" },
      ],
    };
    expect(cellTest(cell)).toEqual({
      op: "COMPARE",
      cmp: "EQ",
      right: {
        op: "SUB",
        left: { op: "ADD", left: { op: "SUB", left: { const: "0" }, right: { column: "da_tra" } }, right: { column: "phi" } },
        right: { const: "500" },
      },
    });
    expect(cellOf(cellTest(cell))).toEqual(cell);
    expect(rightText(cell, name)).toBe("− cột Đã trả khách + cột Phí − 500");
    expect(cellProblem(cell, "MONEY", columns, options)).toBeNull();
    expect(cellProblem({ ...cell, more: [{ negate: false, column: "", text: "" }] }, "MONEY", columns, options)).toBe(
      "nhập giá trị so.",
    );
  });

  it("one plain term stays a plain side", () => {
    expect(cellTest({ ...emptyCell("CMP_EQ"), right: "da_tra" })).toEqual({
      op: "COMPARE",
      cmp: "EQ",
      right: { column: "da_tra" },
    });
  });
});
