import { expect, test, type Page } from "@playwright/test";
import { openWorkflowScreen, startEditing } from "./open";

// CR-038: the end-of-day preset gives several tables. The schema dialog has a
// second page with one tab per table, reached and left by icon buttons; a step
// fed by such a file picks its table, and the columns it offers follow that table. Which rows go to which table is the
// Rust core's; the browser preview uses sample counts.

const excel = (page: Page) => page.getByRole("dialog", { name: /Lấy một tệp Excel/ });
const card = (page: Page, name: string) => excel(page).getByRole("region", { name: `Bảng ${name}` });
const tab = (page: Page, name: string) =>
  excel(page).getByRole("tab", { name: new RegExp(`^${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}`) });
const next = (page: Page) => excel(page).getByRole("button", { name: "Tiếp: các bảng của báo cáo" });
const back = (page: Page) => excel(page).getByRole("button", { name: "Quay lại thông tin tệp" });

async function presetDialog(page: Page) {
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await startEditing(page);
  const diagram = page.getByRole("group", { name: "Sơ đồ đang sửa" });
  await diagram.getByRole("button", { name: /^Lấy một tệp Excel/ }).first().click();
  await page.getByRole("button", { name: "Khai báo cột…" }).click();
  await expect(excel(page)).toBeVisible();
  await excel(page).getByRole("radio", { name: /Báo cáo cuối ngày KiotViet/ }).check();
}

test("the preset's tables sit in tabs on a second page; tables and columns turn on and off", async ({ page }) => {
  await presetDialog(page);
  // Page 1: no tables yet, the row filter is not here.
  await expect(excel(page).getByRole("tab")).toHaveCount(0);
  await expect(excel(page).getByText("Lọc dòng của báo cáo")).toHaveCount(0);
  await next(page).click();
  for (const name of [
    "Chứng từ",
    "Tổng toàn bộ",
    "Tổng theo phương thức · Hóa đơn",
    "Tổng theo phương thức · Trả hàng",
  ]) {
    await expect(tab(page, name)).toBeVisible();
  }
  // "Chứng từ" is open first: it holds the row filter, has no row groups and cannot be removed.
  await expect(card(page, "Chứng từ")).toBeVisible();
  await expect(card(page, "Chứng từ").getByText("Lọc dòng của báo cáo")).toBeVisible();
  await expect(card(page, "Chứng từ").getByRole("group", { name: "Nhóm dòng" })).toHaveCount(0);
  await expect(card(page, "Chứng từ").getByRole("button", { name: "Bỏ bảng" })).toHaveCount(0);
  await tab(page, "Tổng toàn bộ").click();
  await expect(card(page, "Tổng toàn bộ").getByText("Lọc dòng của báo cáo")).toHaveCount(0);
  await expect(
    card(page, "Tổng toàn bộ").getByRole("checkbox", { name: "Tổng phần · Hóa đơn" }),
  ).toBeChecked();

  const total = card(page, "Tổng toàn bộ");
  await total.getByRole("switch", { name: "Dùng bảng Tổng toàn bộ" }).click();
  await expect(total.getByRole("switch", { name: "Dùng bảng Tổng toàn bộ" })).not.toBeChecked();
  const nhan = total.getByRole("checkbox", { name: "Dùng cột Nhãn của bảng Tổng toàn bộ" });
  await nhan.uncheck();
  await expect(nhan).not.toBeChecked();

  await excel(page).getByRole("button", { name: "Thêm bảng tổng" }).click();
  // The new table opens in its own tab.
  await expect(card(page, "Bảng tổng mới")).toBeVisible();

  // Reading a sample counts the rows of each table in use.
  const chooser = page.waitForEvent("filechooser");
  await excel(page).getByRole("button", { name: "Chọn tệp Excel…" }).click();
  await (await chooser).setFiles({ name: "BAO CAO.xlsx", mimeType: "application/octet-stream", buffer: Buffer.from("") });
  await tab(page, "Chứng từ").click();
  await expect(card(page, "Chứng từ").getByText("311 dòng")).toBeVisible();
  await tab(page, "Tổng toàn bộ").click();
  await expect(card(page, "Tổng toàn bộ").getByText(/\d+ dòng$/)).toHaveCount(0);

  // Back to page 1: the name is still there; the tables are kept.
  await back(page).click();
  await expect(excel(page).getByLabel("Tên tệp")).toBeVisible();
  await next(page).click();
  await expect(tab(page, "Bảng tổng mới")).toBeVisible();
});

test("a step fed by the preset picks its table; its columns follow the table", async ({ page }) => {
  await presetDialog(page);
  await excel(page).getByLabel("Tên tệp").fill("Báo cáo cuối ngày");
  await excel(page).getByLabel("Mã ngắn").fill("BCN");
  await excel(page).getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(excel(page)).toHaveCount(0);

  await page.getByRole("button", { name: "Thêm bước Tính tổng" }).click();
  const diagram = page.getByRole("group", { name: "Sơ đồ đang sửa" });
  const totals = diagram.getByRole("button", { name: /^Tính tổng/ });
  const inspector = page.getByRole("complementary", { name: "Thuộc tính" });
  await diagram.getByRole("button", { name: /^Lấy một tệp Excel/ }).first().click();
  await inspector.getByRole("combobox", { name: /^Nối .* tới$/ }).first().click();
  await page.getByRole("listbox").getByRole("option", { name: /Tính tổng/ }).first().click();
  await inspector.getByRole("button", { name: "Nối", exact: true }).first().click();
  await totals.click();

  const picker = inspector.getByRole("combobox", { name: "Bảng trái" });
  await expect(picker).toBeVisible();
  // The technical text field is not shown beside the picker.
  await expect(inspector.getByRole("textbox", { name: "Bảng trái" })).toHaveCount(0);
  await picker.click();
  await page.getByRole("listbox").getByRole("option", { name: "Tổng theo phương thức · Hóa đơn" }).click();

  await inspector.getByRole("button", { name: "Chọn các tổng…" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("combobox", { name: "Cột 1 của tổng 1" }).click();
  const options = page.getByRole("listbox").getByRole("option");
  await expect(options.filter({ hasText: "Doanh thu" })).toHaveCount(1);
  await expect(options.filter({ hasText: "Giảm giá" })).toHaveCount(0);
});

test("the payment methods typed are scanned again and kept", async ({ page }) => {
  await presetDialog(page);
  await excel(page).getByLabel("Tên tệp").fill("Báo cáo điểm");
  await excel(page).getByLabel("Mã ngắn").fill("BCD");
  await next(page).click();
  const methods = excel(page).getByLabel("Phương thức thanh toán", { exact: true });
  await expect(methods).toHaveValue("TM, CK, Ví, Thẻ, Khác");
  const chooser = page.waitForEvent("filechooser");
  await excel(page).getByRole("button", { name: "Chọn tệp Excel…" }).click();
  await (await chooser).setFiles({ name: "BAO CAO.xlsx", mimeType: "application/octet-stream", buffer: Buffer.from("") });
  await expect(card(page, "Chứng từ").getByText("311 dòng")).toBeVisible();

  await methods.fill("TM, CK, Điểm");
  await methods.blur();
  // Read again on its own: the counts come back without choosing the file again.
  await expect(card(page, "Chứng từ").getByText("311 dòng")).toBeVisible();

  await excel(page).getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(excel(page)).toHaveCount(0);
  await page.getByRole("button", { name: "Khai báo cột…" }).click();
  await next(page).click();
  await expect(excel(page).getByLabel("Phương thức thanh toán", { exact: true })).toHaveValue("TM, CK, Điểm");
});
