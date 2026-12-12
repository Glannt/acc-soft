import { describe, expect, it } from "vitest";
import { rowsText } from "./TableIssues";

describe("rowsText", () => {
  it("lists up to ten rows and marks the rest", () => {
    expect(rowsText([])).toBe("");
    expect(rowsText([12, 91])).toBe(" (dòng 12, 91)");
    expect(rowsText(Array.from({ length: 12 }, (_, i) => i + 1))).toBe(" (dòng 1, 2, 3, 4, 5, 6, 7, 8, 9, 10…)");
  });
});
