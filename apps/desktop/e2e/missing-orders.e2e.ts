import { expect, test, type Locator, type Page } from "@playwright/test";
import { openWorkflowScreen } from "./open";

// WF-104 (CR-008 §3, phần A): "Đơn chỉ có ở một tệp" in the Đối soát editor,
// on the browser preview. A ticked side starts at Cảnh báo and its severity
// can be changed; the preview counts keys found on one side only. The
// preview's reconciliation table is a stand-in; the real one is Rust's.

const settings = (page: Page) => page.getByRole("dialog", { name: "Cấu hình đối soát" });

/** CR-036: the dialog shows one stage at a time; go to the one named. */
async function stepTo(page: Page, name: string) {
  await settings(page)
    .getByRole("navigation", { name: "Các bước cấu hình đối soát" })
    .getByRole("button", { name: new RegExp(name + "$") })
    .click();
}

/** The house Select opens its own list; pick like a user does. */
async function pick(page: Page, select: Locator, option: string | RegExp) {
  await select.click();
  await page
    .getByRole("listbox")
    .getByRole("option", { name: option, ...(typeof option === "string" ? { exact: true } : {}) })
    .click();
}

async function openSettings(page: Page) {
  await page.getByRole("button", { name: /Người dùng cục bộ/ }).click();
  await page.getByRole("menuitem", { name: "Cài đặt" }).click();
  await expect(settings(page)).toBeVisible();
  await pick(page, settings(page).getByLabel("Tệp bên trái"), /^Hóa đơn chi tiết \(theo đơn\) \(HDCT\)/);
  await pick(page, settings(page).getByLabel("Tệp bên phải"), /^Báo cáo cuối ngày \(hóa đơn\) \(BC\)/);
  await expect(settings(page).getByRole("navigation", { name: "Các bước cấu hình đối soát" })).toBeVisible();
}

test.beforeEach(async ({ page }) => {
  await openWorkflowScreen(page);
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
  await openSettings(page);
});

test("ticks a side, changes its severity and saves", async ({ page }) => {
  const dialog = settings(page);
  await pick(page, dialog.getByLabel("Cột khóa HDCT"), "Mã hóa đơn");
  await pick(page, dialog.getByLabel("Cột khóa BC"), "Mã chứng từ");
  await stepTo(page, "Gộp dòng");
  await dialog.locator('input[name="aggregation-left"]').first().check();
  await dialog.locator('input[name="aggregation-right"]').last().check();
  await stepTo(page, "Cột khóa");
  await dialog.getByLabel("Tên cấu hình").fill("HDCT ↔ BC đơn thiếu");
  await stepTo(page, "Chỉ có ở một tệp");

  // Both checkboxes name the two files; off by default, no severity shown.
  const leftSide = dialog.getByTestId("missing-left");
  const rightSide = dialog.getByTestId("missing-right");
  const leftBox = leftSide.getByRole("checkbox");
  const rightBox = rightSide.getByRole("checkbox");
  await expect(leftSide).toContainText(/Báo đơn có ở Hóa đơn chi tiết .* nhưng không có ở Báo cáo cuối ngày/);
  await expect(rightSide).toContainText(/Báo đơn có ở Báo cáo cuối ngày .* nhưng không có ở Hóa đơn chi tiết/);
  await expect(leftBox).not.toBeChecked();
  await expect(rightBox).not.toBeChecked();
  await expect(dialog.getByLabel(/^Mức độ khi đơn chỉ có ở/)).toHaveCount(0);

  // Ticked: Cảnh báo by default, changed to Lỗi.
  await rightBox.check();
  const rightSeverity = rightSide.getByLabel(/^Mức độ khi đơn chỉ có ở/);
  await expect(rightSeverity).toHaveAttribute("data-value", "WARNING");
  await pick(page, rightSeverity, "Lỗi");
  await expect(rightSeverity).toHaveAttribute("data-value", "ERROR");
  await expect(leftSide.getByLabel(/^Mức độ khi đơn chỉ có ở/)).toHaveCount(0);

  await dialog.getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(page.getByText(/Đã lưu cấu hình đối soát/)).toBeVisible();

  // Reopened from the saved list (a fresh dialog, not the Select after saving).
  await page.getByRole("button", { name: "Đóng cài đặt" }).click();
  await openSettings(page);
  await pick(page, settings(page).getByRole("combobox", { name: "Cấu hình", exact: true }), /^HDCT ↔ BC đơn thiếu/);
  await stepTo(page, "Chỉ có ở một tệp");
  await expect(settings(page).getByTestId("missing-right").getByRole("checkbox")).toBeChecked();
  await expect(settings(page).getByTestId("missing-right").getByLabel(/^Mức độ khi đơn chỉ có ở/)).toHaveAttribute("data-value", "ERROR");
  await expect(settings(page).getByTestId("missing-left").getByRole("checkbox")).not.toBeChecked();
});

test("unticking a side removes its severity", async ({ page }) => {
  await stepTo(page, "Chỉ có ở một tệp");
  const side = settings(page).getByTestId("missing-left");
  await side.getByRole("checkbox").check();
  await expect(side.getByLabel(/^Mức độ khi đơn chỉ có ở/)).toHaveAttribute("data-value", "WARNING");
  await side.getByRole("checkbox").uncheck();
  await expect(side.getByLabel(/^Mức độ khi đơn chỉ có ở/)).toHaveCount(0);
});
