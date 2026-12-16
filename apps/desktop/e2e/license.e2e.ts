import { expect, test } from "@playwright/test";

// LIC-006 / CR-039 on the browser preview: ?license=… picks the mock session.

test("signed out: only the open-from-Hub screen, no sign-in form", async ({ page }) => {
  await page.goto("/?license=signedout");
  await expect(page.getByRole("heading", { name: "Mở Sổ Cái từ PortableSoftwareHub" })).toBeVisible();
  await expect(page.getByRole("navigation", { name: "Điều hướng chính" })).toHaveCount(0);
  await expect(page.getByLabel("Mật khẩu")).toHaveCount(0);
});

test("read-only: banner shows its reason, the workflow list stays closed", async ({ page }) => {
  await page.goto("/?license=expired");
  await expect(page.getByTestId("read-only-banner")).toContainText("Chế độ chỉ xem: vé hết hạn");
  await expect(page.getByText("chưa có quyền xem danh sách quy trình")).toBeVisible();
});

test("license panel lists the permissions; signing out is only in the Hub", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: /Người dùng cục bộ/ }).click();
  await expect(page.getByRole("menuitem", { name: "Đăng xuất" })).toHaveCount(0);
  await page.getByRole("menuitem", { name: "Giấy phép" }).click();
  const panel = page.getByRole("dialog");
  await expect(panel.getByRole("listitem")).toHaveCount(9);
  await expect(panel.getByRole("button", { name: "Đăng xuất" })).toHaveCount(0);
});

test("a toast closes from Đóng, or by itself after 3 s", async ({ page }) => {
  const toast = page.locator("[data-sonner-toast]");
  const refuse = async () => {
    await page.goto("/?license=offline");
    await page.getByRole("button", { name: /Người dùng cục bộ/ }).click();
    await page.getByRole("menuitem", { name: "Giấy phép" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Làm mới" }).click();
    await expect(toast).toBeVisible();
    // The modal makes the rest of the page inert; close it to reach the toast.
    await page.keyboard.press("Escape");
  };

  await refuse();
  await expect(toast).toContainText("mạng");
  await toast.getByRole("button", { name: "Đóng" }).click();
  await expect(toast).toHaveCount(0);

  await refuse();
  await expect(toast).toBeVisible();
  await page.mouse.move(0, 0); // not hovering: hover pauses the timer
  await expect(toast).toHaveCount(0, { timeout: 6000 });
});
