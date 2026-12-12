import { describe, expect, it } from "vitest";

import { matchesSearch } from "./search";

describe("matchesSearch", () => {
  it("shows every row when nothing is typed", () => {
    expect(matchesSearch("  ", ["HD1"])).toBe(true);
    expect(matchesSearch("", [])).toBe(true);
  });

  it("finds a part of any text, ignoring case and surrounding spaces", () => {
    expect(matchesSearch(" tiền ", ["Mã hóa đơn", "Tổng Tiền hàng"])).toBe(true);
    expect(matchesSearch("hd300", [null, "HD300381"])).toBe(true);
    expect(matchesSearch("2831", [2831200])).toBe(true);
  });

  it("hides a row none of whose texts match; blanks never match", () => {
    expect(matchesSearch("sale", ["Áo", undefined, null])).toBe(false);
  });
});
