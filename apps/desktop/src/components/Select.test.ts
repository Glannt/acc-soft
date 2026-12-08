import { createElement, Fragment } from "react";
import { describe, expect, it } from "vitest";

import { fromItem, optionsFrom, toItem } from "./Select";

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

describe("toItem / fromItem", () => {
  it("carries the empty option through Radix, which forbids the value \"\"", () => {
    expect(toItem("")).not.toBe("");
    expect(fromItem(toItem(""))).toBe("");
    expect(fromItem(toItem("WARNING"))).toBe("WARNING");
  });
});
