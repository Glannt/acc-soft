import { expect, test, type Locator, type Page } from "@playwright/test";

// WF-091 (CR-004 §4.5, D-6, P-4): several rules in one criteria set, each with
// its own expression, message and severity, in the Kiểm tra editor on the
// browser preview. The preview keeps definitions in memory; truth values and
// limits are the Rust core's.

const excel = (page: Page) => page.getByRole("dialog", { name: /Tệp Excel/ });
const settings = (page: Page) => page.getByRole("dialog", { name: "Bộ tiêu chí kiểm tra" });
const ruleRows = (page: Page) => settings(page).getByTestId("criteria-rule");

const columnRow = (page: Page, label: string) =>
  excel(page)
    .locator("tbody tr")
    .filter({ has: page.getByText(label, { exact: true }) });

/** The house Select opens its own list; pick like a user does. */
async function pick(page: Page, select: Locator, option: string | RegExp) {
  // Scroll first and let the scroll event fire: a scroll arriving after the list opens closes it.
  await select.scrollIntoViewIfNeeded();
  await page.evaluate(() => new Promise(requestAnimationFrame));
  await select.click();
  await page
    .getByRole("listbox")
    .getByRole("option", { name: option, ...(typeof option === "string" ? { exact: true } : {}) })
    .click();
}

async function declareFile(page: Page) {
  await page.getByRole("button", { name: "Quy trình mới ▾" }).click();
  await page.getByRole("menuitem", { name: /Tạo quy trình mới/ }).click();
  await page.getByLabel("Tên quy trình mới").fill("Nhiều luật");
  await page.getByRole("button", { name: "Tạo và mở sơ đồ" }).click();
  await page.getByRole("button", { name: "Danh mục bước" }).click();
  await page.getByRole("button", { name: "Thêm bước Tệp Excel" }).click();
  await expect(excel(page)).toBeVisible();
  await excel(page).getByLabel("Tên tệp").fill("Hóa đơn nhiều luật");
  await excel(page).getByLabel("Mã ngắn").fill("HDNL");
  const chooser = page.waitForEvent("filechooser");
  await excel(page).getByRole("button", { name: "Chọn tệp Excel…" }).click();
  await (await chooser).setFiles({ name: "HOA DON NGAY.xlsx", mimeType: "application/octet-stream", buffer: Buffer.from("") });
  for (const label of ["Mã hóa đơn", "Tên hàng", "Giảm giá %", "Giảm giá"]) {
    await columnRow(page, label).getByLabel(`Dùng cột ${label}`).check();
  }
  await excel(page).getByRole("button", { name: "Lưu phiên bản mới" }).click();
  await expect(page.getByText(/Đã lưu khai báo cột “Hóa đơn nhiều luật” v1/)).toBeVisible();
}

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Quy trình", exact: true })).toBeVisible();
  await declareFile(page);
  await page.getByRole("button", { name: /Người dùng cục bộ/ }).click();
  await page.getByRole("menuitem", { name: "Cài đặt" }).click();
  await page.getByRole("button", { name: /Bộ tiêu chí kiểm tra/ }).click();
  await expect(settings(page)).toBeVisible();
  await pick(page, settings(page).getByRole("combobox", { name: "Tệp Excel", exact: true }), /^Hóa đơn nhiều luật \(HDNL\)/);
});

test("adds a second rule with its own message and severity, then removes it", async ({ page }) => {
  const s = settings(page);
  for (let i = 0; i < 3; i += 1) {
    await s.getByRole("button", { name: "Thêm tiêu chí" }).click();
  }
  // c1 Tên hàng có từ khóa SALE; c2 Giảm giá có giá trị; c3 Giảm giá % có giá trị.
  await pick(page, s.getByLabel("Cột của tiêu chí c1"), /^Tên hàng/);
  await pick(page, s.getByLabel("Phép tiêu chí c1"), "chứa từ khóa (nguyên từ)");
  await s.getByLabel("Giá trị tiêu chí c1").fill("SALE");
  await pick(page, s.getByLabel("Cột của tiêu chí c2"), /^Giảm giá · Tiền/);
  await pick(page, s.getByLabel("Cột của tiêu chí c3"), /^Giảm giá % · Phần trăm/);

  await s.getByLabel("Tên bộ tiêu chí").fill("SALE và giảm giá");
  await s.getByLabel("Biểu thức (VÀ, HOẶC, KHÔNG, dấu ngoặc)").fill("c1 VÀ c2");
  await s.getByLabel("Câu thông báo (trung tính)").fill("Sản phẩm SALE có giảm giá trên sản phẩm");
  await expect(s.getByText("Biểu thức đúng", { exact: true })).toBeVisible();

  // A second rule: its own expression, message and severity.
  await expect(ruleRows(page)).toHaveCount(0);
  await s.getByRole("button", { name: "Thêm luật" }).click();
  await expect(ruleRows(page)).toHaveCount(1);
  await expect(s.getByLabel("Mã luật r2")).toHaveValue("r2");
  await expect(s.getByText("Luật r1 (biểu thức trên) đúng", { exact: true })).toBeVisible();
  const footer = s.locator("footer");
  await expect(footer).toContainText("Luật r2: chưa đặt tên.");
  await expect(s.getByRole("button", { name: "Lưu phiên bản mới" })).toBeDisabled();

  await s.getByLabel("Tên luật r2").fill("Giảm giá % trên hàng không SALE");
  await s.getByLabel("Biểu thức luật r2").fill("KHÔNG c1 VÀ c3");
  await s.getByLabel("Câu thông báo luật r2").fill("Có gian lận");
  await expect(footer).toContainText("Luật r2: Câu thông báo cần trung tính");
  await s.getByLabel("Câu thông báo luật r2").fill("Hàng không SALE có giảm giá %, cần kiểm tra");
  const severity = s.getByLabel("Mức độ luật r2");
  await pick(page, severity, "Cảnh báo");
  await expect(severity).toHaveAttribute("data-value", "WARNING");
  await expect(footer).toContainText("Mỗi lần lưu là một phiên bản mới.");

  // The preview shows a column per rule.
  const chooser = page.waitForEvent("filechooser");
  await s.getByRole("button", { name: /^Tệp mẫu HDNL/ }).click();
  await (await chooser).setFiles({ name: "HOA DON NGAY.xlsx", mimeType: "application/octet-stream", buffer: Buffer.from("") });
  await s.getByRole("button", { name: "Xem kết quả" }).click();
  await expect(s.getByRole("columnheader", { name: "Luật r1" })).toBeVisible();
  await expect(s.getByRole("columnheader", { name: "Luật r2" })).toBeVisible();

  await s.getByRole("button", { name: "Lưu phiên bản mới" }).click();
  await expect(s.getByText(/Đã lưu bộ tiêu chí “sale_va_giam_gia” v1/)).toBeVisible();

  // Removing the rule goes back to one rule (saved as a plain expression).
  await s.getByRole("button", { name: "Bỏ luật r2" }).click();
  await expect(ruleRows(page)).toHaveCount(0);
  await expect(s.getByText("Biểu thức đúng", { exact: true })).toBeVisible();
  await s.getByRole("button", { name: "Lưu phiên bản mới" }).click();
  await expect(s.getByText(/Đã lưu bộ tiêu chí “sale_va_giam_gia” v2/)).toBeVisible();
});
