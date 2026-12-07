import { createElement, Fragment } from "react";
import { describe, expect, it } from "vitest";

import { movesTrigger, optionsFrom } from "./Select";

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

describe("movesTrigger", () => {
  // Stand-ins for DOM nodes: `contains` is all the check reads.
  const node = (children: object[] = []) => ({ contains: (other: object) => other === node || children.includes(other) });
  const trigger = {} as Node;
  it("closes the list only for a scroll of something around the trigger", () => {
    const modal = node([trigger]);
    const input = node();
    expect(movesTrigger(modal as unknown as EventTarget, trigger)).toBe(true);
    // A text field scrolling its own text back on blur leaves the list open.
    expect(movesTrigger(input as unknown as EventTarget, trigger)).toBe(false);
    expect(movesTrigger(null, trigger)).toBe(false);
    expect(movesTrigger(modal as unknown as EventTarget, null)).toBe(false);
  });
});
