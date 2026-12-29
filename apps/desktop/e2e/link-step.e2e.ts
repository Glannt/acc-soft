import { expect, test, type Locator, type Page } from "@playwright/test";
import { openWorkflowScreen, startEditing } from "./open";

// CR-044 §4, §6: a "Ghép bảng" step on the browser preview. Which rows match is
// the Rust core's; the preview's lines are samples.

const canvas = (page: Page) => page.getByRole("group", { name: "Sơ đồ đang sửa" });
const inspector = (page: Page) => page.getByRole("complementary", { name: "Thuộc tính" });
const link = (page: Page) => page.getByRole("dialog", { name: "Dò và ghép bảng", exact: true });

async function pick(page: Page, select: Locator, option: string | RegExp) {
  await select.scrollIntoViewIfNeeded();
  await page.evaluate(() => new Promise(requestAnimationFrame));
  await select.click();
  await page.getByRole("listbox").getByRole("option", { name: option }).first().click();
}

async function wire(page: Page, file: RegExp, target: RegExp) {
  await canvas(page).getByRole("button", { name: file }).first().focus();
  const row = inspector(page)
    .locator(".wf-port-row")
    .filter({ has: page.getByRole("combobox", { name: "Nối Bảng từ tệp Excel tới", exact: true }) });
  await row.getByRole("combobox").click();
  await page.getByRole("listbox").getByRole("option", { name: target }).last().click();
  await row.getByRole("button", { name: "Nối", exact: true }).click();
}

test.use({ actionTimeout: 5_000 });

test("a link is set up as a sentence, tried on sample files, and its columns reach the next step", async ({ page }) => {
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await startEditing(page);
  await page.getByRole("button", { name: "Thêm bước Dò và ghép bảng" }).click();
  await wire(page, /^Lấy một tệp Excel/, /^Dò và ghép bảng.*[Tt]rái/);
  await expect(link(page)).toHaveCount(0);
  await wire(page, /^Lấy một tệp Excel/, /^Dò và ghép bảng.*[Pp]hải/);

  // With both tables there and no setup yet, the dialog opens by itself.
  const s = link(page);
  await expect(s).toBeVisible();
  await expect(s.getByRole("button", { name: "Lưu", exact: true })).toBeDisabled();
  await s.getByLabel("Tên bảng ghép vào").fill("Đơn khác");
  await pick(page, s.getByRole("combobox", { name: "Cột trái 1", exact: true }), /^Mã/);
  await pick(page, s.getByRole("combobox", { name: "Cột phải 1", exact: true }), /^Mã/);
  await expect(s.getByText("Hợp lệ")).toBeVisible();

  // Taking a column out, renaming one, and filtering to those taken.
  const boxes = s.getByRole("table", { name: "Cột lấy ra của hai bảng" }).getByRole("checkbox");
  const all = await boxes.count();
  await boxes.last().click();
  await s.getByRole("button", { name: "Bộ lọc" }).click();
  await page.getByRole("switch", { name: "Chỉ cột đang lấy" }).click();
  await page.keyboard.press("Escape");
  await expect(boxes).toHaveCount(all - 1);
  await s.getByRole("textbox", { name: /^Tên mới của/ }).first().fill("Mã của tôi");

  // A blank condition stops the save; removing it does not.
  await s.getByRole("button", { name: "Điều kiện", exact: true }).click();
  await expect(s.getByText("Còn ô chọn cột trống.")).toBeVisible();
  await s.getByRole("button", { name: "Bỏ điều kiện 1" }).click();

  // The try on a sample file says why a row is left out.
  await expect(s.getByRole("button", { name: "Ghép thử" })).toBeDisabled();
  const chooser = page.waitForEvent("filechooser");
  await s.getByRole("button", { name: /chọn tệp…$/ }).click();
  await (await chooser).setFiles({ name: "MAU.xlsx", mimeType: "application/octet-stream", buffer: Buffer.from("") });
  await s.getByRole("button", { name: "Ghép thử" }).click();
  await expect(s.getByText(/Loại.*Lệch giờ: sau 12 phút 30 giây/)).toBeVisible();
  await expect(s.getByText("Không có dòng bảng phải nào cùng giá trị ở các cột phải bằng nhau.")).toBeVisible();

  await s.getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(s).toHaveCount(0);
  await expect(inspector(page).getByText("Ghép vào “Đơn khác”.")).toBeVisible();

  // The next step reads the joined columns under their new names.
  await page.getByRole("button", { name: "Thêm bước Lọc dòng, chọn cột" }).click();
  await canvas(page).getByRole("button", { name: /^Dò và ghép bảng/ }).focus();
  const row = inspector(page).locator(".wf-port-row").filter({ has: page.getByRole("combobox", { name: /^Nối .* tới$/ }) }).last();
  await row.getByRole("combobox").click();
  await page.getByRole("listbox").getByRole("option", { name: /^Lọc dòng/ }).last().click();
  await row.getByRole("button", { name: "Nối", exact: true }).click();
  await canvas(page).getByRole("button", { name: /^Lọc dòng/ }).last().focus();
  await inspector(page).getByRole("button", { name: /Chọn cột/ }).click();
  const filter = page.getByRole("dialog", { name: /Chọn cột/ });
  await expect(filter.getByRole("checkbox", { name: "Giữ cột Mã của tôi" })).toBeVisible();
  await expect(filter.getByRole("checkbox", { name: "Giữ cột Đơn khác · Kết quả ghép" })).toBeVisible();
  await expect(filter.getByText(/đi qua bước Dò và ghép bảng/)).toBeVisible();
});
