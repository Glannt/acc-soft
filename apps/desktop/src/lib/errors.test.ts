import { describe, expect, it } from "vitest";

import { errorCode, errorMessage } from "./errors";

describe("errorMessage", () => {
  it("shows a command error with its stable code for support", () => {
    const error = { code: "DATABASE_BUSY", message: "Cơ sở dữ liệu đang bận. Vui lòng thử lại." };
    expect(errorMessage(error)).toBe("Cơ sở dữ liệu đang bận. Vui lòng thử lại. (mã lỗi DATABASE_BUSY)");
    expect(errorCode(error)).toBe("DATABASE_BUSY");
  });

  it("keeps plain strings and Error objects readable", () => {
    expect(errorMessage("Không thể nhập tệp")).toBe("Không thể nhập tệp");
    expect(errorMessage(new Error("boom"))).toBe("boom");
    expect(errorCode("x")).toBeNull();
  });

  it("falls back to a generic Vietnamese message", () => {
    expect(errorMessage(undefined)).toBe("Đã xảy ra lỗi không xác định.");
    expect(errorMessage({ code: 42 })).toBe("Đã xảy ra lỗi không xác định.");
  });
});
