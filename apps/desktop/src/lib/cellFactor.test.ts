import { describe, expect, it } from "vitest";
import { cellOf, cellProblem, cellTest, emptyCell, rawText, rightText } from "./cells";
import type { CellDraft, Factor, OpOption } from "./cells";
import { MAX_ID_CHARS, nextId } from "./conditionalDraft";
import { keyFromLabel } from "./sourceSchema";
import type { CriteriaTest, SchemaColumn } from "../types";

// Owner, 29/12/2026: ×, ÷ and % in a criterion ("Giảm giá hóa đơn = 5% Tổng tiền hàng").
it("ids made from long names fit the core's 20 characters", () => {
  const taken = ["giam_gia_bang_5_tong"];
  expect(keyFromLabel("Giảm giá bằng 5% tổng tiền hàng", new Set(), MAX_ID_CHARS)).toBe(taken[0]);
  for (const id of [keyFromLabel("Giảm giá bằng 5% tổng tiền hàng", new Set(taken), MAX_ID_CHARS), nextId(`${taken[0]}_`, taken)]) {
    expect(id).toMatch(/^[a-z][a-z0-9_]{0,19}$/);
    expect(taken).not.toContain(id);
  }
});

const columns = [
  { key: "giam", label: "Giảm giá hóa đơn", type: "MONEY", required: false },
  { key: "tong", label: "Tổng tiền hàng", type: "MONEY", required: false },
  { key: "sl", label: "Số lượng", type: "QUANTITY", required: false },
] as SchemaColumn[];
const options: OpOption[] = [{ op: "CMP_EQ", label: "= bằng", types: ["MONEY", "PERCENT"], operand: "value", caseOption: false }];
const name = (k: string) => columns.find((c) => c.key === k)?.label ?? k;
const cell = (factor: Factor, more: CellDraft["more"] = []): CellDraft => ({ ...emptyCell("CMP_EQ"), right: "tong", factor, more });
const right = (c: CellDraft) => (cellTest(c) as { right: unknown }).right;
const percent = (text: string) => cell({ op: "PCT", column: "", text });

describe("×, ÷ and % on a column", () => {
  it("5% of a column is × 0.05, exact, and reads back as 5%", () => {
    for (const [typed, stored] of [["5", "0.05"], ["12.5", "0.125"], ["0.5", "0.005"], ["7.25", "0.0725"], ["10", "0.1"], ["99", "0.99"]] as const) {
      expect(right(percent(typed))).toEqual({ op: "MUL", left: { column: "tong" }, right: { const: stored } });
      expect(cellOf(cellTest(percent(typed)))).toEqual(percent(typed));
    }
    expect(right(percent("5%"))).toEqual(right(percent("5")));
    expect(right(percent("100"))).toEqual({ op: "MUL", left: { column: "tong" }, right: { const: "1" } });
    expect(rightText(percent("5"), name)).toBe("5% cột Tổng tiền hàng");
    expect(cellProblem(percent("5"), "MONEY", columns, options)).toBeNull();
  });

  it("× and ÷ by a number or a column", () => {
    const times = cell({ op: "MUL", column: "sl", text: "" });
    expect(right(times)).toEqual({ op: "MUL", left: { column: "tong" }, right: { column: "sl" } });
    const over = cell({ op: "DIV", column: "", text: "1.1" }, [{ negate: true, column: "giam", text: "" }]);
    expect(right(over)).toEqual({
      op: "SUB",
      left: { op: "DIV", left: { column: "tong" }, right: { const: "1.1" }, rounding: { mode: "NONE" } },
      right: { column: "giam" },
    });
    for (const c of [times, over]) {
      expect(cellOf(cellTest(c))).toEqual(c);
    }
    expect(rightText(over, name)).toBe("cột Tổng tiền hàng ÷ 1.1 − cột Giảm giá hóa đơn");
  });

  it("says what is missing", () => {
    const problem = (c: CellDraft) => cellProblem(c, "MONEY", columns, options);
    expect(problem(percent(""))).toBe("nhập số phần trăm, ví dụ 5 hoặc 7.5.");
    expect(problem(cell({ op: "MUL", column: "", text: "x" }))).toBe("nhập số để nhân hoặc chia, ví dụ 1.1.");
    expect(problem(cell({ op: "DIV", column: "", text: "0" }))).toBe("không chia cho 0.");
    // The case the owner hit: "5%" typed as the amount.
    expect(problem({ ...emptyCell("CMP_EQ"), text: "5%" })).toMatch(/chọn cột đó ở Vế phải, rồi chọn %/);
    // In a % column "5%" is simply 5.
    const five = { ...emptyCell("CMP_EQ"), text: "5%" };
    expect(cellProblem(five, "PERCENT", columns, options)).toBeNull();
    expect(right(five)).toEqual({ const: "5" });
  });

  it("keeps a comparison it cannot show, and tells it in words", () => {
    const stored: CriteriaTest = {
      op: "COMPARE",
      cmp: "EQ",
      left: { op: "MUL", left: { column: "giam" }, right: { const: "20" } },
      right: { column: "tong" },
    };
    const opened = cellOf(stored);
    expect(cellTest(opened)).toBe(stored);
    expect(cellProblem(opened, undefined, columns, options)).toBeNull();
    expect(rawText(stored, "", name)).toBe("cột Giảm giá hóa đơn × 20 = cột Tổng tiền hàng");
  });
});
