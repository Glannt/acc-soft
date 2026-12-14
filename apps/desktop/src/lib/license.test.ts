import { describe, expect, it } from "vitest";

import type { LicenseView } from "../types";
import { PERM_LABELS, can, loginErrorText, readOnlyText } from "./license";

const full: LicenseView = {
  signedIn: true,
  accountId: "a",
  displayName: "An",
  perms: ["workflow.view", "run.view", "license.view"],
  expiresAt: "2026-12-21T00:00:00Z",
  mode: "FULL",
  reason: null,
};

describe("can", () => {
  it("is false when signed out or unknown", () => {
    expect(can(null, "run.view")).toBe(false);
    expect(can({ ...full, signedIn: false, perms: [], mode: null }, "run.view")).toBe(false);
  });

  it("follows the permission list in full mode", () => {
    expect(can(full, "workflow.view")).toBe(true);
    expect(can(full, "workflow.edit")).toBe(false);
  });

  it("keeps only run.view and license.view in read-only mode", () => {
    const view = { ...full, mode: "READ_ONLY" as const, reason: "EXPIRED" as const };
    expect(can(view, "workflow.view")).toBe(false);
    expect(can(view, "run.view")).toBe(true);
  });
});

describe("texts", () => {
  it("labels all nine permissions", () => {
    expect(Object.keys(PERM_LABELS)).toHaveLength(9);
  });

  it("explains each read-only reason without blame", () => {
    expect(readOnlyText("EXPIRED")).toContain("hết hạn");
    expect(readOnlyText("BLOCKED")).toContain("bị chặn");
    expect(readOnlyText("CLOCK_ROLLBACK")).toContain("đồng hồ");
  });

  it("maps sign-in error codes to neutral messages", () => {
    expect(loginErrorText({ code: "LOGIN_FAILED", message: "x" })).toContain("không đúng");
    expect(loginErrorText({ code: "NETWORK_UNAVAILABLE", message: "x" })).toContain("mạng");
    expect(loginErrorText(new Error("boom"))).toBe("boom");
  });
});
