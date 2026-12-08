import { expect, test, type Locator, type Page } from "@playwright/test";
import { expectOption } from "./select";

// WF-111 (CR-010 §4.1, §5.4, §7): "Theo bảng" in the Kiểm tra editor, on the
// browser preview, over the seeded end-of-day report. Rows and columns are
// added and removed, priorities decide the order, a duplicate priority blocks
// saving, a shadowed row is warned, an expression column is built, and an old
// WF-105 prefix table opens as a table. Results and validation are Rust's.

const settings = (page: Page) => page.getByRole("dialog", { name: "Bộ tiêu chí kiểm tra" });
const rows = (page: Page) => settings(page).getByTestId("table-row");
const tableColumns = (page: Page) => settings(page).getByTestId("table-column");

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

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Quy trình", exact: true })).toBeVisible();
  await expectOption(page, page.getByRole("combobox", { name: "Quy trình", exact: true }), "Đối soát theo đơn (HDCT ↔ BC)");
  await page.getByRole("button", { name: /Người dùng cục bộ/ }).click();
  await page.getByRole("menuitem", { name: "Cài đặt" }).click();
  await page.getByRole("button", { name: /Bộ tiêu chí kiểm tra/ }).click();
  await expect(settings(page)).toBeVisible();
  await pick(
    page,
    settings(page).getByRole("combobox", { name: "Tệp Excel", exact: true }),
    /^Báo cáo cuối ngày \(hóa đơn\) \(BC\)/,
  );
});

/** Fills one row: key "bắt đầu" value, then (column, op, value) cells. */
async function fillRow(
  page: Page,
  n: number,
  name: string,
  key: string,
  cells: [number, string, string][],
  severity: string,
) {
  const s = settings(page);
  await s.getByLabel(`Tên dòng ${n}`, { exact: true }).fill(name);
  await s.getByLabel(`Giá trị cột chính dòng ${n}`, { exact: true }).fill(key);
  for (const [column, op, value] of cells) {
    await pick(page, s.getByLabel(`Phép cột điều kiện ${column} dòng ${n}`, { exact: true }), op);
    await s.getByLabel(`Giá trị cột điều kiện ${column} dòng ${n}`, { exact: true }).fill(value);
  }
  await pick(page, s.getByLabel(`Mức độ dòng ${n}`, { exact: true }), severity);
}

test("builds the DT- / DN- table with priorities, warnings and an expression column, then reopens it", async ({
  page,
}) => {
  const s = settings(page);
  const footer = s.locator("footer");
  await s.getByRole("radio", { name: /Theo bảng/ }).check();
  await expect(s.getByRole("heading", { name: "Bảng kiểm tra" })).toBeVisible();
  await expect(s.getByRole("button", { name: "Thêm tiêu chí" })).toHaveCount(0);
  await s.getByLabel("Tên bộ tiêu chí", { exact: true }).fill("Loại đơn theo bảng");
  await expect(footer).toContainText("Chọn cột chính.");
  await expect(footer).toContainText("Cần 1–50 dòng.");

  await pick(page, s.getByLabel("Cột chính", { exact: true }), "Nhân viên");
  for (let i = 0; i < 3; i += 1) {
    await s.getByRole("button", { name: "+ Thêm cột điều kiện" }).click();
  }
  await pick(page, s.getByLabel("Cột điều kiện 1", { exact: true }), "Ghi nợ");
  await pick(page, s.getByLabel("Cột điều kiện 2", { exact: true }), "Thực thu");
  // Column 3 is removed again.
  await s.getByRole("button", { name: "Bỏ cột điều kiện 3" }).click();
  await expect(tableColumns(page)).toHaveCount(2);

  for (let i = 0; i < 3; i += 1) {
    await s.getByRole("button", { name: "+ Thêm dòng" }).click();
  }
  await expect(rows(page)).toHaveCount(3);
  // Suggested priorities leave room to insert rows.
  await expect(s.getByLabel("Ưu tiên dòng 1", { exact: true })).toHaveValue("10");
  await expect(s.getByLabel("Ưu tiên dòng 2", { exact: true })).toHaveValue("20");
  await expect(s.getByLabel("Ưu tiên dòng 3", { exact: true })).toHaveValue("30");

  await fillRow(page, 1, "Đơn ghi nợ", "DT-", [[1, "≠ khác", "0"], [2, "= bằng", "0"]], "Cảnh báo");
  await fillRow(page, 2, "Đơn thu ngay", "DN-", [[2, "≠ khác", "0"], [1, "= bằng", "0"]], "Lỗi");
  await fillRow(page, 3, "Đơn ghi nợ Hà Nội", "dt-hn", [[1, "≠ khác", "0"]], "Thông tin");
  await expect(footer).toContainText("Mỗi lần lưu là một phiên bản mới.");

  // DT- (10) always takes DT-HN… (30) first: warned, saving still allowed.
  const warnings = s.getByTestId("table-warnings");
  await expect(warnings).toContainText("Dòng “Đơn ghi nợ Hà Nội” không bao giờ được dùng");
  await expect(s.getByRole("button", { name: "Lưu phiên bản mới" })).toBeEnabled();

  // A duplicate priority blocks saving; a lower one fixes the order.
  await s.getByLabel("Ưu tiên dòng 3", { exact: true }).fill("10");
  await expect(footer).toContainText("Dòng 3: ưu tiên 10 trùng với dòng 1.");
  await expect(s.getByRole("button", { name: "Lưu phiên bản mới" })).toBeDisabled();
  await s.getByLabel("Ưu tiên dòng 3", { exact: true }).fill("5");
  await expect(footer).toContainText("Mỗi lần lưu là một phiên bản mới.");
  await expect(warnings).toHaveCount(0);

  // Expression column: Thực thu + Ghi nợ = Tổng tiền hàng on DN- rows.
  await s.getByRole("button", { name: "+ Thêm cột điều kiện" }).click();
  await pick(page, s.getByLabel("Loại cột điều kiện 3", { exact: true }), "Biểu thức số");
  await pick(page, s.getByLabel("Vế trái cột điều kiện 3", { exact: true }), "Thực thu");
  await pick(page, s.getByLabel("Phép tính cột điều kiện 3", { exact: true }), "÷");
  await expect(s.getByLabel("Làm tròn cột điều kiện 3", { exact: true })).toHaveAttribute("data-value", "NONE");
  await pick(page, s.getByLabel("Làm tròn cột điều kiện 3", { exact: true }), "Làm tròn xuống");
  await pick(page, s.getByLabel("Làm tròn đến cột điều kiện 3", { exact: true }), "2 chữ số lẻ");
  await pick(page, s.getByLabel("Phép tính cột điều kiện 3", { exact: true }), "+");
  await expect(s.getByLabel("Làm tròn cột điều kiện 3", { exact: true })).toHaveCount(0);
  await pick(page, s.getByLabel("Vế phải cột điều kiện 3", { exact: true }), "Ghi nợ");
  await expect(rows(page).nth(1)).toContainText("Thực thu + Ghi nợ");
  // An expression cell offers comparisons only.
  const exprOp = s.getByLabel("Phép cột điều kiện 3 dòng 2", { exact: true });
  await exprOp.scrollIntoViewIfNeeded();
  await page.evaluate(() => new Promise(requestAnimationFrame));
  await exprOp.click();
  await expect(page.getByRole("listbox").getByRole("option", { name: "có giá trị" })).toHaveCount(0);
  await page.getByRole("listbox").getByRole("option", { name: "= bằng", exact: true }).click();
  await pick(page, s.getByLabel("So với cột điều kiện 3 dòng 2", { exact: true }), "Cột Tổng tiền hàng");
  await expect(s.getByLabel("Giá trị cột điều kiện 3 dòng 2", { exact: true })).toHaveCount(0);
  await expect(footer).toContainText("Mỗi lần lưu là một phiên bản mới.");

  // Removing a row keeps the others as they were.
  await s.getByRole("button", { name: "+ Thêm dòng" }).click();
  await expect(s.getByLabel("Ưu tiên dòng 4", { exact: true })).toHaveValue("30");
  await s.getByRole("button", { name: "Bỏ dòng 4" }).click();
  await expect(rows(page)).toHaveCount(3);

  // The preview shows a column per row rule.
  const chooser = page.waitForEvent("filechooser");
  await s.getByRole("button", { name: /^Tệp mẫu BC/ }).click();
  await (
    await chooser
  ).setFiles({ name: "BAO CAO.xlsx", mimeType: "application/octet-stream", buffer: Buffer.from("") });
  await s.getByRole("button", { name: "Xem kết quả" }).click();
  await expect(s.getByRole("columnheader", { name: "Luật r1" })).toBeVisible();
  await expect(s.getByRole("columnheader", { name: "Luật chua_xac_dinh" })).toBeVisible();

  await s.getByRole("button", { name: "Lưu phiên bản mới" }).click();
  await expect(s.getByText(/Đã lưu bộ tiêu chí “loai_don_theo_bang” v1/)).toBeVisible();

  // Reopened, the saved set is the same table.
  await pick(page, s.getByRole("combobox", { name: "Bộ tiêu chí", exact: true }), /^Loại đơn theo bảng · v1/);
  await expect(s.getByRole("radio", { name: /Theo bảng/ })).toBeChecked();
  await expect(rows(page)).toHaveCount(3);
  await expect(s.getByLabel("Ưu tiên dòng 3", { exact: true })).toHaveValue("5");
  await expect(s.getByLabel("Giá trị cột chính dòng 3", { exact: true })).toHaveValue("dt-hn");
  await expect(s.getByLabel("Loại cột điều kiện 3", { exact: true })).toHaveAttribute("data-value", "EXPR");
  await expect(s.getByLabel("So với cột điều kiện 3 dòng 2", { exact: true })).toHaveAttribute("data-value", "gross_amount");
  await expect(s.getByLabel("Phép cột điều kiện 2 dòng 3", { exact: true })).toHaveAttribute("data-value", "");
});

test("an old WF-105 prefix table opens as a decision table", async ({ page }) => {
  const s = settings(page);
  await pick(
    page,
    s.getByRole("combobox", { name: "Bộ tiêu chí", exact: true }),
    /^Loại đơn theo mã nhân viên \(WF-105\) · v1/,
  );
  await expect(s.getByRole("radio", { name: /Theo bảng/ })).toBeChecked();
  await expect(s.getByLabel("Cột chính", { exact: true })).toHaveAttribute("data-value", "staff_name");
  await expect(rows(page)).toHaveCount(2);
  await expect(s.getByLabel("Ưu tiên dòng 1", { exact: true })).toHaveValue("10");
  await expect(s.getByLabel("Ưu tiên dòng 2", { exact: true })).toHaveValue("20");
  await expect(s.getByLabel("Phép cột chính dòng 1", { exact: true })).toHaveAttribute("data-value", "STARTS_WITH");
  await expect(s.getByLabel("Giá trị cột chính dòng 1", { exact: true })).toHaveValue("DT-");
  // DT-: Ghi nợ ≠ 0 (có giá trị), Thực thu = 0.
  await expect(s.getByLabel("Cột điều kiện 1", { exact: true })).toHaveAttribute("data-value", "debt_amount");
  await expect(s.getByLabel("Phép cột điều kiện 1 dòng 1", { exact: true })).toHaveAttribute("data-value", "HAS_VALUE");
  await expect(s.getByLabel("Phép cột điều kiện 2 dòng 1", { exact: true })).toHaveAttribute("data-value", "CMP_EQ");
  await expect(s.getByLabel("Giá trị cột điều kiện 2 dòng 1", { exact: true })).toHaveValue("0");
  await expect(s.getByLabel("Mức độ dòng 2", { exact: true })).toHaveAttribute("data-value", "ERROR");
  await expect(s.getByLabel("Câu kết quả dòng 1", { exact: true })).toHaveValue(
    "Nhân viên mã DT-: Ghi nợ cần khác 0 và Thực thu cần bằng 0 — cần kiểm tra",
  );
  await expect(s.locator("footer")).toContainText("Mỗi lần lưu là một phiên bản mới.");
  await s.getByTestId("table-row").first().screenshot({ path: process.env.SHOT ?? "test-results/decision-table-row.png" });
});

test("the new text tests work in “Theo luật” too", async ({ page }) => {
  const s = settings(page);
  await expect(s.getByRole("radio", { name: /Theo luật/ })).toBeChecked();
  await s.getByRole("button", { name: "Thêm tiêu chí" }).click();
  await pick(page, s.getByLabel("Cột của tiêu chí c1", { exact: true }), /^Nhân viên/);
  await pick(page, s.getByLabel("Phép tiêu chí c1", { exact: true }), "khớp mẫu (* và ?)");
  await s.getByLabel("Giá trị tiêu chí c1", { exact: true }).fill("DT-??-*");
  await s.getByLabel("Phân biệt hoa thường tiêu chí c1", { exact: true }).check();
  await s.getByLabel("Tên bộ tiêu chí", { exact: true }).fill("Mã nhân viên theo mẫu");
  await s.getByLabel("Biểu thức (VÀ, HOẶC, KHÔNG, dấu ngoặc)").fill("KHÔNG c1");
  await s.getByLabel("Câu thông báo (trung tính)").fill("Mã nhân viên không theo mẫu — cần kiểm tra");
  await expect(s.locator("footer")).toContainText("Mỗi lần lưu là một phiên bản mới.");
  await s.getByRole("button", { name: "Lưu phiên bản mới" }).click();
  await pick(page, s.getByRole("combobox", { name: "Bộ tiêu chí", exact: true }), /^Mã nhân viên theo mẫu · v1/);
  await expect(s.getByLabel("Phép tiêu chí c1", { exact: true })).toHaveAttribute("data-value", "MATCHES");
  await expect(s.getByLabel("Phân biệt hoa thường tiêu chí c1", { exact: true })).toBeChecked();
});
