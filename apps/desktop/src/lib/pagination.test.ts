import { describe, expect, it } from "vitest";

import { pageItems } from "./pagination";

describe("pageItems", () => {
  it("shows every page when there are few", () => {
    expect(pageItems(0, 1)).toEqual([0]);
    expect(pageItems(2, 5)).toEqual([0, 1, 2, 3, 4]);
  });

  it("keeps the first, the last and the neighbours of the current page", () => {
    expect(pageItems(0, 10)).toEqual([0, 1, "gap", 9]);
    expect(pageItems(5, 10)).toEqual([0, "gap", 4, 5, 6, "gap", 9]);
    expect(pageItems(9, 10)).toEqual([0, "gap", 8, 9]);
  });

  it("shows a single missing page instead of a gap", () => {
    expect(pageItems(3, 10)).toEqual([0, 1, 2, 3, 4, "gap", 9]);
  });

  it("has nothing for no pages", () => {
    expect(pageItems(0, 0)).toEqual([]);
  });
});
