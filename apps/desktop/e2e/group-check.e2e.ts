import { expect, test } from "@playwright/test";
import { openWorkflowScreen, startEditing } from "./open";

// CR-044 §5.2: a "Kiểm tra" step set to judge lines in groups. Judging is the
// Rust core's; this is the setup and what the step says about it.
test("a check step is set to judge groups, and back to lines", async ({ page }) => {
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await startEditing(page);
  const canvas = page.getByRole("group", { name: "Sơ đồ đang sửa" });
  await page.getByRole("button", { name: "Thêm bước Kiểm tra" }).click();
  await canvas.getByRole("button", { name: /^Lấy một tệp Excel/ }).first().focus();
  const inspector = page.getByRole("complementary", { name: "Thuộc tính" });
  const row = inspector
    .locator(".wf-port-row")
    .filter({ has: page.getByRole("combobox", { name: "Nối Bảng từ tệp Excel tới", exact: true }) });
  await row.getByRole("combobox").click();
  await page.getByRole("listbox").getByRole("option", { name: /^Kiểm tra/ }).last().click();
  await row.getByRole("button", { name: "Nối", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: /^Kiểm tra/ });
  await expect(dialog.getByLabel("Xét theo")).toBeVisible();
  const pick = async (label: string, option: string | RegExp) => {
    const select = dialog.getByLabel(label);
    await select.scrollIntoViewIfNeeded();
    await page.evaluate(() => new Promise(requestAnimationFrame));
    await select.click();
    await page.getByRole("listbox").getByRole("option", { name: option }).first().click();
  };
  await pick("Xét theo", "Nhóm dòng");
  await expect(dialog.getByText(/Chọn cột nhóm\./)).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Lưu", exact: true })).toBeDisabled();
  await pick("Các dòng cùng giá trị ở cột", /^Mã/);
  await pick("Nhóm đạt khi", "Ít nhất một dòng đạt");
  await expect(dialog.getByText(/Chọn cột nhóm\./)).toHaveCount(0);
  await pick("Xét theo", "Từng dòng");
  await expect(dialog.getByLabel("Nhóm đạt khi")).toHaveCount(0);
});
