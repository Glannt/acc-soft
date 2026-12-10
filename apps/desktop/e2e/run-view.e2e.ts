import { expect, test, type Page } from "@playwright/test";
import { openWorkflowScreen } from "./open";

// WF-107 (CR-009 §3), WF-134 (CR-015 §3.2): a run opens on its own page, with
// a way back and without the workflow toolbar. Uses the stored sample run.

const WORKFLOW = /^Đối soát theo đơn \(HDCT ↔ BC\)/;
const RUNS = /^1\s*Lần chạy/;

async function openRun(page: Page) {
  await page.getByRole("button", { name: RUNS }).click();
  await page.getByRole("button", { name: /Ngày 03\/12\/2026/ }).click();
}

// CR-022: the run is shown on its diagram; steps are picked on the canvas.
const stage = (page: Page) => page.locator(".wf-run-stage");

test.beforeEach(async ({ page }) => {
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
});

test("a run has its own page: name, version, steps and tables, no toolbar", async ({ page }) => {
  await openRun(page);

  await expect(page.getByRole("heading", { name: WORKFLOW, level: 2 })).toBeVisible();
  await expect(page.locator(".wf-run-head-meta")).toContainText(/^v\d+ · Ngày bán 03\/12\/2026/);
  await expect(page.getByRole("button", { name: "← Sơ đồ" })).toBeVisible();
  // CR-022: the diagram on the left with each step's result, the results on the right.
  await expect(stage(page).locator(".wf-node").first()).toBeVisible();
  await expect(page.getByRole("separator", { name: "Kéo để đổi độ rộng hai khung" })).toBeVisible();
  await expect(page.getByRole("region", { name: "Bảng kết quả theo đơn" })).toBeVisible();
  // A result table shows one page; its page size is picked under it (5–100).
  const results = page.getByRole("region", { name: "Bảng kết quả theo đơn" });
  await expect(results.getByRole("combobox", { name: "Số dòng mỗi trang" }).first()).toHaveText(/10/);
  await expect(page.getByRole("button", { name: "Chạy lại" })).toBeVisible();

  for (const name of ["Sửa", "Tạo phiên bản mới"]) {
    await expect(page.getByRole("button", { name, exact: true })).toHaveCount(0);
  }
  await expect(page.getByRole("button", { name: /^Chạy v\d+…$/ })).toHaveCount(0);
  await expect(page.getByRole("combobox", { name: "Phiên bản sơ đồ" })).toHaveCount(0);
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toHaveCount(0);
});

test("← Sơ đồ goes back to the workflow and version", async ({ page }) => {
  await openRun(page);
  const version = (await page.locator(".wf-run-head-meta").textContent())!.match(/^v(\d+)/)![1];
  await page.getByRole("button", { name: "← Sơ đồ" }).click();

  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
  await expect(page.getByRole("heading", { name: WORKFLOW, level: 2 })).toBeVisible();
  // WF-161: back on the tab the run was opened from.
  await expect(page.getByRole("tab", { name: "Sơ đồ" })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("combobox", { name: "Phiên bản sơ đồ" })).toHaveAttribute("data-value", version);
  await expect(page.getByRole("region", { name: "Bảng kết quả theo đơn" })).toHaveCount(0);
});

test("Esc closes the run list; on the run page it lets go of the step, then leaves", async ({ page }) => {
  await page.getByRole("button", { name: RUNS }).click();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: "Đóng danh sách lần chạy" })).toHaveCount(0);
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();

  await openRun(page);
  await stage(page).locator(".wf-node").first().click();
  await expect(page.locator(".wf-run-step-detail #wf-node-title")).toBeVisible();
  // CR-022: full screen first; Esc leaves it, then lets go of the step.
  await page.getByRole("button", { name: "Phóng to toàn màn hình" }).click();
  await expect(page.locator(".wf-run-body")).toHaveClass(/is-fullscreen/);
  await page.keyboard.press("Escape");
  await expect(page.locator(".wf-run-body")).not.toHaveClass(/is-fullscreen/);
  await page.keyboard.press("Escape");
  await expect(page.locator(".wf-run-step-detail")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "← Sơ đồ" })).toBeVisible();

  await page.keyboard.press("Escape");
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
});

test("the run list sits in the top right corner of the canvas, 1rem in", async ({ page }) => {
  await expect(page.locator(".wf-view-stage .wf-svg")).toBeVisible();
  // The canvas settles once the diagram is drawn; measure after that.
  await expect
    .poll(async () => {
      const stage = (await page.locator(".wf-view-stage").boundingBox())!;
      const badge = (await page.getByRole("button", { name: RUNS }).boundingBox())!;
      return [Math.round(stage.x + stage.width - (badge.x + badge.width)), Math.round(badge.y - stage.y)];
    })
    .toEqual([16, 16]);
});
