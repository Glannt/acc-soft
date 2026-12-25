import { describe, expect, it } from "vitest";

import { dayRuns, dayState, daysOf, filesOfDay, pickAlike } from "./folderDays";

const file = (name: string, date: string | null) => ({
  path: `D:/${name}`,
  name,
  date,
  days: date ? ([date, date] as [string, string]) : null,
});

const { days, undated } = daysOf({
  hd: [file("hd 2", "2026-12-02"), file("hd 1", "2026-12-01"), file("hd 3a", "2026-12-03"), file("hd 3b", "2026-12-03")],
  bc: [file("bc 1", "2026-12-01"), file("EndOfDay", null), file("bc 3", "2026-12-03")],
});
const steps = ["hd", "bc"];

describe("CR-042 §4 days of a folder", () => {
  it("matches files by day, in order, and lists names without a day", () => {
    expect(days.map((day) => day.date)).toEqual(["2026-12-01", "2026-12-02", "2026-12-03"]);
    expect(filesOfDay(days[0]!, undefined)).toEqual({ hd: "D:/hd 1", bc: "D:/bc 1" });
    expect(undated).toEqual(["EndOfDay"]);
  });

  it("runs a day missing a file only when ticked", () => {
    expect(dayRuns(days[0]!, steps, undefined)).toBe(true);
    expect(dayRuns(days[0]!, steps, { run: false })).toBe(false);
    expect(dayState(days[1]!, steps, undefined)).toBe("missing");
    expect(dayRuns(days[1]!, steps, undefined)).toBe(false);
    expect(dayRuns(days[1]!, steps, { run: true })).toBe(true);
  });

  it("one pick covers the days with the same kind of name (one folder for both steps)", () => {
    const month = [1, 2].flatMap((d) => [
      file(`HD ${d}.12.2026.xlsx`, `2026-12-0${d}`),
      file(`BC ${d}.12.2026.xls`, `2026-12-0${d}`),
    ]);
    const both = daysOf({ hd: month, bc: month }).days;
    const picked = pickAlike(both, {}, "2026-12-01", "hd", "D:/HD 1.12.2026.xlsx");
    expect(picked["2026-12-02"]?.picked).toEqual({ hd: "D:/HD 2.12.2026.xlsx" });
    // A day the user picked is left as it is.
    const own = { "2026-12-02": { picked: { hd: "D:/BC 2.12.2026.xls" } } };
    expect(pickAlike(both, own, "2026-12-01", "hd", "D:/HD 1.12.2026.xlsx")).not.toHaveProperty("2026-12-02");
  });

  it("never picks between two files of one day", () => {
    expect(dayState(days[2]!, steps, undefined)).toBe("ambiguous");
    expect(dayRuns(days[2]!, steps, { run: true })).toBe(false);
    const choice = { picked: { hd: "D:/hd 3b" } };
    expect(dayRuns(days[2]!, steps, choice)).toBe(true);
    expect(filesOfDay(days[2]!, choice)).toEqual({ hd: "D:/hd 3b", bc: "D:/bc 3" });
  });
});
