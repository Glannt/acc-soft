import { expect, test } from "@playwright/test";
import { openWorkflowScreen } from "./open";

// CR-027: the "Gom nhóm" step on the sample workflow (HDCT grouped by invoice
// before the reconcile and the per-order SALE check).

test("a Gom nhóm step says how it groups and edits each column's way", async ({ page }) => {
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await page.getByRole("button", { name: "Sửa" }).click();
  const canvas = page.getByRole("group", { name: "Sơ đồ đang sửa" });
  await canvas.getByRole("button", { name: "Gom nhóm", exact: true }).first().focus();
  const inspector = page.getByRole("complementary", { name: "Thuộc tính" });
  await expect(inspector.getByText(/^Nhóm theo ma_hoa_don; lấy \d+ cột\.$/)).toBeVisible();

  await inspector.getByRole("button", { name: "Chọn cách gom…" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByText(/HD300381/)).toBeVisible();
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
  await expect(dialog.getByText("Chọn 1–3 cột “Nhóm theo”.")).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Lưu", exact: true })).toBeDisabled();
  await dialog.getByRole("button", { name: "Hủy" }).click();
  await expect(inspector.getByText(/^Nhóm theo ma_hoa_don/)).toBeVisible();
});
