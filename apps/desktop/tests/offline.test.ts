// FOUND-010 — the desktop app must work without Internet (plan.md §9.3:
// "Luồng import, audit, review và export không yêu cầu Internet"; §10:
// "Tauri capabilities chỉ cấp quyền cần thiết").
// Static checks over the shipped configuration and UI sources.

import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

// Lives outside `src/` so the browser-only tsconfig never sees Node APIs.
const root = fileURLToPath(new URL("..", import.meta.url));
const tauriConf = JSON.parse(readFileSync(join(root, "src-tauri/tauri.conf.json"), "utf8"));
const capability = JSON.parse(
  readFileSync(join(root, "src-tauri/capabilities/default.json"), "utf8"),
);

/** URLs that stay on this machine. */
const LOCAL = /^(https?:\/\/(localhost|127\.0\.0\.1|ipc\.localhost|asset\.localhost|tauri\.localhost)(:\d+)?|ws:\/\/localhost(:\d+)?|ipc:|asset:|data:|'self'|'unsafe-inline')/;

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? files(path) : [path];
  });
}

describe("offline desktop app", () => {
  it("only lets the webview connect to the app itself", () => {
    const csp: string = tauriConf.app.security.csp;
    const sources = csp
      .split(";")
      .flatMap((directive) => directive.trim().split(/\s+/).slice(1))
      .filter(Boolean);
    const remote = sources.filter((source) => !LOCAL.test(source));
    expect(remote).toEqual([]);
  });

  it("has no updater or remote frontend", () => {
    expect(tauriConf.plugins?.updater).toBeUndefined();
    expect(tauriConf.bundle?.createUpdaterArtifacts).toBeFalsy();
    expect(tauriConf.build.frontendDist).toBe("../dist");
    expect(tauriConf.build.devUrl).toMatch(/^http:\/\/localhost:\d+$/);
  });

  it("grants only the permissions the UI needs", () => {
    expect(capability.windows).toEqual(["main"]);
    expect(capability.permissions).toEqual(["core:default", "dialog:default"]);
    expect(capability.remote).toBeUndefined();
  });

  it("does not reference any external URL from the UI sources", () => {
    const sources = [join(root, "index.html"), ...files(join(root, "src"))].filter(
      (path: string) => /\.(html|ts|tsx|css)$/.test(path) && !path.endsWith(".test.ts"),
    );
    const offenders = sources.flatMap((path) =>
      (readFileSync(path, "utf8").match(/https?:\/\/[^\s"'`)]+/g) ?? [])
        .filter((url) => !LOCAL.test(url))
        .map((url) => `${path.slice(root.length)}: ${url}`),
    );
    expect(offenders).toEqual([]);
  });
});
