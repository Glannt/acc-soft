import { expect, test } from "@playwright/test";
import { openWorkflowScreen } from "./open";

// WF-161 (CR-015 §5.4): a workflow page is a header and four tabs. Uses the
// sample workflow with one stored run.

const WORKFLOW = "Đối soát theo đơn (HDCT ↔ BC)";

test.beforeEach(async ({ page }) => {
  await openWorkflowScreen(page, WORKFLOW);
});

test("the header names the workflow, its code and state; Sơ đồ is open first", async ({ page }) => {
  const header = page.getByRole("group", { name: "Quản lý quy trình" });
  await expect(header.getByRole("heading", { name: WORKFLOW, level: 2 })).toBeVisible();
  await expect(header.getByText(/^Mã /)).toBeVisible();
  await expect(header.getByText("Đang dùng")).toBeVisible();
  await expect(page.getByRole("tab")).toHaveText(["Tổng quan", "Sơ đồ", "Phiên bản", "Lịch sử"]);
  await expect(page.getByRole("tab", { name: "Sơ đồ" })).toHaveAttribute("aria-selected", "true");
  await expect(page.locator(".wf-view-stage")).toBeVisible();
});

test("Tổng quan lists the code, newest version and runs", async ({ page }) => {
  await page.getByRole("tab", { name: "Tổng quan" }).click();
  const facts = page.getByRole("tabpanel");
  await expect(facts.getByText("Phiên bản mới nhất")).toBeVisible();
  await expect(facts.getByText(/^v1 · lưu lúc /)).toBeVisible();
  await expect(facts.getByText("Số lần chạy")).toBeVisible();
  await expect(page.locator(".wf-view-stage")).toHaveCount(0);
});

test("Phiên bản lists the versions; Xem opens one on Sơ đồ", async ({ page }) => {
  await page.getByRole("tab", { name: "Phiên bản" }).click();
  const row = page.getByRole("row", { name: /^v1/ });
  await expect(row.getByText("Mới nhất")).toBeVisible();
  await row.getByRole("button", { name: "Xem v1" }).click();
  await expect(page.getByRole("tab", { name: "Sơ đồ" })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByLabel("Phiên bản sơ đồ")).toHaveAttribute("data-value", "1");
});

test("Lịch sử opens a run; coming back lands on Lịch sử again", async ({ page }) => {
  await page.getByRole("tab", { name: "Lịch sử" }).click();
  const row = page.getByRole("row", { name: /03\/12\/2026/ });
  await expect(row.getByText("Bấm chạy")).toBeVisible();
  await row.getByRole("button", { name: /^Mở lần chạy / }).click();

  await expect(page.locator(".wf-run-head-meta")).toContainText("Ngày bán 03/12/2026");
  await page.getByRole("button", { name: "← Quay lại sơ đồ" }).click();
  await expect(page.getByRole("tab", { name: "Lịch sử" })).toHaveAttribute("aria-selected", "true");
});

test("⋯ holds rename, copy, new version and archive; Tạo phiên bản mới opens the editor", async ({ page }) => {
  await page.getByRole("button", { name: "Thao tác với quy trình" }).click();
  await expect(page.getByRole("menuitem")).toHaveText([
    "Đổi tên…",
    "Nhân bản thành quy trình mới…",
    "Tạo phiên bản mới",
    "Lưu trữ",
  ]);
  await page.getByRole("menuitem", { name: "Tạo phiên bản mới" }).click();
  await expect(page.getByRole("heading", { name: /^Phiên bản mới · sao chép từ v1/ })).toBeVisible();
});
