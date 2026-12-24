import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { LicenseView } from "../types";
import { PERM_LABELS, can, canAsOwner, creatorLabel, licenseErrorText, pollLicense, readOnlyText } from "./license";

const full: LicenseView = {
  signedIn: true,
  accountId: "a",
  displayName: "An",
  perms: ["workflow.view", "run.view", "license.view"],
  expiresAt: "2026-12-21T00:00:00Z",
  mode: "FULL",
  reason: null,
};

describe("canAsOwner", () => {
  const runner: LicenseView = { ...full, perms: ["workflow.view", "workflow.run"] };

  it("lets workflow.run change what the account made, nothing more", () => {
    expect(can(runner, "workflow.edit")).toBe(false);
    expect(canAsOwner(runner, "workflow.edit")).toBe(true);
    expect(canAsOwner(runner, "config.criteria.edit")).toBe(true);
    expect(canAsOwner(runner, "settings.edit")).toBe(false);
  });

  it("stays closed without workflow.run and in read-only mode", () => {
    expect(canAsOwner(full, "workflow.edit")).toBe(false);
    expect(canAsOwner({ ...runner, mode: "READ_ONLY", reason: "EXPIRED" }, "workflow.edit")).toBe(false);
  });
});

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

  it("has copy for state errors", () => {
    expect(licenseErrorText({ code: "LICENSE_STATE_UNAVAILABLE", message: "x" })).toContain("trạng thái giấy phép");
    expect(licenseErrorText({ code: "PERMISSION_DENIED", message: "x" })).toContain("không có quyền");
    expect(licenseErrorText({ code: "LICENSE_REQUIRED", message: "x" })).toContain("PortableSoftwareHub");
  });
});

describe("pollLicense", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("reads every 60 s and on focus, never overlapping", async () => {
    let release: () => void = () => undefined;
    const read = vi.fn(() => new Promise<void>((resolve) => (release = resolve)));
    const target = new EventTarget();
    const stop = pollLicense(read, target);

    await vi.advanceTimersByTimeAsync(59_000);
    expect(read).toHaveBeenCalledTimes(0);
    await vi.advanceTimersByTimeAsync(1_000);
    expect(read).toHaveBeenCalledTimes(1);

    // Still in flight: the next tick and a focus are skipped.
    await vi.advanceTimersByTimeAsync(60_000);
    target.dispatchEvent(new Event("focus"));
    expect(read).toHaveBeenCalledTimes(1);

    release();
    await vi.advanceTimersByTimeAsync(0);
    target.dispatchEvent(new Event("focus"));
    expect(read).toHaveBeenCalledTimes(2);

    stop();
    release();
    await vi.advanceTimersByTimeAsync(120_000);
    target.dispatchEvent(new Event("focus"));
    expect(read).toHaveBeenCalledTimes(2);
  });
});

describe("creatorLabel", () => {
  const view: LicenseView = {
    signedIn: true,
    accountId: "ketoan01",
    displayName: "Kế toán 1",
    perms: [],
    expiresAt: null,
    mode: "FULL",
    reason: null,
  };

  it("names the signed-in account, keeps other ids, marks local and unknown", () => {
    expect(creatorLabel("ketoan01", view)).toBe("Kế toán 1 (ketoan01)");
    expect(creatorLabel("ketoan02", view)).toBe("ketoan02");
    expect(creatorLabel("LOCAL_USER", view)).toBe("Người dùng cục bộ");
    expect(creatorLabel(null, view)).toBe("—");
  });
});
