import { describe, expect, it } from "vitest";

import type { ScannedFile } from "../types";
import { filesInRange } from "./mergedDays";

const file = (name: string, first?: string, last = first): ScannedFile => ({
  path: `D:/${name}`,
  name,
  date: first && first === last ? first : null,
  days: first && last ? [first, last] : null,
});
const names = (files: ScannedFile[]) => files.map((f) => f.name);

const folder = [
  file("hd 5", "2026-12-05"),
  file("hd 1-3", "2026-12-01", "2026-12-03"),
  file("la"),
  file("hd 28.11", "2026-11-28"),
];

describe("CR-044 §3 a folder read as one table", () => {
  it("takes every dated file in order when no range is picked, and names the gaps", () => {
    const all = filesInRange(folder);
    expect([all.from, all.to]).toEqual(["2026-11-28", "2026-12-05"]);
    expect(names(all.read)).toEqual(["hd 28.11", "hd 1-3", "hd 5"]);
    expect(all.missing).toEqual(["2026-11-29", "2026-11-30", "2026-12-04"]);
    expect(names(all.undated)).toEqual(["la"]);
    expect(all.overlaps).toEqual([]);
  });

  it("takes a file with one day in the range and says it holds others", () => {
    const some = filesInRange(folder, { from: "2026-12-03", to: "2026-12-06" });
    expect(names(some.read)).toEqual(["hd 1-3", "hd 5"]);
    expect(names(some.beyond)).toEqual(["hd 1-3"]);
    expect(some.missing).toEqual(["2026-12-04", "2026-12-06"]);
  });

  it("reads nothing for a range that ends before it starts", () => {
    expect(filesInRange(folder, { from: "2026-12-03", to: "2026-12-01" }).read).toEqual([]);
  });

  it("names two files that share a day, also inside a longer one", () => {
    const files = [file("a", "2026-12-01", "2026-12-05"), file("b", "2026-12-02"), file("c", "2026-12-04")];
    const { overlaps, missing } = filesInRange(files);
    expect(overlaps.map((pair) => names(pair))).toEqual([["a", "b"], ["a", "c"]]);
    expect(missing).toEqual([]);
  });

  it("leaves out unticked files and other kinds of name", () => {
    const mixed = [file("HD 1", "2026-12-01"), file("BC 1", "2026-12-01"), file("HD 2", "2026-12-02")];
    expect(names(filesInRange(mixed, { name: "hd" }).read)).toEqual(["HD 1", "HD 2"]);
    const off = filesInRange(mixed, { name: "hd", off: ["D:/HD 2"] });
    expect(names(off.listed)).toEqual(["HD 1", "HD 2"]);
    expect(names(off.read)).toEqual(["HD 1"]);
    expect(off.missing).toEqual(["2026-12-02"]);
  });

  it("reads nothing from an empty or backwards range", () => {
    expect(filesInRange([])).toMatchObject({ from: null, to: null, read: [], missing: [] });
    expect(filesInRange(folder, { from: "2026-12-05", to: "2026-12-01" }).missing).toEqual([]);
  });
});
