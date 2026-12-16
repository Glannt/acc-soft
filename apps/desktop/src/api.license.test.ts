import { beforeEach, describe, expect, it, vi } from "vitest";

const rawInvoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: rawInvoke }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

const denied = { code: "LICENSE_REQUIRED", message: "x" };

describe("license denial event", () => {
  let hits: number;

  beforeEach(() => {
    vi.resetModules();
    rawInvoke.mockReset();
    hits = 0;
    const target = new EventTarget();
    vi.stubGlobal("window", Object.assign(target, { __TAURI_INTERNALS__: {} }));
    window.addEventListener("acc-soft:license-denied", () => (hits += 1));
  });

  it("fires once when a command fails with LICENSE_REQUIRED", async () => {
    const api = await import("./api");
    rawInvoke.mockRejectedValueOnce(denied);
    await expect(api.listWorkflows()).rejects.toBe(denied);
    expect(hits).toBe(1);
  });

  it("does not fire when license_status itself fails", async () => {
    const api = await import("./api");
    rawInvoke.mockRejectedValueOnce(denied);
    await expect(api.licenseStatus()).rejects.toBe(denied);
    expect(hits).toBe(0);
  });
});
