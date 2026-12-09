import { expect, test, type Page } from "@playwright/test";
import { openWorkflowScreen } from "./open";
import { optionTexts } from "./select";

// WF-086 (WF-FR-015) on the browser preview: rename, archive and bring back.

const workflowSelect = (page: Page) => page.getByRole("combobox", { name: "Quy trình" });
const menu = (page: Page) => page.getByRole("button", { name: "Thao tác với quy trình" });

async function createWorkflow(page: Page, name: string) {
  await page.getByRole("button", { name: "Quy trình mới ▾" }).click();
  await page.getByRole("menuitem", { name: /Tạo quy trình mới/ }).click();
  await page.getByLabel("Tên quy trình mới").fill(name);
  await page.getByRole("button", { name: "Tạo và mở sơ đồ" }).click();
  await page.getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(page.getByLabel("Phiên bản sơ đồ")).toHaveAttribute("data-value", "1");
}

const listed = (page: Page) => optionTexts(page, workflowSelect(page));

test.beforeEach(async ({ page }) => {
  await openWorkflowScreen(page);
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
});

test("a workflow is renamed, archived and brought back", async ({ page }) => {
  await createWorkflow(page, "Quản lý");

  await menu(page).click();
  await page.getByRole("menuitem", { name: "Đổi tên…" }).click();
  const name = page.getByLabel("Tên mới của quy trình");
  await expect(name).toHaveValue("Quản lý");
  await expect(page.getByRole("button", { name: "Đổi tên", exact: true })).toBeDisabled();
  await name.fill("Đã đổi tên");
  await page.getByRole("button", { name: "Đổi tên", exact: true }).click();
  await expect(page.getByText("Phiên bản và lần chạy cũ không đổi.")).toBeVisible();
  expect(await listed(page)).toContain("Đã đổi tên");
  await expect(page.getByLabel("Phiên bản sơ đồ")).toHaveAttribute("data-value", "1");

  await menu(page).click();
  await page.getByRole("menuitem", { name: "Lưu trữ" }).click();
  await expect(page.getByText("đã ẩn khỏi danh sách")).toBeVisible();
  expect(await listed(page)).not.toContain("Đã đổi tên");

  const toggle = page.getByLabel("Hiện quy trình đã lưu trữ");
  await toggle.check();
  await expect(workflowSelect(page)).toBeEnabled();
  await workflowSelect(page).click();
  await page.getByRole("listbox").getByRole("option", { name: "Đã đổi tên (đã lưu trữ)" }).click();
  await menu(page).click();
  await page.getByRole("menuitem", { name: "Hiện lại" }).click();
  await expect(page.getByText("đã trở lại danh sách")).toBeVisible();
  expect(await listed(page)).toContain("Đã đổi tên");
  await expect(toggle).toHaveCount(0);
});

test("a rename to a name in use is refused", async ({ page }) => {
  await createWorkflow(page, "Tên A");
  await createWorkflow(page, "Tên B");
  await menu(page).click();
  await page.getByRole("menuitem", { name: "Đổi tên…" }).click();
  await page.getByLabel("Tên mới của quy trình").fill("tên a");
  await page.getByRole("button", { name: "Đổi tên", exact: true }).click();
  await expect(page.getByText("Đã có quy trình mang tên này")).toBeVisible();
});
