import { expect, test, type Page } from "@playwright/test";
import { openWorkflowScreen } from "./open";

// WF-107 (CR-009 §3): a run opens on its own page, with a way back and
// without the workflow toolbar. Uses the stored sample run of the preview.

const WORKFLOW = /^Đối soát theo đơn \(HDCT ↔ BC\)/;

async function openRun(page: Page) {
  await page.getByRole("button", { name: /^1\s*Lần chạy/ }).click();
  await page.getByRole("button", { name: /Ngày 03\/12\/2026/ }).click();
  await page.getByRole("button", { name: "Đóng danh sách lần chạy" }).click();
}

test.beforeEach(async ({ page }) => {
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
});

test("a run has its own page: name, version, canvas and tables, no toolbar", async ({ page }) => {
  await openRun(page);

  await expect(page.getByRole("heading", { name: WORKFLOW, level: 2 })).toBeVisible();
  await expect(page.locator(".wf-run-head-meta")).toContainText(/^v\d+ · Ngày bán 03\/12\/2026/);
  await expect(page.getByRole("button", { name: "← Quay lại sơ đồ" })).toBeVisible();
  await expect(page.locator(".wf-view-stage")).toBeVisible();
  await expect(page.getByRole("region", { name: "Bảng kết quả theo đơn" })).toBeVisible();

  for (const name of ["Sửa", "Tạo phiên bản mới"]) {
    await expect(page.getByRole("button", { name, exact: true })).toHaveCount(0);
  }
  await expect(page.getByRole("button", { name: /^Chạy v\d+…$/ })).toHaveCount(0);
  await expect(page.getByRole("combobox", { name: "Phiên bản sơ đồ" })).toHaveCount(0);
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toHaveCount(0);
});

test("← Quay lại sơ đồ goes back to the workflow and version", async ({ page }) => {
  await openRun(page);
  const version = (await page.locator(".wf-run-head-meta").textContent())!.match(/^v(\d+)/)![1];
  await page.getByRole("button", { name: "← Quay lại sơ đồ" }).click();

  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
  await expect(page.getByRole("heading", { name: WORKFLOW, level: 2 })).toBeVisible();
  // WF-161: back on the tab the run was opened from.
  await expect(page.getByRole("tab", { name: "Sơ đồ" })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("combobox", { name: "Phiên bản sơ đồ" })).toHaveAttribute("data-value", version);
  await expect(page.getByRole("region", { name: "Bảng kết quả theo đơn" })).toHaveCount(0);
});

test("Esc closes the run list first, then leaves the run page", async ({ page }) => {
  await page.getByRole("button", { name: /^1\s*Lần chạy/ }).click();
  await page.getByRole("button", { name: /Ngày 03\/12\/2026/ }).click();

  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: "Đóng danh sách lần chạy" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "← Quay lại sơ đồ" })).toBeVisible();

  await page.keyboard.press("Escape");
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
});
