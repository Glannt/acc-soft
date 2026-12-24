import { expect, test } from "@playwright/test";

// WF-116 (CR-012): the settings dialog on Radix. Focus starts on ×, Esc on an
// open house Select list closes only the list, the next Esc closes the dialog,
// and a click outside the panel keeps it open.

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Quy trình", exact: true })).toBeVisible();
  await page.getByRole("button", { name: /Người dùng cục bộ/ }).click();
  await page.getByRole("menuitem", { name: "Cài đặt" }).click();
});

test("Esc closes an open Select list first, then the dialog", async ({ page }) => {
  const dialog = page.getByRole("dialog", { name: "Cấu hình đối soát" });
  await expect(dialog).toBeVisible();
  await expect(page.getByRole("button", { name: "Đóng cài đặt" })).toBeFocused();

  const left = dialog.getByRole("combobox", { name: "Tệp bên trái", exact: true });
  // The preview loads its sample schemas after the dialog opens.
  await expect(left).toBeEnabled();
  await left.focus();
  await page.keyboard.press("ArrowDown");
  await expect(page.getByRole("listbox")).toBeVisible();

  await page.keyboard.press("Escape");
  await expect(page.getByRole("listbox")).toHaveCount(0);
  await expect(dialog).toBeVisible();

  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
});

test("only reconcile configurations are here; criteria are set up in their step", async ({ page }) => {
  const dialog = page.getByRole("dialog", { name: "Cấu hình đối soát" });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByText(/tiêu chí/i)).toHaveCount(0);
});

test("a click outside the panel does not close it", async ({ page }) => {
  const dialog = page.getByRole("dialog", { name: "Cấu hình đối soát" });
  await expect(dialog).toBeVisible();
  await page.mouse.click(4, 4);
  await expect(dialog).toBeVisible();
  await page.getByRole("button", { name: "Đóng cài đặt" }).click();
  await expect(dialog).toHaveCount(0);
});
