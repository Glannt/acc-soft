import { expect, test, type Locator, type Page } from "@playwright/test";
import { openWorkflowScreen, startNewWorkflow } from "./open";

// WF-088 (CR-004 §4.2, P-2): "Chỉ giữ dòng" in the Tệp Excel modal, on the
// browser preview. Which rows are left out is the Rust core's; the preview
// lists sample positions only.

const excel = (page: Page) => page.getByRole("dialog", { name: /Lấy một tệp Excel/ });
// CR-032: the funnel is a stock shadcn Popover, portalled outside the dialog.
const section = (page: Page) => page.getByRole("region", { name: "Bộ lọc dòng" });
// Owner 11/12/2026: the row filter sits in the funnel of the column table, a switch turns it on.
const onOff = (page: Page) => section(page).getByRole("switch", { name: "Chỉ giữ một loại dòng" });
async function openFilter(page: Page) {
  if (!(await section(page).isVisible())) {
    await excel(page).getByRole("button", { name: /^Bộ lọc/ }).click();
  }
  await expect(section(page)).toBeVisible();
}
async function turnOn(page: Page) {
  await openFilter(page);
  await onOff(page).click();
}
async function turnOff(page: Page) {
  await openFilter(page);
  await onOff(page).click();
}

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
  await page.getByRole("button", { name: "Thêm bước Lấy một tệp Excel" }).click();
  // CR-019: a new step waits on the canvas; picking it opens its dialog.
  await page.getByRole("group", { name: "Sơ đồ đang sửa" }).getByRole("button", { name: /^Lấy một tệp Excel/ }).click();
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

  await openFilter(page);
  await expect(onOff(page)).not.toBeChecked();
  await turnOn(page);
  await expect(onOff(page)).toBeChecked();
  await expect(excel(page).getByRole("button", { name: "Bộ lọc (1 đang bật)" })).toBeVisible();
  await expect(excel(page).getByText(/Bộ lọc dòng: chọn cột\./)).toBeVisible();
  await expect(excel(page).getByRole("button", { name: "Lưu", exact: true })).toBeDisabled();

  await pick(page, section(page).getByLabel("Cột lọc dòng"), "Mã hóa đơn");
  await expect(section(page).getByLabel("Điều kiện lọc dòng")).toHaveAttribute("data-value", "PREFIX_IN");
  await expect(excel(page).getByText(/nhập 1–50 tiền tố/)).toBeVisible();
  await section(page).getByLabel("Tiền tố cần giữ").fill("HD, CHHD");
  // Tried on the sample file picked above: rows left out, by position.
  await section(page).getByRole("button", { name: "Thử trên tệp mẫu" }).click();
  await expect(section(page).getByRole("status")).toHaveText(/bỏ 2 dòng \(dòng 6, 9\)/);

  // "có giá trị" needs no prefix; back to "bắt đầu bằng" keeps the typed ones.
  await pick(page, section(page).getByLabel("Điều kiện lọc dòng"), "có giá trị");
  await expect(section(page).getByLabel("Tiền tố cần giữ")).toHaveCount(0);
  await pick(page, section(page).getByLabel("Điều kiện lọc dòng"), "bắt đầu bằng");
  await expect(section(page).getByLabel("Tiền tố cần giữ")).toHaveValue("HD, CHHD");

  await excel(page).getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(page.getByText(/Đã lưu khai báo cột “Hóa đơn có dòng tổng” v1/)).toBeVisible();

  // Reopened: the filter is kept as saved; then turned off into v2.
  await page.getByRole("button", { name: "Khai báo cột…" }).click();
  await openFilter(page);
  await expect(onOff(page)).toBeChecked();
  await expect(section(page).getByLabel("Cột lọc dòng")).toHaveAttribute("data-value", "ma_hoa_don");
  await expect(section(page).getByLabel("Tiền tố cần giữ")).toHaveValue("HD, CHHD");
  await turnOff(page);
  await expect(section(page).getByLabel("Cột lọc dòng")).toHaveCount(0);
  await excel(page).getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(page.getByText(/Đã lưu khai báo cột “Hóa đơn có dòng tổng” v1/)).toBeVisible();
  await page.getByRole("button", { name: "Khai báo cột…" }).click();
  await openFilter(page);
  await expect(onOff(page)).not.toBeChecked();
});

test("the end-of-day preview lists the rows the filter leaves out, with positions", async ({ page }) => {
  await newFileStep(page, "Báo cáo lọc HD", "BCHD");
  await excel(page).getByRole("radio", { name: /Báo cáo cuối ngày KiotViet/ }).check();
  // CR-038: the row filter sits in the "Chứng từ" tab of the second page.
  await excel(page).getByRole("button", { name: "Tiếp: các bảng của báo cáo" }).click();
  await turnOn(page);
  await pick(page, section(page).getByLabel("Cột lọc dòng"), "Mã chứng từ");
  await section(page).getByLabel("Tiền tố cần giữ").fill("HD");
  // The open funnel covers the file bar; Esc closes it, the filter is kept.
  await page.keyboard.press("Escape");

  await chooseFile(page, "Chọn tệp Excel…");
  await expect(
    excel(page).getByText(/2 dòng không thỏa điều kiện “Chỉ giữ dòng” nên không đưa vào đối soát\. \(dòng 6, 9\)/),
  ).toBeVisible();

  // Turned off, a new read lists no filtered rows.
  await turnOff(page);
  await page.keyboard.press("Escape");
  await chooseFile(page, "Chọn tệp khác…");
  await expect(excel(page).getByText(/Chỉ giữ dòng” nên không đưa vào đối soát/)).toHaveCount(0);
  await expect(excel(page).getByText(/không thuộc bảng nào đang dùng/)).toBeVisible();
});
