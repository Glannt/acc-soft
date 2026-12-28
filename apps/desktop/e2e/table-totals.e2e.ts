import { expect, test } from "@playwright/test";
import { openWorkflowScreen, startEditing } from "./open";

// CR-034: the "Tính tổng" step on the sample workflow: wired from a Tệp Excel,
// its totals chosen in its dialog (Tiền / Số lượng columns only), then shown
// in words in the inspector. The core sums them when the workflow runs.

test("a Tính tổng step takes the totals chosen in its dialog", async ({ page }) => {
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await startEditing(page);
  await page.getByRole("button", { name: "Thêm bước Tính tổng" }).click();
  const diagram = page.getByRole("group", { name: "Sơ đồ đang sửa" });
  const totals = diagram.getByRole("button", { name: /^Tính tổng/ });
  const inspector = page.getByRole("complementary", { name: "Thuộc tính" });
  await totals.click();
  await expect(inspector.getByText(/Nối một Tệp Excel/)).toBeVisible();

  // Wire the first Tệp Excel to the step's left input, from the Excel step's panel.
  await diagram.getByRole("button", { name: /^Lấy một tệp Excel/ }).first().click();
  const connect = inspector.getByRole("combobox", { name: /^Nối .* tới$/ }).first();
  await connect.click();
  await page.getByRole("listbox").getByRole("option", { name: /Tính tổng/ }).first().click();
  await inspector.getByRole("button", { name: "Nối", exact: true }).first().click();
  await totals.click();
  await expect(inspector.getByText("Chưa có tổng nào.")).toBeVisible();

  await inspector.getByRole("button", { name: "Chọn các tổng…" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("button", { name: "Lưu", exact: true })).toBeDisabled();
  await dialog.getByLabel("Tên tổng 1").fill("Tổng tiền hàng");
  const column = dialog.getByRole("combobox", { name: "Cột 1 của tổng 1" });
  await column.click();
  const options = page.getByRole("listbox").getByRole("option");
  // Only Tiền / Số lượng columns are offered.
  await expect(options.filter({ hasText: "Mã hóa đơn" })).toHaveCount(0);
  await options.nth(1).click();
  await dialog.getByRole("button", { name: "Thêm tổng" }).click();
  await dialog.getByLabel("Tên tổng 2").fill("tổng tiền hàng");
  await expect(dialog.getByText(/trùng tên với tổng khác/)).toBeVisible();
  await dialog.getByLabel("Tên tổng 2").fill("Tổng thứ hai");
  await dialog.getByRole("combobox", { name: "Cột 1 của tổng 2" }).click();
  await options.nth(1).click();
  await dialog.getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(inspector.getByText("2 tổng: Tổng tiền hàng, Tổng thứ hai.")).toBeVisible();
});
