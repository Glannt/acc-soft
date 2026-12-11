import { createElement, Fragment } from "react";
import { describe, expect, it } from "vitest";

import { filterOptions, nextEnabled, optionsFrom } from "./Select";

describe("optionsFrom", () => {
  it("reads options through fragments, arrays and conditionals", () => {
    const children = [
      createElement("option", { key: "e", value: "" }, "Chọn cột"),
      false,
      createElement(
        Fragment,
        { key: "f" },
        ["a", "b"].map((v) => createElement("option", { key: v, value: v }, "Cột ", v.toUpperCase())),
      ),
      createElement("option", { key: "n", value: 3, disabled: true }, "Ba"),
    ];
    expect(optionsFrom(children)).toEqual([
      { value: "", label: "Chọn cột", disabled: false },
      { value: "a", label: "Cột A", disabled: false },
      { value: "b", label: "Cột B", disabled: false },
      { value: "3", label: "Ba", disabled: true },
    ]);
  });
});

describe("filterOptions", () => {
  const options = ["Hóa đơn", "Trả hàng", "Đơn đặt hàng", "Mã HĐ"].map((label) => ({ value: label, label, disabled: false }));
  it("ignores Vietnamese marks and case, and needs every word", () => {
    expect(filterOptions(options, "hoa don").map((o) => o.label)).toEqual(["Hóa đơn"]);
    expect(filterOptions(options, "don").map((o) => o.label)).toEqual(["Hóa đơn", "Đơn đặt hàng"]);
    expect(filterOptions(options, "ma hd").map((o) => o.label)).toEqual(["Mã HĐ"]);
    expect(filterOptions(options, "  ")).toHaveLength(4);
    expect(filterOptions(options, "xyz")).toEqual([]);
  });
});

describe("nextEnabled", () => {
  const opts = [false, true, false].map((disabled, i) => ({ value: String(i), label: String(i), disabled }));
  it("skips disabled options and stops at the ends", () => {
    expect(nextEnabled(opts, 1, 1)).toBe(2);
    expect(nextEnabled(opts, 1, -1)).toBe(0);
    expect(nextEnabled(opts, 3, 1)).toBe(-1);
    expect(nextEnabled(opts, -1, -1)).toBe(-1);
  });
});
