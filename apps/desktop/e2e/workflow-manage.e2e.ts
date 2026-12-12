import { expect, test, type Page } from "@playwright/test";
import { openWorkflowScreen, startNewWorkflow } from "./open";

// WF-086 (WF-FR-015) on the browser preview: rename, archive and bring back.
// WF-161: the workflow is changed on its page; the list shows the result.

const menu = (page: Page) => page.getByRole("button", { name: "Thao tác với quy trình" });

async function createWorkflow(page: Page, name: string) {
  await startNewWorkflow(page);
  await page.getByLabel("Tên quy trình mới").fill(name);
  await page.getByRole("button", { name: "Tạo và mở sơ đồ" }).click();
  await page.getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(page.getByLabel("Phiên bản sơ đồ")).toHaveAttribute("data-value", "1");
}

const heading = (page: Page, name: string) => page.getByRole("heading", { name, level: 2 });
const card = (page: Page, name: string) => page.getByRole("listitem", { name, exact: true });
const toList = (page: Page) => page.getByRole("button", { name: "Về danh sách quy trình" }).click();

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
  await expect(heading(page, "Đã đổi tên")).toBeVisible();
  await expect(page.getByLabel("Phiên bản sơ đồ")).toHaveAttribute("data-value", "1");

  await menu(page).click();
  await page.getByRole("menuitem", { name: "Lưu trữ" }).click();
  await expect(page.getByText("đã ẩn khỏi danh sách")).toBeVisible();
  await expect(page.getByRole("group", { name: "Quản lý quy trình" }).getByText("Đã lưu trữ")).toBeVisible();
  await toList(page);
  await expect(card(page, "Đã đổi tên")).toHaveCount(0);

  const toggle = page.getByLabel("Hiện quy trình đã lưu trữ");
  await toggle.check();
  await card(page, "Đã đổi tên").getByRole("button").click();
  await menu(page).click();
  await page.getByRole("menuitem", { name: "Hiện lại" }).click();
  await expect(page.getByText("đã trở lại danh sách")).toBeVisible();
  await toList(page);
  await expect(card(page, "Đã đổi tên")).toBeVisible();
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
