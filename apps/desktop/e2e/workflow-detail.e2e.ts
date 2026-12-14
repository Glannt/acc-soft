import { expect, test, type Page } from "@playwright/test";
import { openWorkflowScreen, startNewWorkflow } from "./open";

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

/** The value next to a label in a Tổng quan list. */
const fact = (page: Page, label: string) =>
  page.getByRole("tabpanel").locator("dt", { hasText: new RegExp(`^${label}$`) }).locator("xpath=following-sibling::dd[1]");

test("Tổng quan: what the workflow is, and its runs as the core counts them", async ({ page }) => {
  await page.getByRole("tab", { name: "Tổng quan" }).click();
  await expect(page.locator(".wf-view-stage")).toHaveCount(0);
  // The sample: one version, so it was made when v1 was saved; one completed run that took no time.
  await expect(fact(page, "Phiên bản mới nhất")).toHaveText(/^v1 · lưu lúc /); // loaded
  const saved = (await fact(page, "Phiên bản mới nhất").textContent())!.replace(/^v1 · lưu lúc /, "");
  await expect(fact(page, "Ngày tạo")).toHaveText(saved);
  await expect(fact(page, "Người tạo")).toHaveText("Người dùng cục bộ");
  await expect(fact(page, "Phiên bản mới nhất")).toHaveText(/^v1 · lưu lúc /);
  await expect(fact(page, "Số phiên bản")).toHaveText("1");
  await expect(fact(page, "Số lần chạy")).toHaveText("1");
  await expect(fact(page, "Hoàn tất")).toHaveText("1 (100%)");
  await expect(fact(page, "Một phần")).toHaveText("0 (0%)");
  await expect(fact(page, "Không lưu được")).toHaveText("0 (0%)");
  await expect(fact(page, "Thời gian chạy trung bình")).toHaveText("0 ms");
  await expect(fact(page, "Lần chạy gần nhất")).toContainText("Hoàn tất");
});

test("Tổng quan of a workflow never run says so, with no made-up numbers", async ({ page }) => {
  await startNewWorkflow(page);
  await page.getByLabel("Tên quy trình mới").fill("Chưa chạy lần nào");
  await page.getByRole("button", { name: "Tạo và mở sơ đồ" }).click();
  await page.getByRole("button", { name: "Lưu", exact: true }).click();
  await page.getByRole("tab", { name: "Tổng quan" }).click();
  await expect(fact(page, "Số lần chạy")).toHaveText("0");
  await expect(fact(page, "Hoàn tất")).toHaveText("0");
  await expect(fact(page, "Thời gian chạy trung bình")).toHaveText("Chưa có");
  await expect(fact(page, "Lần chạy gần nhất")).toHaveText("Chưa chạy");
  await expect(fact(page, "Mô tả")).toHaveText("Chưa có mô tả");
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
  // WF-165: a filter by result, with its counts.
  // Behind the funnel next to the search box.
  await page.getByRole("button", { name: "Bộ lọc", exact: true }).click();
  const filter = page.getByRole("combobox", { name: "Lọc theo kết quả" });
  await filter.click();
  await page.getByRole("listbox").getByRole("option", { name: "Một phần (0)" }).click();
  await expect(page.getByRole("row")).toHaveCount(1); // header only
  await filter.click();
  await page.getByRole("listbox").getByRole("option", { name: "Tất cả (1)" }).click();
  await page.keyboard.press("Escape");
  const row = page.getByRole("row", { name: /03\/12\/2026/ });
  await expect(row.getByText("Bấm chạy")).toBeVisible();
  await row.getByRole("button", { name: /^Mở lần chạy / }).click();

  await expect(page.locator(".wf-run-head-meta")).toContainText("Ngày bán 03/12/2026");
  await page.getByRole("button", { name: "← Sơ đồ" }).click();
  await expect(page.getByRole("tab", { name: "Lịch sử" })).toHaveAttribute("aria-selected", "true");
});

test("⋯ holds edit, rename, copy, new version and archive; Tạo phiên bản mới makes v2", async ({ page }) => {
  await page.getByRole("button", { name: "Thao tác với quy trình" }).click();
  await expect(page.getByRole("menuitem")).toHaveText([
    "Sửa",
    "Đổi tên…",
    "Nhân bản thành quy trình mới…",
    "Tạo phiên bản mới",
    "Lưu trữ",
  ]);
  await page.getByRole("menuitem", { name: "Tạo phiên bản mới" }).click();
  await expect(page.getByText("Đã tạo v2 từ v1. Bấm Sửa để sửa v2.")).toBeVisible();
});
