import { defineConfig } from "@playwright/test";

// UI checks on the browser preview (mock data, no SQLite), CR-007.
// Uses the installed Chrome: no browser download.
export default defineConfig({
  testDir: "e2e",
  testMatch: "*.e2e.ts",
  fullyParallel: false,
  workers: 1,
  reporter: [["list"]],
  use: {
    baseURL: "http://localhost:1440",
    channel: "chrome",
    viewport: { width: 1280, height: 800 },
    locale: "vi-VN",
  },
  webServer: {
    command: "npx vite --port 1440 --strictPort",
    url: "http://localhost:1440",
    reuseExistingServer: true,
    timeout: 60_000,
  },
});
