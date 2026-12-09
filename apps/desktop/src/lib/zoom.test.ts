import { describe, expect, it } from "vitest";
import { svgSize, zoomStep } from "./zoom";

describe("zoomStep", () => {
  it("moves one step in or out", () => {
    expect(zoomStep(1, 1)).toBe(1.25);
    expect(zoomStep(1, -1)).toBe(0.75);
  });

  it("counts from 100 % when fitted", () => {
    expect(zoomStep("fit", 1)).toBe(1.25);
    expect(zoomStep("fit", -1)).toBe(0.75);
  });

  it("stops at both ends", () => {
    expect(zoomStep(2, 1)).toBeNull();
    expect(zoomStep(0.5, -1)).toBeNull();
  });
});

describe("svgSize", () => {
  it("scales the content, or fills the frame when fitted", () => {
    expect(svgSize(1.5, 200, 100)).toEqual({ width: 300, height: 150 });
    expect(svgSize("fit", 200, 100)).toEqual({ width: "100%", height: "100%" });
  });
});
