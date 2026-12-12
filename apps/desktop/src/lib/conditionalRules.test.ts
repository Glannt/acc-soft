import { describe, expect, it } from "vitest";

import { elseResult, scenarioTables, targetResult } from "./conditionalRules";
import type { ScenarioTable } from "./conditionalRules";
import type { ConditionalAction, ConditionalRule, Truth } from "../types";

const T: Truth = "TRUE";
const F: Truth = "FALSE";
const U: Truth = "UNKNOWN";
const pass = "PASS";
const fail = "FAIL";
const unk = "INSUFFICIENT_DATA";

/** Same order as the Rust test `conditional_actions_follow_the_cr014_table`. */
const PAIRS: [Truth, Truth][] = [
  [T, T],
  [T, F],
  [T, U],
  [F, T],
  [F, F],
  [F, U],
  [U, T],
  [U, F],
  [U, U],
];

const results = (action: ConditionalAction, otherwise: boolean) =>
  PAIRS.map(([when, target]) => targetResult(when, target, action, otherwise));

/** Rows as "values → result" strings, e.g. "TRUE,FALSE → PASS". */
const rowsOf = (table: ScenarioTable) =>
  table.rows.map(
    (r) =>
      `${r.values.join(",")} → ${r.result}${r.message ? ` (${r.message})` : ""}`,
  );

describe("targetResult (CR-014 §3.4, ba giá trị như lõi WF-124)", () => {
  it("Cấm: không đạt khi Nếu VÀ tiêu chí", () => {
    expect(results("FORBID", false)).toEqual([
      fail,
      pass,
      unk,
      pass,
      pass,
      pass,
      unk,
      pass,
      unk,
    ]);
  });

  it("Bắt buộc: không đạt khi Nếu VÀ KHÔNG tiêu chí", () => {
    expect(results("REQUIRE", false)).toEqual([
      pass,
      fail,
      unk,
      pass,
      pass,
      pass,
      pass,
      unk,
      unk,
    ]);
  });

  it("Tùy chọn: luôn đạt", () => {
    expect(results("OPTIONAL", false)).toEqual(Array(9).fill(pass));
    expect(results("OPTIONAL", true)).toEqual(Array(9).fill(pass));
  });

  it("Ngược lại: Nếu sai thì hành động đảo lại", () => {
    expect(results("FORBID", true)).toEqual([
      fail,
      pass,
      unk,
      pass,
      fail,
      unk,
      unk,
      unk,
      unk,
    ]);
    expect(results("REQUIRE", true)).toEqual([
      pass,
      fail,
      unk,
      fail,
      pass,
      unk,
      unk,
      unk,
      unk,
    ]);
  });
});

// CR-014 §3.5.
const R1: ConditionalRule = {
  id: "r1",
  name: "R1",
  when: [{ criterion: "sale", holds: true }],
  then: [
    {
      criterion: "giam_sp",
      action: "FORBID",
      message: "Sản phẩm SALE có giảm giá trên sản phẩm",
    },
  ],
  severity: "WARNING",
};
const R2: ConditionalRule = {
  id: "r2",
  name: "R2",
  when: [{ criterion: "sale", holds: true }],
  then: [
    { criterion: "giam_sp", action: "OPTIONAL" },
    {
      criterion: "giam_hd",
      action: "FORBID",
      message: "Đơn có sản phẩm SALE nhưng có giảm giá hóa đơn",
    },
  ],
  severity: "WARNING",
};
const R3: ConditionalRule = {
  id: "r3",
  name: "R3",
  when: [
    { criterion: "sale", holds: false },
    { criterion: "giam_sp", holds: true },
  ],
  then: [
    {
      criterion: "giam_hd",
      action: "FORBID",
      message: "Giảm giá hai lần (sản phẩm và hóa đơn)",
    },
  ],
  severity: "WARNING",
};

describe("scenarioTables (WF-126)", () => {
  it("R1: một bảng, cột điều kiện rồi tiêu chí tiếp theo", () => {
    const [table, ...rest] = scenarioTables(R1);
    expect(rest).toEqual([]);
    expect(table.target).toEqual({ criterion: "giam_sp", action: "FORBID" });
    expect(table.columns).toEqual([
      { criterion: "sale" },
      { criterion: "giam_sp" },
    ]);
    expect(rowsOf(table)).toEqual([
      "TRUE,TRUE → FAIL (Sản phẩm SALE có giảm giá trên sản phẩm)",
      "TRUE,FALSE → PASS",
      "FALSE,TRUE → PASS",
      "FALSE,FALSE → PASS",
    ]);
    expect(table.rows.map((r) => r.when)).toEqual([T, T, F, F]);
  });

  it("R2: mỗi tiêu chí tiếp theo một bảng; Tùy chọn luôn đạt", () => {
    const [optional, forbid] = scenarioTables(R2);
    expect(optional.target).toEqual({
      criterion: "giam_sp",
      action: "OPTIONAL",
    });
    expect(optional.columns).toEqual([
      { criterion: "sale" },
      { criterion: "giam_sp" },
    ]);
    expect(optional.rows.map((r) => r.result)).toEqual([
      pass,
      pass,
      pass,
      pass,
    ]);
    expect(rowsOf(forbid)).toEqual([
      "TRUE,TRUE → FAIL (Đơn có sản phẩm SALE nhưng có giảm giá hóa đơn)",
      "TRUE,FALSE → PASS",
      "FALSE,TRUE → PASS",
      "FALSE,FALSE → PASS",
    ]);
  });

  it("R3: điều kiện “không đúng”; chỉ SALE sai, giảm giá SP đúng, giảm giá HĐ đúng là không đạt", () => {
    const [table] = scenarioTables(R3);
    expect(table.columns.map((c) => c.criterion)).toEqual([
      "sale",
      "giam_sp",
      "giam_hd",
    ]);
    expect(table.rows).toHaveLength(8);
    const failing = table.rows.filter((r) => r.result === fail);
    expect(failing.map((r) => r.values)).toEqual([[F, T, T]]);
    expect(failing[0].message).toBe("Giảm giá hai lần (sản phẩm và hóa đơn)");
    expect(table.rows.filter((r) => r.when === T).map((r) => r.values)).toEqual(
      [
        [F, T, T],
        [F, T, F],
      ],
    );
  });

  it("Ngược lại: Nếu sai dùng câu báo của nhánh ngược lại", () => {
    const rule: ConditionalRule = {
      id: "x",
      name: "X",
      when: [{ criterion: "w", holds: true }],
      then: [
        {
          criterion: "b",
          action: "REQUIRE",
          message: "Thiếu b",
          otherwise_message: "Có b khi không w",
        },
      ],
      otherwise: true,
      severity: "WARNING",
    };
    expect(rowsOf(scenarioTables(rule)[0])).toEqual([
      "TRUE,TRUE → PASS",
      "TRUE,FALSE → FAIL (Thiếu b)",
      "FALSE,TRUE → FAIL (Có b khi không w)",
      "FALSE,FALSE → PASS",
    ]);
  });

  it("Luôn luôn: không điều kiện, chỉ cột tiêu chí tiếp theo", () => {
    const rule: ConditionalRule = {
      id: "y",
      name: "Y",
      when: [],
      then: [{ criterion: "b", action: "FORBID", message: "Có b" }],
      severity: "INFO",
    };
    const [table] = scenarioTables(rule);
    expect(table.columns).toEqual([{ criterion: "b" }]);
    expect(rowsOf(table)).toEqual(["TRUE → FAIL (Có b)", "FALSE → PASS"]);
  });

  it("tiêu chí vừa ở Nếu vừa ở Thì dùng chung một cột; tối đa 16 dòng", () => {
    const rule: ConditionalRule = {
      id: "z",
      name: "Z",
      when: [
        { criterion: "a", holds: true },
        { criterion: "b", holds: true },
        { criterion: "c", holds: true },
      ],
      then: [
        { criterion: "d", action: "FORBID", message: "Có d" },
        { criterion: "a", action: "REQUIRE", message: "Thiếu a" },
      ],
      severity: "INFO",
    };
    const [d, a] = scenarioTables(rule);
    expect(d.rows).toHaveLength(16);
    expect(a.columns.map((c) => c.criterion)).toEqual(["a", "b", "c"]);
    expect(a.rows.map((r) => r.result)).toEqual(Array(8).fill(pass));
  });
});

describe("CR-024: the else branch", () => {
  it("fails only when Nếu is false and the criterion breaks its action", () => {
    expect(elseResult("TRUE", "FALSE", "REQUIRE")).toBe("PASS");
    expect(elseResult("FALSE", "FALSE", "REQUIRE")).toBe("FAIL");
    expect(elseResult("FALSE", "TRUE", "REQUIRE")).toBe("PASS");
    expect(elseResult("FALSE", "TRUE", "FORBID")).toBe("FAIL");
    expect(elseResult("UNKNOWN", "FALSE", "REQUIRE")).toBe("INSUFFICIENT_DATA");
  });
});
