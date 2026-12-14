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

test("a card opens its workflow; the back button and the bar come back to the list", async ({ page }) => {
  await page.getByRole("listitem", { name: "Đối soát theo đơn (HDCT ↔ BC)" }).getByRole("button").click();
  await expect(page.getByRole("heading", { name: "Đối soát theo đơn (HDCT ↔ BC)", level: 2 })).toBeVisible();
  await page.getByRole("button", { name: "Về danh sách quy trình" }).click();
  await expect(page.getByRole("searchbox", { name: "Tìm quy trình" })).toBeVisible();

  await page.getByRole("main").getByRole("listitem").first().getByRole("button").click();
  await nav(page).getByRole("button", { name: "Quy trình" }).click();
  await expect(page.getByRole("searchbox", { name: "Tìm quy trình" })).toBeVisible();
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

test("the side bar folds to icons, stays folded after a reload, and opens again", async ({ page }) => {
  const bar = page.locator('[data-slot="sidebar"]');
  const panel = page.locator('[data-slot="sidebar-container"]');
  const before = (await panel.boundingBox())!.width;
  await page.getByRole("button", { name: "Thu gọn thanh bên" }).click();
  await expect(bar).toHaveAttribute("data-state", "collapsed");
  await expect.poll(async () => (await panel.boundingBox())!.width).toBeLessThan(before / 2);
  // Folded, the links keep their names for screen readers and tooltips.
  await expect(nav(page).getByRole("button", { name: "Quy trình" })).toBeVisible();

  await page.reload();
  await expect(bar).toHaveAttribute("data-state", "collapsed");
  await page.getByRole("button", { name: "Mở rộng thanh bên" }).click();
  await expect(bar).toHaveAttribute("data-state", "expanded");
});



test("the side bar slides open and shut, also when Windows turns animation effects off", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  const panel = page.locator('[data-slot="sidebar-container"]');
  await expect(panel).toHaveCSS("transition-duration", "0.2s");
  const full = (await panel.boundingBox())!.width;
  await page.getByRole("button", { name: "Thu gọn thanh bên" }).click();
  // Part way: narrower than open, wider than folded.
  await page.waitForTimeout(80);
  const mid = (await panel.boundingBox())!.width;
  expect(mid).toBeLessThan(full);
  expect(mid).toBeGreaterThan(60);
  await expect.poll(async () => (await panel.boundingBox())!.width).toBeLessThan(60);
  await page.getByRole("button", { name: "Mở rộng thanh bên" }).click();
});
