import { expect, test, type Locator, type Page } from "@playwright/test";
import { openWorkflowScreen } from "./open";
import { expectNoOption, expectOption } from "./select";

// WF-092 (CR-004 §4.4, D-1): key columns of any type and the text comparison
// in the Đối soát editor, on the browser preview. The preview loads the
// order-grain sample definitions (HDCT theo đơn, BC cuối ngày) in memory;
// its reconciliation table is a stand-in, the real one is Rust's.

const settings = (page: Page) => page.getByRole("dialog", { name: "Cấu hình đối soát" });
const comparisons = (page: Page) => settings(page).getByTestId("reconcile-comparison");

/** The house Select opens its own list; pick like a user does. */
async function pick(page: Page, select: Locator, option: string | RegExp) {
  await select.click();
  await page
    .getByRole("listbox")
    .getByRole("option", { name: option, ...(typeof option === "string" ? { exact: true } : {}) })
    .click();
}

async function sampleFile(page: Page, button: Locator, name: string) {
  const chooser = page.waitForEvent("filechooser");
  await button.click();
  await (await chooser).setFiles({ name, mimeType: "application/octet-stream", buffer: Buffer.from("") });
}

test.beforeEach(async ({ page }) => {
  await openWorkflowScreen(page);
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
  // The order-grain sample is loaded with the workflow list; wait for it before Cài đặt reads the schemas.
  await expectOption(page, page.getByRole("combobox", { name: "Quy trình", exact: true }), "Đối soát theo đơn (HDCT ↔ BC)");
  await openSettings(page);
});

async function openSettings(page: Page) {
  await page.getByRole("button", { name: /Người dùng cục bộ/ }).click();
  await page.getByRole("menuitem", { name: "Cài đặt" }).click();
  await expect(settings(page)).toBeVisible();
  await pick(page, settings(page).getByLabel("Tệp bên trái"), /^Hóa đơn chi tiết \(theo đơn\) \(HDCT\)/);
  await pick(page, settings(page).getByLabel("Tệp bên phải"), /^Báo cáo cuối ngày \(hóa đơn\) \(BC\)/);
  await expect(settings(page).getByRole("heading", { name: "Cột khóa để ghép" })).toBeVisible();
}

test("a money column such as Tiền mặt can be the key", async ({ page }) => {
  const leftKey = settings(page).getByLabel("Cột khóa HDCT");
  const rightKey = settings(page).getByLabel("Cột khóa BC");
  // Every column is offered, not only Chữ / Mã.
  await expectOption(page, leftKey, "Tiền mặt");
  await pick(page, leftKey, "Tiền mặt");
  await pick(page, rightKey, "Thực thu");
  await expect(leftKey).toHaveAttribute("data-value", "tien_mat");
  await expect(rightKey).toHaveAttribute("data-value", "paid_amount");
  await expect(settings(page).getByText("Chọn cột khóa ở cả hai bên.")).toHaveCount(0);
});

test("adds a text comparison with its two options and saves it", async ({ page }) => {
  await pick(page, settings(page).getByLabel("Cột khóa HDCT"), "Mã hóa đơn");
  await pick(page, settings(page).getByLabel("Cột khóa BC"), "Mã chứng từ");
  await settings(page).locator('input[name="aggregation-left"]').first().check();
  await settings(page).locator('input[name="aggregation-right"]').last().check();
  await settings(page).getByLabel("Tên cấu hình").fill("HDCT ↔ BC nhóm thanh toán");

  await settings(page).getByRole("button", { name: "Thêm phép so chữ" }).click();
  await expect(comparisons(page)).toHaveCount(1);
  const text = comparisons(page).first();
  await expect(text.getByText("Phép so chữ")).toBeVisible();
  // One column per side, text / code only, no sign, no "blank as 0".
  await expect(text.getByLabel("Dấu")).toHaveCount(0);
  await expect(text.getByRole("button", { name: "+ cột" })).toHaveCount(0);
  await expect(text.getByText("Ô trống tính là 0")).toHaveCount(0);
  await expectNoOption(page, text.getByLabel("Cột HDCT"), "Tiền mặt");
  await pick(page, text.getByLabel("Cột BC"), "Nhóm thanh toán");
  await expect(text.getByLabel("Cột BC")).toHaveAttribute("data-value", "payment_group");
  await expect(text.getByLabel("Bỏ khoảng trắng hai đầu")).toBeChecked();
  const ignoreCase = text.getByLabel("Không phân biệt hoa thường");
  await expect(ignoreCase).not.toBeChecked();
  await text.getByLabel("Mã phép so").fill("pttt");

  // Preview stand-in: "TM" vs "tm " differs until both options are on.
  await sampleFile(page, settings(page).getByRole("button", { name: "Tệp mẫu HDCT…" }), "HOA DON NGAY.xlsx");
  await sampleFile(page, settings(page).getByRole("button", { name: "Tệp mẫu BC…" }), "BAO CAO CUOI NGAY.xls");
  await settings(page).getByRole("button", { name: "Xem bảng đối soát" }).click();
  await expect(settings(page).getByText("No Match: 2")).toBeVisible();
  await ignoreCase.check();
  await settings(page).getByRole("button", { name: "Xem bảng đối soát" }).click();
  await expect(settings(page).getByText("Full Match: 1")).toBeVisible();
  await expect(settings(page).getByText("No Match: 1")).toBeVisible();

  await settings(page).getByRole("button", { name: "Lưu phiên bản mới" }).click();
  await expect(settings(page).getByText(/Đã lưu cấu hình đối soát/)).toBeVisible();
  // Reopened from the saved list: still a text comparison with both options.
  await page.getByRole("button", { name: "Đóng cài đặt" }).click();
  await openSettings(page);
  await pick(page, settings(page).getByRole("combobox", { name: "Cấu hình", exact: true }), /^HDCT ↔ BC nhóm thanh toán/);
  await expect(comparisons(page).first().getByText("Phép so chữ")).toBeVisible();
  await expect(comparisons(page).first().getByLabel("Không phân biệt hoa thường")).toBeChecked();
});
