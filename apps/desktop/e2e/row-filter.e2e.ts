import { expect, test, type Locator, type Page } from "@playwright/test";
import { openWorkflowScreen, startNewWorkflow } from "./open";

// WF-088 (CR-004 §4.2, P-2): "Chỉ giữ dòng" in the Tệp Excel modal, on the
// browser preview. Which rows are left out is the Rust core's; the preview
// lists sample positions only.

const excel = (page: Page) => page.getByRole("dialog", { name: /Tệp Excel/ });
const section = (page: Page) => excel(page).getByRole("region", { name: "Chỉ giữ dòng" });
const toggle = (page: Page) => section(page).getByLabel("Bật “Chỉ giữ dòng”");

const columnRow = (page: Page, label: string) =>
  excel(page)
    .locator("tbody tr")
    .filter({ has: page.getByText(label, { exact: true }) });

/**
 * The house Select opens its own list; pick like a user does. The section sits
 * at the foot of the modal: centre it first, as scrolling closes an open list.
 */
async function pick(page: Page, select: Locator, option: string | RegExp) {
  await select.evaluate((el) => el.scrollIntoView({ block: "center" }));
  await select.click();
  await page
    .getByRole("listbox")
    .getByRole("option", { name: option, ...(typeof option === "string" ? { exact: true } : {}) })
    .click();
}

async function chooseFile(page: Page, button: string) {
  const chooser = page.waitForEvent("filechooser");
  await excel(page).getByRole("button", { name: button }).click();
  await (await chooser).setFiles({ name: "HOA DON NGAY.xlsx", mimeType: "application/octet-stream", buffer: Buffer.from("") });
}

async function newFileStep(page: Page, name: string, code: string) {
  await startNewWorkflow(page);
  await page.getByLabel("Tên quy trình mới").fill("Chỉ giữ dòng");
  await page.getByRole("button", { name: "Tạo và mở sơ đồ" }).click();
  await page.getByRole("button", { name: "Thêm bước Tệp Excel" }).click();
  // CR-019: a new step waits on the canvas; picking it opens its dialog.
  await page.getByRole("group", { name: "Sơ đồ đang sửa" }).getByRole("button", { name: /^Tệp Excel/ }).click();
  await page.getByRole("button", { name: "Khai báo cột…" }).click();
  await expect(excel(page)).toBeVisible();
  await excel(page).getByLabel("Tên tệp").fill(name);
  await excel(page).getByLabel("Mã ngắn").fill(code);
}

test.beforeEach(async ({ page }) => {
  await openWorkflowScreen(page);
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
});

test("turns the filter on, sets a condition, saves it, then turns it off", async ({ page }) => {
  await newFileStep(page, "Hóa đơn có dòng tổng", "HDT");
  await chooseFile(page, "Chọn tệp Excel…");
  for (const label of ["Mã hóa đơn", "Giảm giá"]) {
    await columnRow(page, label).getByLabel(`Dùng cột ${label}`).check();
  }

  await expect(toggle(page)).not.toBeChecked();
  await toggle(page).check();
  await expect(excel(page).getByText(/Chỉ giữ dòng: chọn cột\./)).toBeVisible();
  await expect(excel(page).getByRole("button", { name: "Lưu phiên bản mới" })).toBeDisabled();

  await pick(page, section(page).getByLabel("Cột lọc dòng"), "Mã hóa đơn");
  await expect(section(page).getByLabel("Điều kiện lọc dòng")).toHaveAttribute("data-value", "PREFIX_IN");
  await expect(excel(page).getByText(/nhập 1–50 tiền tố/)).toBeVisible();
  await section(page).getByLabel("Tiền tố cần giữ").fill("HD, CHHD");

  // "có giá trị" needs no prefix; back to "bắt đầu bằng" keeps the typed ones.
  await pick(page, section(page).getByLabel("Điều kiện lọc dòng"), "có giá trị");
  await expect(section(page).getByLabel("Tiền tố cần giữ")).toHaveCount(0);
  await pick(page, section(page).getByLabel("Điều kiện lọc dòng"), "bắt đầu bằng");
  await expect(section(page).getByLabel("Tiền tố cần giữ")).toHaveValue("HD, CHHD");

  await excel(page).getByRole("button", { name: "Lưu phiên bản mới" }).click();
  await expect(page.getByText(/Đã lưu khai báo cột “Hóa đơn có dòng tổng” v1/)).toBeVisible();

  // Reopened: the filter is kept as saved; then turned off into v2.
  await page.getByRole("button", { name: "Khai báo cột…" }).click();
  await expect(toggle(page)).toBeChecked();
  await expect(section(page).getByLabel("Cột lọc dòng")).toHaveAttribute("data-value", "ma_hoa_don");
  await expect(section(page).getByLabel("Tiền tố cần giữ")).toHaveValue("HD, CHHD");
  await toggle(page).uncheck();
  await expect(section(page).getByLabel("Cột lọc dòng")).toHaveCount(0);
  await excel(page).getByRole("button", { name: "Lưu phiên bản mới" }).click();
  await expect(page.getByText(/Đã lưu khai báo cột “Hóa đơn có dòng tổng” v2/)).toBeVisible();
  await page.getByRole("button", { name: "Khai báo cột…" }).click();
  await expect(toggle(page)).not.toBeChecked();
});

test("the end-of-day preview lists the rows the filter leaves out, with positions", async ({ page }) => {
  await newFileStep(page, "Báo cáo lọc HD", "BCHD");
  await excel(page).getByRole("radio", { name: /Báo cáo cuối ngày KiotViet/ }).check();
  await toggle(page).check();
  await pick(page, section(page).getByLabel("Cột lọc dòng"), "Mã chứng từ");
  await section(page).getByLabel("Tiền tố cần giữ").fill("HD");

  await chooseFile(page, "Chọn tệp Excel…");
  await expect(
    excel(page).getByText(/2 dòng không thỏa điều kiện “Chỉ giữ dòng” nên không đưa vào đối soát\. \(dòng 6, 9\)/),
  ).toBeVisible();

  // Turned off, a new read lists no filtered rows.
  await toggle(page).uncheck();
  await chooseFile(page, "Chọn tệp khác…");
  await expect(excel(page).getByText(/Chỉ giữ dòng” nên không đưa vào đối soát/)).toHaveCount(0);
  await expect(excel(page).getByText(/dòng tổng của phần hóa đơn/)).toBeVisible();
});
