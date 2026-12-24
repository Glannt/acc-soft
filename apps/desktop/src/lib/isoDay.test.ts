import { expect, it } from "vitest";

import { fromIsoDay, toIsoDay } from "./isoDay";

it("keeps the day both ways, at month and year ends too", () => {
  for (const day of ["2026-12-03", "2026-12-31", "2027-01-01", "2028-02-29"]) {
    expect(toIsoDay(fromIsoDay(day))).toBe(day);
  }
});
