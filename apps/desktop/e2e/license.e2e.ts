import { expect, test } from "@playwright/test";

// LIC-006 on the browser preview: ?license=… picks the mock session.

test("signed out: only the sign-in screen, a refused password stays on it", async ({ page }) => {
  await page.goto("/?license=signedout");
  await expect(page.getByRole("heading", { name: "Đăng nhập" })).toBeVisible();
  await expect(page.getByRole("navigation", { name: "Điều hướng chính" })).toHaveCount(0);

  await page.getByLabel("Mã tài khoản").fill("ketoan01");
  await page.getByLabel("Mật khẩu").fill("wrong");
  await page.getByRole("button", { name: "Đăng nhập" }).click();
  // CR-036: the error shows as a toast.
  await expect(page.locator("[data-sonner-toast]")).toContainText("không đúng");
  await expect(page.getByLabel("Mật khẩu")).toHaveValue("");

  await page.getByLabel("Mật khẩu").fill("ok");
  await page.getByRole("button", { name: "Đăng nhập" }).click();
  await expect(page.getByRole("heading", { name: "Quy trình", exact: true })).toBeVisible();
});

test("read-only: banner shows its reason, the workflow list stays closed", async ({ page }) => {
  await page.goto("/?license=expired");
  await expect(page.getByTestId("read-only-banner")).toContainText("Chế độ chỉ xem: vé hết hạn");
  await expect(page.getByText("chưa có quyền xem danh sách quy trình")).toBeVisible();
});

test("license panel lists the permissions and signs out", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: /Người dùng cục bộ/ }).click();
  await page.getByRole("menuitem", { name: "Giấy phép" }).click();
  const panel = page.getByRole("dialog");
  await expect(panel.getByRole("listitem")).toHaveCount(9);
  await panel.getByRole("button", { name: "Đăng xuất" }).click();
  await expect(page.getByRole("heading", { name: "Đăng nhập" })).toBeVisible();
});

test("a toast closes from Đóng, or by itself after 3 s", async ({ page }) => {
  const refuse = async () => {
    await page.goto("/?license=signedout");
    await page.getByLabel("Mã tài khoản").fill("ketoan01");
    await page.getByLabel("Mật khẩu").fill("wrong");
    await page.getByRole("button", { name: "Đăng nhập" }).click();
  };
  const toast = page.locator("[data-sonner-toast]");

  await refuse();
  await expect(toast).toContainText("không đúng");
  await toast.getByRole("button", { name: "Đóng" }).click();
  await expect(toast).toHaveCount(0);

  await refuse();
  await expect(toast).toBeVisible();
  await page.mouse.move(0, 0); // not hovering: hover pauses the timer
  await expect(toast).toHaveCount(0, { timeout: 6000 });
});
