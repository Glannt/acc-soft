import { describe, expect, it } from "vitest";
import { fitZoom, svgSize, zoomStep } from "./zoom";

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
    expect(zoomStep(0.25, -1)).toBeNull();
    expect(zoomStep(0.66, -1)).toBe(0.5);
  });
});

describe("svgSize", () => {
  it("scales the content, or fills the frame when fitted", () => {
    expect(svgSize(1.5, 200, 100)).toEqual({ width: 300, height: 150 });
    expect(svgSize("fit", 200, 100)).toEqual({ width: "100%", height: "100%" });
  });
});

describe("fitZoom", () => {
  it("shrinks large content to the frame, rounded down", () => {
    expect(fitZoom(2000, 500, 1000, 800)).toBe(0.5);
    expect(fitZoom(1500, 400, 1000, 800)).toBe(0.66);
  });

  it("never blows up small content", () => {
    expect(fitZoom(300, 200, 1000, 800)).toBe(1);
  });

  it("stops at the smallest scale and copes with an unmeasured frame", () => {
    expect(fitZoom(10000, 500, 1000, 800)).toBe(0.25);
    expect(fitZoom(1000, 500, 0, 0)).toBe(1);
  });
});
