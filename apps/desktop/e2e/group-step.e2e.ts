import { expect, test } from "@playwright/test";
import { openWorkflowScreen, startEditing } from "./open";

// CR-027: the "Gom nhóm" step on the sample workflow (HDCT grouped by invoice
// before the reconcile and the per-order SALE check).

test("a Gom dòng step says how it groups and edits each column's way", async ({ page }) => {
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await startEditing(page);
  const canvas = page.getByRole("group", { name: "Sơ đồ đang sửa" });
  await canvas.getByRole("button", { name: "Gom dòng", exact: true }).first().focus();
  const inspector = page.getByRole("complementary", { name: "Thuộc tính" });
  await expect(inspector.getByText(/^Nhóm theo ma_hoa_don; lấy \d+ cột\.$/)).toBeVisible();

  await inspector.getByRole("button", { name: "Chọn cách gom…" }).click();
  const dialog = page.getByRole("dialog");
  const way = (column: string) => dialog.getByRole("combobox", { name: `Cách lấy cột ${column}`, exact: true });
  await expect(way("Mã hóa đơn")).toHaveAttribute("data-value", "by");
  // The search narrows the column list; cleared, every column is back.
  const search = dialog.getByRole("searchbox", { name: "Tìm cột" });
  await search.fill("hóa đơn");
  await expect(way("Tên hàng")).toHaveCount(0);
  await expect(way("Mã hóa đơn")).toBeVisible();
  await search.fill("");
  await expect(way("Tên hàng")).toBeVisible();
  // Nothing to group by: the step cannot be kept.
  await way("Mã hóa đơn").click();
  await page.getByRole("listbox").getByRole("option", { name: "Bỏ", exact: true }).click();
  await expect(dialog.getByText("Chọn 1–5 cột “Nhóm theo”.")).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Lưu", exact: true })).toBeDisabled();
  await dialog.getByRole("button", { name: "Hủy" }).click();
  await expect(inspector.getByText(/^Nhóm theo ma_hoa_don/)).toBeVisible();
});

// CR-046 §3.5 (UX-14): one column taken two ways gives two columns, seen
// before a run; the count too.
test("a column can be summed and give its largest value; lines are counted", async ({ page }) => {
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await startEditing(page);
  const canvas = page.getByRole("group", { name: "Sơ đồ đang sửa" });
  await canvas.getByRole("button", { name: "Gom dòng", exact: true }).first().focus();
  const inspector = page.getByRole("complementary", { name: "Thuộc tính" });
  await inspector.getByRole("button", { name: "Chọn cách gom…" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("checkbox", { name: "Lớn nhất của Tổng tiền hàng" }).click();
  await dialog.getByRole("checkbox", { name: "Đếm số dòng" }).click();
  await expect(dialog.getByText(/^Bảng sau bước này:.*Tổng tiền hàng · Tổng tiền hàng \(lớn nhất\).*Số dòng$/)).toBeVisible();
  expect(await dialog.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
  if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
  await dialog.getByRole("button", { name: "Lưu", exact: true }).click();
  await inspector.getByRole("button", { name: "Chọn cách gom…" }).click();
  await expect(dialog.getByRole("checkbox", { name: "Lớn nhất của Tổng tiền hàng" })).toBeChecked();
  await expect(dialog.getByRole("checkbox", { name: "Đếm số dòng" })).toBeChecked();
});
