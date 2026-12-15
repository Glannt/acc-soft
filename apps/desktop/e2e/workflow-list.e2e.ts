import { expect, test, type Page } from "@playwright/test";

// WF-166 (CR-015 §5.3, §5.4): the app opens on the workflow list; a card
// opens its workflow (chủ dự án 09/12/2026: no Mở / Chạy buttons on cards).

const nav = (page: Page) => page.getByRole("navigation", { name: "Điều hướng chính" });

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Quy trình", exact: true })).toBeVisible();
});

test("the list shows each workflow as a card with its version and latest run", async ({ page }) => {
  const card = page.getByRole("listitem", { name: "Đối soát theo đơn (HDCT ↔ BC)" });
  await expect(card).toBeVisible();
  await expect(card.getByText("Phiên bản mới nhất")).toBeVisible();
  await expect(card.getByText(/^v\d+$/)).toBeVisible();
  await expect(card.getByText("Lần chạy gần nhất")).toBeVisible();
  await expect(card.getByRole("button")).toHaveCount(1);
  await expect(nav(page).getByRole("button", { name: "Quy trình" })).toHaveAttribute("aria-current", "page");
});

test("search keeps the cards whose name or code matches, accents ignored", async ({ page }) => {
  const search = page.getByRole("searchbox", { name: "Tìm quy trình" });
  await search.fill("theo don");
  await expect(page.getByRole("listitem", { name: "Đối soát theo đơn (HDCT ↔ BC)" })).toBeVisible();
  await expect(page.getByRole("listitem", { name: "Đối soát ngày từ dữ liệu đã nhập" })).toHaveCount(0);
  await search.fill("không có quy trình này");
  await expect(page.getByText("Không có quy trình nào khớp")).toBeVisible();
});

test("a card opens its workflow without the side bar; the back button comes back to the list", async ({ page }) => {
  await page.getByRole("listitem", { name: "Đối soát theo đơn (HDCT ↔ BC)" }).getByRole("button").click();
  await expect(page.getByRole("heading", { name: "Đối soát theo đơn (HDCT ↔ BC)", level: 2 })).toBeVisible();
  await page.getByRole("button", { name: "Về danh sách quy trình" }).click();
  await expect(page.getByRole("searchbox", { name: "Tìm quy trình" })).toBeVisible();

  // The page of a workflow hides the side bar; its bar keeps the account menu.
  await page.getByRole("main").getByRole("listitem").first().getByRole("button").click();
  await expect(page.locator('[data-slot="app-rail"]')).toHaveCount(0);
  await page.getByRole("group", { name: "Quản lý quy trình" }).getByRole("button", { name: /Người dùng cục bộ/ }).click();
  await expect(page.getByRole("menuitem", { name: "Giấy phép" })).toBeVisible();
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Về danh sách quy trình" }).click();
  await expect(nav(page).getByRole("button", { name: "Quy trình" })).toBeVisible();
});

test("Quy trình mới opens on the name; the saved workflow is a new card, not run yet", async ({ page }) => {
  await page.getByRole("button", { name: "Quy trình mới", exact: true }).click();
  await page.getByLabel("Tên quy trình mới").fill("Đối soát thẻ");
  await page.getByRole("button", { name: "Tạo và mở sơ đồ" }).click();
  await page.getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();

  await page.getByRole("button", { name: "Về danh sách quy trình" }).click();
  const card = page.getByRole("listitem", { name: "Đối soát thẻ" });
  await expect(card.getByText("v1", { exact: true })).toBeVisible();
  await expect(card.getByText("Chưa chạy")).toBeVisible();
});

test("the side bar is a rail of icons; the full bar slides in as a sheet and closes on Esc", async ({ page }) => {
  const rail = page.locator('[data-slot="app-rail"]');
  expect((await rail.boundingBox())!.width).toBeLessThan(80);
  await expect(nav(page).getByRole("button", { name: "Quy trình" })).toHaveAttribute("aria-current", "page");

  await page.getByRole("button", { name: "Mở thanh bên" }).click();
  const sheet = page.getByRole("dialog", { name: "Thanh bên" });
  await expect(sheet).toBeVisible();
  await expect(sheet.getByText("Rà soát hóa đơn")).toBeVisible();
  await expect(sheet.getByRole("button", { name: "Quy trình" })).toHaveAttribute("aria-current", "page");
  await page.keyboard.press("Escape");
  await expect(sheet).toBeHidden();

  // Picking an item closes the sheet.
  await page.getByRole("button", { name: "Mở thanh bên" }).click();
  await sheet.getByRole("button", { name: "Cài đặt" }).click();
  await expect(sheet).toBeHidden();
  await expect(page.getByRole("dialog")).toBeVisible();
});

test("the sheet slides in, also when Windows turns animation effects off", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.getByRole("button", { name: "Mở thanh bên" }).click();
  await expect(page.locator('[data-slot="sheet-content"]')).toHaveCSS("animation-duration", "0.3s");
  await page.getByRole("button", { name: "Thu gọn thanh bên" }).click();
  await expect(page.getByRole("dialog", { name: "Thanh bên" })).toBeHidden();
});
