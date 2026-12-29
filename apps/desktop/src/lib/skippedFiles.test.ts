import { describe, expect, it } from "vitest";

import type { ScannedFile, SkippedFile } from "../types";
import { daysOf } from "./folderDays";
import { leftOutOfDay, leftOutOfRange, skippedText, pickedFiles } from "./skippedFiles";

const file = (name: string, first: string | null, last = first): ScannedFile => ({
  path: `C:/x/${name}`,
  name,
  date: first === last ? first : null,
  days: first && last ? [first, last] : null,
});

const files = [
  file("HD 1.xlsx", "2026-12-01"),
  file("HD 2.xlsx", "2026-12-02"),
  file("HD 9.xlsx", "2026-12-09"),
  file("TH 2.xlsx", "2026-12-02"),
  file("HD.xlsx", null),
];

const listed = (out: ReturnType<typeof leftOutOfRange>) => out?.files.map((f) => [f.path.slice(5), f.reason]);

describe("files left out of a run (CR-046 §3.1)", () => {
  it("lists what a range leaves out, also files named for days outside it", () => {
    const choice = { from: "2026-12-01", to: "2026-12-02", name: "HD", off: ["C:/x/HD 2.xlsx"] };
    const out = leftOutOfRange(files, choice);
    expect(out).toMatchObject({ from: "2026-12-01", to: "2026-12-02" });
    expect(listed(out)).toEqual([
      ["HD 2.xlsx", "UNTICKED"],
      ["TH 2.xlsx", "NAME_FILTER"],
      ["HD.xlsx", "NO_DAY_IN_NAME"],
      ["HD 9.xlsx", "OTHER_DAY"],
    ]);
    expect(listed(leftOutOfRange(files.slice(0, 2)))).toEqual([]);
    expect(leftOutOfRange([])).toBeNull();
  });

  it("lists the other files of a day and those without a day", () => {
    const { days } = daysOf({ hd: files });
    const second = days.find((day) => day.date === "2026-12-02")!;
    const out = leftOutOfDay(files, second, "hd", { picked: { hd: "C:/x/HD 2.xlsx" } });
    expect(listed(out)).toEqual([
      ["TH 2.xlsx", "OTHER_PICKED"],
      ["HD.xlsx", "NO_DAY_IN_NAME"],
      ["HD 1.xlsx", "OTHER_DAY"],
      ["HD 9.xlsx", "OTHER_DAY"],
    ]);
    expect(listed(leftOutOfDay(files.slice(0, 1), days[0]!, "hd", undefined))).toEqual([]);
  });

  it("says why the run is not complete, and only names the rest", () => {
    const skipped = (over: Partial<SkippedFile>): SkippedFile => ({ fileName: "a.xlsx", reason: "UNTICKED", days: ["2026-12-02"], affects: true, ...over });
    const { gaps, named } = skippedText([
      skipped({}),
      skipped({ fileName: "b.xlsx", reason: "BROKEN", days: null }),
      skipped({ fileName: "c.xlsx", days: null }),
      skipped({ fileName: "d.xlsx", reason: "NAME_FILTER", days: null, affects: false }),
    ]);
    expect(gaps).toEqual([
      "a.xlsx có dòng của ngày 02/12/2026 nhưng không đọc (bỏ chọn).",
      "Không đọc được b.xlsx. Chưa biết tệp này có ngày nào.",
      "c.xlsx có dòng không rõ ngày nhưng không đọc (bỏ chọn).",
    ]);
    expect(named).toEqual(["d.xlsx (tên không chứa chữ đã nhập)"]);
  });
});

it("a file a check could not read is told as such, not as unticked", () => {
  const file = (name: string) => ({ path: name, name, date: null, days: null });
  const { read, leftOut } = pickedFiles([file("a"), file("b"), file("c")], { off: ["b", "c"], broken: ["c"] });
  expect(read.map((f) => f.name)).toEqual(["a"]);
  expect(leftOut.files).toEqual([{ path: "b", reason: "UNTICKED" }, { path: "c", reason: "BROKEN" }]);
});
