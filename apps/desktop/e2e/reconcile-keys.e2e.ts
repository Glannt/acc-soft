import { expect, test, type Locator, type Page } from "@playwright/test";
import { openWorkflowScreen } from "./open";
import { expectNoOption, expectOption } from "./select";

// WF-092 (CR-004 §4.4, D-1): key columns of any type and the text comparison
// in the Đối soát editor, on the browser preview. The preview loads the
// order-grain sample definitions (HDCT theo đơn, BC cuối ngày) in memory;
// its reconciliation table is a stand-in, the real one is Rust's.

const settings = (page: Page) => page.getByRole("dialog", { name: "Cấu hình đối soát" });

/** CR-036: the dialog shows one stage at a time; go to the one named. */
async function stepTo(page: Page, name: string) {
  await settings(page)
    .getByRole("navigation", { name: "Các bước cấu hình đối soát" })
    .getByRole("button", { name: new RegExp(name + "$") })
    .click();
}
const comparisons = (page: Page) => settings(page).getByTestId("reconcile-comparison");

/** The house Select opens its own list; pick like a user does. */
async function pick(page: Page, select: Locator, option: string | RegExp) {
  await select.click();
  await page
    .getByRole("listbox")
    .getByRole("option", { name: option, ...(typeof option === "string" ? { exact: true } : {}) })
    .click();
}

test.beforeEach(async ({ page }) => {
  await openWorkflowScreen(page);
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
  // The order-grain sample is loaded with the workflow list; wait for it before Cài đặt reads the schemas.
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
  test.slow(); // many picks, a save and a reopen
  await pick(page, settings(page).getByLabel("Cột khóa HDCT"), "Mã hóa đơn");
  await pick(page, settings(page).getByLabel("Cột khóa BC"), "Mã chứng từ");
  await stepTo(page, "Gộp dòng");
  await settings(page).locator('input[name="aggregation-left"]').first().check();
  await settings(page).locator('input[name="aggregation-right"]').last().check();
  await stepTo(page, "Cột khóa");
  await settings(page).getByLabel("Tên cấu hình").fill("HDCT ↔ BC nhóm thanh toán");
  await stepTo(page, "Phép so");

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

  await ignoreCase.check();

  await settings(page).getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(page.getByText(/Đã lưu cấu hình đối soát/)).toBeVisible();
  // Reopened from the saved list: still a text comparison with both options.
  await page.getByRole("button", { name: "Đóng cài đặt" }).click();
  await openSettings(page);
  await pick(page, settings(page).getByRole("combobox", { name: "Cấu hình", exact: true }), /^HDCT ↔ BC nhóm thanh toán/);
  await stepTo(page, "Phép so");
  await expect(comparisons(page).first().getByText("Phép so chữ")).toBeVisible();
  await expect(comparisons(page).first().getByLabel("Không phân biệt hoa thường")).toBeChecked();
});

test("CR-029: comparisons grouped by purpose; the groups are saved", async ({ page }) => {
  await pick(page, settings(page).getByLabel("Cột khóa HDCT"), "Mã hóa đơn");
  await pick(page, settings(page).getByLabel("Cột khóa BC"), "Mã chứng từ");
  await stepTo(page, "Gộp dòng");
  await settings(page).locator('input[name="aggregation-left"]').first().check();
  await settings(page).locator('input[name="aggregation-right"]').last().check();
  await stepTo(page, "Cột khóa");
  await settings(page).getByLabel("Tên cấu hình").fill("HDCT ↔ BC theo nhóm");
  await stepTo(page, "Nhóm");
  await expect(settings(page).getByRole("button", { name: "Thêm nhóm" })).toBeDisabled();
  await stepTo(page, "Phép so");
  await settings(page).getByRole("button", { name: "Thêm phép so", exact: true }).click();
  await settings(page).getByRole("button", { name: "Thêm phép so chữ" }).click();
  await comparisons(page).first().getByLabel("Mã phép so").fill("tien");
  await comparisons(page).first().getByLabel("Tên phép so").fill("Tiền đơn");
  await comparisons(page).last().getByLabel("Mã phép so").fill("pttt");

  // Two groups; the money comparison is in both.
  await stepTo(page, "Nhóm");
  const addGroup = async (name: string, members: string[]) => {
    await settings(page).getByRole("button", { name: "Thêm nhóm" }).click();
    const dialog = page.getByRole("dialog", { name: "Thêm nhóm phép so" });
    await dialog.getByLabel("Tên nhóm").fill(name);
    for (const member of members) await dialog.getByLabel(member).check();
    await dialog.getByRole("button", { name: "Thêm", exact: true }).click();
    await expect(dialog).toHaveCount(0);
  };
  await addGroup("Tiền", ["Tiền đơn"]);
  await addGroup("Tiền và thanh toán", ["Tiền đơn", "pttt"]);
  await expect(settings(page).getByRole("button", { name: "Sửa nhóm Tiền và thanh toán" })).toContainText("Tiền đơn · pttt");

  // A renamed comparison stays in its groups; saved and reopened, the groups are kept.
  await stepTo(page, "Phép so");
  await comparisons(page).last().getByLabel("Mã phép so").fill("thanh_toan");
  await stepTo(page, "Nhóm");
  await expect(settings(page).getByRole("button", { name: "Sửa nhóm Tiền và thanh toán" })).toContainText("thanh_toan");
  await settings(page).getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(page.getByText(/Đã lưu cấu hình đối soát/)).toBeVisible();
  await page.getByRole("button", { name: "Đóng cài đặt" }).click();
  await openSettings(page);
  await pick(page, settings(page).getByRole("combobox", { name: "Cấu hình", exact: true }), /^HDCT ↔ BC theo nhóm/);
  await stepTo(page, "Nhóm");
  await settings(page).getByRole("button", { name: "Sửa nhóm Tiền", exact: true }).click();
  const edit = page.getByRole("dialog", { name: "Sửa nhóm phép so" });
  await expect(edit.getByLabel("Tiền đơn")).toBeChecked();
  await edit.getByRole("button", { name: "Xóa nhóm" }).click();
  await expect(settings(page).getByRole("button", { name: /^Sửa nhóm/ })).toHaveCount(1);
});
