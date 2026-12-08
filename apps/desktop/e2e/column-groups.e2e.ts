import { expect, test, type Locator, type Page } from "@playwright/test";

// WF-090 (CR-004 §4.5, D-5): "Nhóm cột" in the Tệp Excel modal and a group as
// a criterion target in the Kiểm tra editor, on the browser preview. The
// preview keeps definitions in memory; truth values are the Rust core's.

const excel = (page: Page) => page.getByRole("dialog", { name: /Tệp Excel/ });
const groupRows = (page: Page) => excel(page).getByTestId("column-group");
const settings = (page: Page) => page.getByRole("dialog", { name: "Bộ tiêu chí kiểm tra" });

/** The table row of a column, by its label in the file. */
const columnRow = (page: Page, label: string) =>
  excel(page)
    .locator("tbody tr")
    .filter({ has: page.getByText(label, { exact: true }) });

/** The house Select opens its own list; pick like a user does. */
async function pick(page: Page, select: Locator, option: string | RegExp) {
  await select.click();
  await page
    .getByRole("listbox")
    .getByRole("option", { name: option, ...(typeof option === "string" ? { exact: true } : {}) })
    .click();
}

async function declareFile(page: Page) {
  await page.getByRole("button", { name: "Quy trình mới ▾" }).click();
  await page.getByRole("menuitem", { name: /Tạo quy trình mới/ }).click();
  await page.getByLabel("Tên quy trình mới").fill("Nhóm cột");
  await page.getByRole("button", { name: "Tạo và mở sơ đồ" }).click();
  await page.getByRole("button", { name: "Danh mục bước" }).click();
  await page.getByRole("button", { name: "Thêm bước Tệp Excel" }).click();
  await expect(excel(page)).toBeVisible();
  await excel(page).getByLabel("Tên tệp").fill("Hóa đơn nhóm cột");
  await excel(page).getByLabel("Mã ngắn").fill("HDNC");
  const chooser = page.waitForEvent("filechooser");
  await excel(page).getByRole("button", { name: "Chọn tệp Excel…" }).click();
  await (await chooser).setFiles({ name: "HOA DON NGAY.xlsx", mimeType: "application/octet-stream", buffer: Buffer.from("") });
  for (const label of ["Mã hóa đơn", "Tên hàng", "Giảm giá %", "Giảm giá"]) {
    await columnRow(page, label).getByLabel(`Dùng cột ${label}`).check();
  }
}

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Quy trình", exact: true })).toBeVisible();
  await declareFile(page);
});

test("adds, renames, ticks and removes column groups, and saves them", async ({ page }) => {
  await excel(page).getByRole("button", { name: "Thêm nhóm cột" }).click();
  await expect(groupRows(page)).toHaveCount(1);
  const group = groupRows(page).first();
  await expect(group.getByLabel("Tên nhóm cột")).toHaveValue("Nhóm cột 1");
  // An empty group blocks saving.
  await expect(excel(page).getByText(/Nhóm cột “Nhóm cột 1” chưa có cột nào\./)).toBeVisible();
  await expect(excel(page).getByRole("button", { name: "Lưu phiên bản mới" })).toBeDisabled();

  await group.getByLabel("Tên nhóm cột").fill("Giảm giá sản phẩm");
  await group.getByLabel("Nhóm Giảm giá sản phẩm: cột Giảm giá %").check();
  await group.getByLabel("Nhóm Giảm giá sản phẩm: cột Giảm giá", { exact: true }).check();

  // A second group with the same name (case and spaces ignored) is refused.
  await excel(page).getByRole("button", { name: "Thêm nhóm cột" }).click();
  const second = groupRows(page).nth(1);
  await second.getByLabel("Tên nhóm cột").fill("giảm giá  SẢN PHẨM");
  await second.getByLabel("Nhóm giảm giá  SẢN PHẨM: cột Tên hàng").check();
  await expect(excel(page).getByText(/Tên nhóm cột “giảm giá  SẢN PHẨM” bị trùng\./)).toBeVisible();
  await second.getByRole("button", { name: /^Bỏ nhóm cột/ }).click();
  await expect(groupRows(page)).toHaveCount(1);

  // Unticking a column the group uses blocks saving.
  await columnRow(page, "Giảm giá %").getByLabel("Dùng cột Giảm giá %").uncheck();
  await expect(excel(page).getByText(/không còn được dùng\./)).toBeVisible();
  await columnRow(page, "Giảm giá %").getByLabel("Dùng cột Giảm giá %").check();

  await excel(page).getByRole("button", { name: "Lưu phiên bản mới" }).click();
  await expect(excel(page)).toHaveCount(0);
  await expect(page.getByText(/Đã lưu khai báo cột “Hóa đơn nhóm cột” v1/)).toBeVisible();

  // Reopened: the group is kept as saved.
  await page.getByRole("button", { name: "Khai báo cột…" }).click();
  await expect(groupRows(page)).toHaveCount(1);
  await expect(groupRows(page).first().getByLabel("Tên nhóm cột")).toHaveValue("Giảm giá sản phẩm");
  await expect(groupRows(page).first().getByLabel("Nhóm Giảm giá sản phẩm: cột Giảm giá %")).toBeChecked();
  await expect(groupRows(page).first().getByLabel("Nhóm Giảm giá sản phẩm: cột Tên hàng")).not.toBeChecked();
});

test("a Kiểm tra criterion can test a group with “có giá trị” or “để trống” only", async ({ page }) => {
  await excel(page).getByRole("button", { name: "Thêm nhóm cột" }).click();
  const group = groupRows(page).first();
  await group.getByLabel("Tên nhóm cột").fill("Giảm giá sản phẩm");
  await group.getByLabel("Nhóm Giảm giá sản phẩm: cột Giảm giá %").check();
  await group.getByLabel("Nhóm Giảm giá sản phẩm: cột Giảm giá", { exact: true }).check();
  await excel(page).getByRole("button", { name: "Lưu phiên bản mới" }).click();
  await expect(page.getByText(/Đã lưu khai báo cột “Hóa đơn nhóm cột” v1/)).toBeVisible();

  await page.getByRole("button", { name: /Người dùng cục bộ/ }).click();
  await page.getByRole("menuitem", { name: "Cài đặt" }).click();
  await page.getByRole("button", { name: /Bộ tiêu chí kiểm tra/ }).click();
  await expect(settings(page)).toBeVisible();
  await pick(page, settings(page).getByRole("combobox", { name: "Tệp Excel", exact: true }), /^Hóa đơn nhóm cột \(HDNC\)/);

  await settings(page).getByRole("button", { name: "Thêm tiêu chí" }).click();
  await settings(page).getByRole("button", { name: "Thêm tiêu chí" }).click();
  // c1: Tên hàng có từ khóa SALE; c2: the group has a value.
  await pick(page, settings(page).getByLabel("Cột của tiêu chí c1"), /^Tên hàng/);
  await pick(page, settings(page).getByLabel("Phép tiêu chí c1"), "chứa từ khóa (nguyên từ)");
  await settings(page).getByLabel("Giá trị tiêu chí c1").fill("SALE");
  const target = settings(page).getByLabel("Cột của tiêu chí c2");
  await pick(page, target, "Nhóm cột: Giảm giá sản phẩm · 2 cột");
  await expect(target).toHaveAttribute("data-value", "group:Giảm giá sản phẩm");

  // Only the two tests are offered for a group.
  const test2 = settings(page).getByLabel("Phép tiêu chí c2");
  await test2.click();
  await expect(page.getByRole("listbox").getByRole("option")).toHaveText(["có giá trị", "trống"]);
  await page.getByRole("listbox").getByRole("option", { name: "trống", exact: true }).click();
  await expect(test2).toHaveAttribute("data-value", "IS_EMPTY");
  await pick(page, test2, "có giá trị");

  // Picking a column gives back its own tests; picking the group again keeps “có giá trị”.
  await pick(page, target, /^Giảm giá % · Phần trăm/);
  await test2.click();
  await expect(page.getByRole("listbox").getByRole("option", { name: "> lớn hơn", exact: true })).toHaveCount(1);
  await page.keyboard.press("Escape");
  await pick(page, target, "Nhóm cột: Giảm giá sản phẩm · 2 cột");
  await expect(test2).toHaveAttribute("data-value", "HAS_VALUE");

  await settings(page).getByLabel("Tên bộ tiêu chí").fill("SALE có giảm giá sản phẩm");
  await settings(page).getByLabel("Biểu thức (VÀ, HOẶC, KHÔNG, dấu ngoặc)").fill("c1 VÀ c2");
  await settings(page).getByLabel("Câu thông báo (trung tính)").fill("Sản phẩm SALE có giảm giá trên sản phẩm");
  await settings(page).getByRole("button", { name: "Lưu phiên bản mới" }).click();
  await expect(settings(page).getByText(/Đã lưu bộ tiêu chí “sale_co_giam_gia_san_pham” v1/)).toBeVisible();
});
