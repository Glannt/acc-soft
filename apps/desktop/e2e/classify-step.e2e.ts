import { expect, test, type Locator, type Page } from "@playwright/test";
import { openWorkflowScreen, startEditing } from "./open";

// CR-044 §5 (AC-7): the classes of a "Phân loại" step on the browser preview.
// Which row is of which class is the Rust core's; the preview's counts are samples.

const canvas = (page: Page) => page.getByRole("group", { name: "Sơ đồ đang sửa" });
const inspector = (page: Page) => page.getByRole("complementary", { name: "Thuộc tính" });
const classify = (page: Page) => page.getByRole("dialog", { name: "Phân loại", exact: true });

async function pick(page: Page, select: Locator, option: string | RegExp) {
  await select.scrollIntoViewIfNeeded();
  await page.evaluate(() => new Promise(requestAnimationFrame));
  await select.click();
  await page
    .getByRole("listbox")
    .getByRole("option", { name: option, ...(typeof option === "string" ? { exact: true } : {}) })
    .click();
}

/** Connects an output of the selected step, by its row in the inspector. */
async function wire(page: Page, output: string, target: RegExp) {
  const row = inspector(page).locator(".wf-port-row").filter({ has: page.getByRole("combobox", { name: `Nối ${output} tới`, exact: true }) });
  await row.getByRole("combobox").click();
  await page.getByRole("listbox").getByRole("option", { name: target }).last().click();
  await row.getByRole("button", { name: "Nối", exact: true }).click();
}

async function addCriterion(page: Page, forClass: string, name: string, words: string) {
  await classify(page).getByRole("button", { name: `Tiêu chí mới cho ${forClass}` }).click();
  const c = page.getByRole("dialog", { name: "Thêm tiêu chí" });
  await c.getByLabel("Tên tiêu chí 1", { exact: true }).fill(name);
  await pick(page, c.getByRole("combobox", { name: `Cột của ${name}`, exact: true }), /^Tên hàng/);
  await pick(page, c.getByRole("combobox", { name: `Phép ${name}`, exact: true }), "có chứa");
  await c.getByLabel(`Giá trị ${name}`).fill(words);
  await expect(c.getByRole("combobox", { name: `Ô trống của ${name}` })).toContainText("Chưa đủ dữ liệu");
  await pick(page, c.getByRole("combobox", { name: "Dùng cho" }), "Chỉ bước này");
  await c.getByRole("button", { name: "Thêm", exact: true }).click();
  await expect(c).toHaveCount(0);
}

test.use({ actionTimeout: 5_000 });

test("classes become outputs; rename and reorder keep the wires, deleting a wired class asks", async ({ page }) => {
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await startEditing(page);
  await page.getByRole("button", { name: "Thêm bước Phân loại" }).click();
  await canvas(page).getByRole("button", { name: /^Lấy một tệp Excel/ }).first().focus();
  await wire(page, "Bảng từ tệp Excel", /^Phân loại/);

  // With data to read and no classes yet, the dialog opens by itself.
  const s = classify(page);
  await expect(s).toBeVisible();
  await expect(s.getByRole("button", { name: "Lưu", exact: true })).toBeDisabled();
  await s.getByLabel("Tên cột kết quả").fill("Nhóm hàng");
  await s.getByLabel("Tên loại 1").fill("Nhóm A");
  await addCriterion(page, "Nhóm A", "Có chữ A", "a1, a2");
  await s.getByRole("button", { name: "Thêm loại" }).click();
  await s.getByLabel("Tên loại 2").fill("Nhóm B");
  await addCriterion(page, "Nhóm B", "Có chữ B", "b1");
  await expect(s.getByText("Hợp lệ")).toBeVisible();

  // A sample file: the counts on the cards and beside the file.
  const chooser = page.waitForEvent("filechooser");
  await s.getByRole("button", { name: "Chọn tệp mẫu để đếm thử…" }).click();
  await (await chooser).setFiles({ name: "MAU.xlsx", mimeType: "application/octet-stream", buffer: Buffer.from("") });
  await expect(s.getByRole("region", { name: "Nhóm A" }).getByText("2 dòng")).toBeVisible();
  await expect(s.getByText("Chưa đủ dữ liệu: 1")).toBeVisible();
  await s.getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(s).toHaveCount(0);
  await expect(inspector(page).getByText("Ghi loại vào cột “Nhóm hàng”.")).toBeVisible();

  // Each class is an output; one goes on to a check step.
  await page.getByRole("button", { name: "Thêm bước Kiểm tra" }).click();
  await canvas(page).getByRole("button", { name: /^Phân loại/ }).focus();
  await wire(page, "Nhóm A", /^Kiểm tra.*Bảng từ tệp Excel/);
  const check = page.getByRole("dialog", { name: /^Kiểm tra/ });
  await expect(check).toBeVisible();
  // The class is a column there; a sample file does not have it, so no preview.
  await check.getByRole("tab", { name: "Xem trước" }).click();
  await expect(check.getByText(/đi qua bước Phân loại/)).toBeVisible();
  await check.getByRole("button", { name: "Hủy" }).click();

  // Rename and reorder: the wire stays with its class.
  await canvas(page).getByRole("button", { name: /^Phân loại/ }).focus();
  const linked = (output: string) =>
    inspector(page)
      .locator(".wf-port-row")
      .filter({ has: page.getByRole("combobox", { name: `Nối ${output} tới`, exact: true }) })
      .locator(".wf-link");
  await expect(linked("Nhóm A")).toHaveCount(1);
  await inspector(page).getByRole("button", { name: "Các loại…" }).click();
  await s.getByLabel("Tên loại 1").fill("Nhóm A mới");
  await s.getByRole("button", { name: "Đưa Nhóm A mới xuống" }).click();
  await expect(s.getByLabel("Tên loại 2")).toHaveValue("Nhóm A mới");
  await s.getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(linked("Nhóm A mới")).toHaveCount(1);
  await expect(linked("Nhóm B")).toHaveCount(0);

  // Deleting the wired class asks and names the step; no wire: no question.
  await inspector(page).getByRole("button", { name: "Các loại…" }).click();
  await s.getByRole("button", { name: "Xóa loại Nhóm A mới" }).click();
  const ask = page.getByRole("alertdialog");
  await expect(ask.getByText(/đang nối tới: Kiểm tra/)).toBeVisible();
  await ask.getByRole("button", { name: "Đóng" }).click();
  await expect(s.getByLabel("Tên loại 2")).toHaveValue("Nhóm A mới");
  await s.getByRole("button", { name: "Xóa loại Nhóm B" }).click();
  await expect(ask).toHaveCount(0);
  await expect(s.getByLabel("Tên loại 2")).toHaveCount(0);
  await s.getByRole("button", { name: "Thêm loại" }).click();
  await s.getByRole("button", { name: "Xóa loại Nhóm A mới" }).click();
  await ask.getByRole("button", { name: "Xóa loại" }).click();
  await s.getByLabel("Tên loại 1").fill("Nhóm C");
  await s.getByRole("region", { name: "Nhóm C" }).getByRole("button", { name: "Điều kiện", exact: true }).click();
  await s.getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(s).toHaveCount(0);
  // The new class does not take over the deleted one's wire.
  await expect(linked("Nhóm C")).toHaveCount(0);
});
