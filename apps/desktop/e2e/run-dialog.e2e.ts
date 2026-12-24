import { expect, test, type Page } from "@playwright/test";
import { openWorkflowScreen } from "./open";

// Owner, 23/12/2026: the run dialog's save switch, calendar and table filter,
// and the copy button beside every code. Browser preview, made-up data.

const WORKFLOW = "Đối soát theo đơn (HDCT ↔ BC)";

async function openRun(page: Page) {
  await openWorkflowScreen(page, WORKFLOW);
  await page.getByRole("button", { name: /^Chạy v\d+…$/ }).click();
  return page.getByRole("dialog");
}

test("Luôn lưu khi chạy is a switch in the … menu; the dialog offers Lưu khi chạy only while it is off", async ({ page }) => {
  let dialog = await openRun(page);
  await expect(dialog.getByRole("switch")).toHaveCount(0);
  await page.keyboard.press("Escape");

  await page.getByRole("button", { name: "Thao tác với quy trình" }).click();
  const always = page.getByRole("menuitemcheckbox", { name: "Luôn lưu khi chạy" });
  await expect(always).toBeChecked();
  await always.click();
  await expect(always).not.toBeChecked();
  await page.keyboard.press("Escape");

  await page.getByRole("button", { name: /^Chạy v\d+…$/ }).click();
  dialog = page.getByRole("dialog");
  const once = dialog.getByRole("switch", { name: "Lưu khi chạy" });
  await expect(once).not.toBeChecked();
  await once.click();
  await expect(once).toBeChecked();
});

test("Ngày bán is picked on a Vietnamese calendar; Esc closes only the calendar", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-12-23T03:00:00Z"));
  const dialog = await openRun(page);
  const field = dialog.getByRole("button", { name: /^Ngày bán/ });
  await expect(field).toHaveText("23/12/2026");
  await field.click();
  const calendar = page.locator('[data-slot="calendar"]');
  await expect(calendar).toBeVisible();
  await calendar.getByRole("button", { name: /3 tháng 12/i }).first().click();
  await expect(calendar).toHaveCount(0);
  await expect(field).toHaveText("03/12/2026");
  await field.click();
  await calendar.getByRole("combobox").first().selectOption({ label: "Tháng 11" });
  await page.keyboard.press("Escape");
  await expect(calendar).toHaveCount(0);
  await expect(dialog).toBeVisible();
});

test("the result tables shown can be chosen; a code is copied without opening its row", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await openWorkflowScreen(page, WORKFLOW);
  await page.getByRole("tab", { name: "Lịch sử" }).click();
  await page.getByRole("button", { name: /^Mở lần chạy/ }).first().click();
  const reconcile = page.getByTestId("run-reconcile").first();
  await expect(reconcile).toBeVisible();

  const row = reconcile.getByTestId("result-row").first();
  const copy = row.getByRole("button", { name: /^Sao chép / });
  const code = (await copy.getAttribute("aria-label"))!.replace("Sao chép ", "");
  await copy.click();
  await expect(row.getByRole("button", { name: `Đã sao chép ${code}` })).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(code);
  await expect(row).toHaveAttribute("aria-expanded", "false");

  await page.getByRole("button", { name: "Chọn bảng hiển thị" }).click();
  await page.getByRole("switch", { name: /^Đối soát/ }).first().click();
  await expect(page.getByText("Đang ẩn 1 bảng")).toBeVisible();
  await expect(page.getByTestId("run-reconcile")).toHaveCount(0);
  await page.getByRole("switch", { name: /^Đối soát/ }).first().click();
  await expect(reconcile).toBeVisible();
});
