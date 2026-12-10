import { expect, test, type Locator, type Page } from "@playwright/test";
import { openWorkflowScreen, startNewWorkflow } from "./open";

// WF-089 (CR-004 §4.3): "Cột tính theo đơn" in the Tệp Excel modal, on the
// browser preview. The preview lists sample columns for any chosen file and
// keeps definitions in memory; values are computed by the Rust core only.

const modal = (page: Page) => page.getByRole("dialog", { name: /Tệp Excel/ });
const computedRows = (page: Page) => modal(page).getByTestId("computed-column");

/** The table row of a column, by its label in the file. */
const columnRow = (page: Page, label: string) =>
  modal(page)
    .locator("tbody tr")
    .filter({ has: page.getByText(label, { exact: true }) });

/** The house Select opens its own list; pick like a user does. */
async function pick(page: Page, select: Locator, option: string) {
  await select.click();
  await page.getByRole("listbox").getByRole("option", { name: option, exact: true }).click();
}

async function openExcelStep(page: Page) {
  await startNewWorkflow(page);
  await page.getByLabel("Tên quy trình mới").fill("Cột tính");
  await page.getByRole("button", { name: "Tạo và mở sơ đồ" }).click();
  await page.getByRole("button", { name: "Thêm bước Tệp Excel" }).click();
  // CR-019: a new step waits on the canvas; picking it opens its dialog.
  await page.getByRole("group", { name: "Sơ đồ đang sửa" }).getByRole("button", { name: /^Tệp Excel/ }).click();
  await page.getByRole("button", { name: "Khai báo cột…" }).click();
  await expect(modal(page)).toBeVisible();
}

async function chooseSampleFile(page: Page) {
  const chooser = page.waitForEvent("filechooser");
  await modal(page).getByRole("button", { name: "Chọn tệp Excel…" }).click();
  await (await chooser).setFiles({ name: "HOA DON NGAY.xlsx", mimeType: "application/octet-stream", buffer: Buffer.from("") });
  await expect(columnRow(page, "Thành tiền")).toHaveCount(1);
}

async function useColumn(page: Page, label: string, options: { group?: boolean; groupValue?: boolean } = {}) {
  const row = columnRow(page, label);
  await row.getByLabel(`Dùng cột ${label}`).check();
  if (options.group) {
    await row.getByLabel("Nhóm theo cột này").check();
  }
  if (options.groupValue) {
    await row.getByLabel("Giá trị của nhóm").check();
  }
}

test.beforeEach(async ({ page }) => {
  await openWorkflowScreen(page);
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
  await openExcelStep(page);
  await modal(page).getByLabel("Tên tệp").fill("Hóa đơn chi tiết");
  await modal(page).getByLabel("Mã ngắn").fill("HDCT");
  await chooseSampleFile(page);
});

test("computed columns need a group column", async ({ page }) => {
  await useColumn(page, "Thành tiền");
  await expect(modal(page).getByRole("button", { name: "Thêm tổng theo đơn" })).toBeDisabled();
  await expect(modal(page).getByText(/Chọn một cột ở “Nhóm theo”/)).toBeVisible();
  await useColumn(page, "Mã hóa đơn", { group: true });
  await expect(modal(page).getByRole("button", { name: "Thêm tổng theo đơn" })).toBeEnabled();
});

test("adds a group sum and a payment label, removes one, and saves them", async ({ page }) => {
  await useColumn(page, "Mã hóa đơn", { group: true });
  await useColumn(page, "Thành tiền");
  await useColumn(page, "Giảm giá hóa đơn", { groupValue: true });
  await useColumn(page, "Tiền mặt", { groupValue: true });
  await useColumn(page, "Thẻ", { groupValue: true });
  // "Thẻ" has no suggested type in the preview: choose Tiền.
  await pick(page, columnRow(page, "Thẻ").getByLabel("Kiểu cột"), "Tiền (đồng)");

  // Tổng tiền đơn = Σ Thành tiền − Giảm giá hóa đơn.
  await modal(page).getByRole("button", { name: "Thêm tổng theo đơn" }).click();
  await expect(computedRows(page)).toHaveCount(1);
  const sum = computedRows(page).first();
  await expect(sum.getByLabel("Tên cột tính")).toHaveValue("Tổng tiền đơn");
  await expect(sum.getByLabel("Cột cộng theo dòng")).toHaveAttribute("data-value", "thanh_tien");
  await sum.getByRole("button", { name: "+ cột giá trị của nhóm" }).click();
  await pick(page, sum.getByLabel("Cột giá trị của nhóm"), "Giảm giá hóa đơn");
  await expect(sum.getByLabel("Dấu")).toHaveAttribute("data-value", "-");

  // Nhãn phương thức from Tiền mặt and Thẻ only.
  await modal(page).getByRole("button", { name: "Thêm nhãn phương thức" }).click();
  await expect(computedRows(page)).toHaveCount(2);
  const label = computedRows(page).nth(1);
  await expect(label.getByLabel("Phương thức Tiền mặt")).toBeChecked();
  await label.getByLabel("Phương thức Giảm giá hóa đơn").uncheck();
  await expect(label.getByLabel("Nhãn Giảm giá hóa đơn")).toHaveCount(0);
  // Typed output labels (07/12/2026); blank = the column name.
  await expect(label.getByLabel("Nhãn Thẻ")).toHaveAttribute("placeholder", "Thẻ");
  await label.getByLabel("Nhãn Tiền mặt").fill("TM");
  await label.getByLabel("Nhãn Thẻ").fill("tm");
  await expect(modal(page).getByText("Cột tính “Phương thức thanh toán”: hai cột cùng ra nhãn “tm”.")).toBeVisible();
  await expect(modal(page).getByRole("button", { name: "Lưu phiên bản mới" })).toBeDisabled();
  await label.getByLabel("Nhãn Thẻ").fill("Nhiều phương thức");
  await expect(modal(page).getByText(/nhãn “Nhiều phương thức” trùng kết quả cố định/)).toBeVisible();
  await label.getByLabel("Nhãn Thẻ").fill("");

  // A third one, then removed.
  await modal(page).getByRole("button", { name: "Thêm tổng theo đơn" }).click();
  await expect(computedRows(page)).toHaveCount(3);
  await computedRows(page).nth(2).getByRole("button", { name: /^Bỏ cột tính/ }).click();
  await expect(computedRows(page)).toHaveCount(2);

  // Unticking the group column blocks saving.
  await columnRow(page, "Mã hóa đơn").getByLabel("Nhóm theo cột này").uncheck();
  await expect(modal(page).getByText("Cột tính theo đơn cần chọn cột nhóm.")).toBeVisible();
  await expect(modal(page).getByRole("button", { name: "Lưu phiên bản mới" })).toBeDisabled();
  await columnRow(page, "Mã hóa đơn").getByLabel("Nhóm theo cột này").check();

  await modal(page).getByRole("button", { name: "Lưu phiên bản mới" }).click();
  await expect(modal(page)).toHaveCount(0);
  await expect(page.getByText(/Đã lưu khai báo cột “Hóa đơn chi tiết” v1/)).toBeVisible();

  // Reopened: both computed columns are kept as saved.
  await page.getByRole("button", { name: "Khai báo cột…" }).click();
  await expect(computedRows(page)).toHaveCount(2);
  await expect(computedRows(page).first().getByLabel("Cột giá trị của nhóm")).toHaveAttribute("data-value", "giam_gia_hoa_don");
  await expect(computedRows(page).nth(1).getByLabel("Phương thức Giảm giá hóa đơn")).not.toBeChecked();
  await expect(computedRows(page).nth(1).getByLabel("Phương thức Thẻ")).toBeChecked();
  await expect(computedRows(page).nth(1).getByLabel("Nhãn Tiền mặt")).toHaveValue("TM");
  await expect(computedRows(page).nth(1).getByLabel("Nhãn Thẻ")).toHaveValue("");

  // Removing both and saving gives a schema without computed columns.
  await computedRows(page).first().getByRole("button", { name: /^Bỏ cột tính/ }).click();
  await computedRows(page).first().getByRole("button", { name: /^Bỏ cột tính/ }).click();
  await expect(computedRows(page)).toHaveCount(0);
  await modal(page).getByRole("button", { name: "Lưu phiên bản mới" }).click();
  await expect(page.getByText(/Đã lưu khai báo cột “Hóa đơn chi tiết” v2/)).toBeVisible();
});
