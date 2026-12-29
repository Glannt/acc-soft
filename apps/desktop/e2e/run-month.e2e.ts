import { expect, test } from "@playwright/test";
import { openWorkflowScreen, saveInEditor, startEditing } from "./open";

// CR-042: a folder per file step runs one day at a time (sample folder of the
// preview), and "Xuất Excel" has its kind of file on tabs and its colours.

const WORKFLOW = "Đối soát theo đơn (HDCT ↔ BC)";

test("a Thư mục Excel step gives one run per day; unclear files wait for the user", async ({ page }) => {
  await openWorkflowScreen(page, WORKFLOW);
  // Both "Tệp Excel" steps become folders, keeping declaration and connections.
  await startEditing(page);
  const diagram = page.getByRole("group", { name: "Sơ đồ đang sửa" });
  const inspector = page.getByRole("complementary", { name: "Thuộc tính" });
  for (let i = 0; i < 2; i += 1) {
    await diagram.getByRole("button", { name: /^Lấy một tệp Excel/ }).first().click();
    await inspector.getByRole("button", { name: "Đổi sang Thư mục Excel" }).click();
    await expect(inspector.getByRole("button", { name: "Đổi sang Tệp Excel" })).toBeVisible();
  }
  await saveInEditor(page);
  await page.getByRole("button", { name: /^Chạy v\d+…$/ }).click();
  const dialog = page.getByRole("dialog");
  const folders = dialog.getByRole("button", { name: "Chọn thư mục…" });
  await expect(folders).toHaveCount(2);
  await expect(dialog.getByRole("button", { name: "Chọn tệp…" })).toHaveCount(0);
  await folders.first().click();
  const days = dialog.getByRole("region", { name: "Các ngày trong thư mục" });
  // Only one step has files: no day runs unless ticked.
  await expect(days.getByRole("checkbox", { name: "Chạy ngày 01/12/2026" })).not.toBeChecked();
  for (let i = 1; i < (await folders.count()); i += 1) {
    await folders.nth(i).click();
  }
  await expect(days.getByRole("checkbox", { name: "Chạy ngày 01/12/2026" })).toBeChecked();
  await expect(days.getByRole("checkbox", { name: "Chạy ngày 03/12/2026" })).toBeDisabled();
  await expect(days.getByText("1 tệp không rõ ngày, không chạy")).toBeVisible();

  const pickers = days.getByRole("combobox");
  for (let i = 0; i < (await pickers.count()); i += 1) {
    await pickers.nth(i).click();
    await page.getByRole("listbox").getByRole("option", { name: "mau 3.12.2026.xlsx", exact: true }).click();
  }
  await days.getByRole("checkbox", { name: "Chạy ngày 02/12/2026" }).click();
  await dialog.getByRole("button", { name: "Chạy 2 ngày" }).click();
  await expect(days.getByRole("button", { name: /^Xem ngày/ })).toHaveCount(2);
  await days.getByRole("button", { name: "Xem ngày 03/12/2026" }).click();
  await expect(dialog.getByRole("group", { name: "Kết quả trên sơ đồ" })).toBeVisible();
});

test("a folder read as one table: pick the column, the range and the files, then one run", async ({ page }) => {
  await openWorkflowScreen(page, WORKFLOW);
  await startEditing(page);
  const diagram = page.getByRole("group", { name: "Sơ đồ đang sửa" });
  const inspector = page.getByRole("complementary", { name: "Thuộc tính" });
  await diagram.getByRole("button", { name: /^Lấy một tệp Excel/ }).first().click();
  await inspector.getByRole("button", { name: "Đổi sang Thư mục Excel" }).click();
  await inspector.getByRole("tab", { name: "Gộp các ngày" }).click();
  await inspector.getByLabel("Cột mã đơn *").click();
  await page.getByRole("listbox").getByRole("option").nth(1).click();
  await saveInEditor(page);
  await page.getByRole("button", { name: /^Chạy v\d+…$/ }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "Chọn thư mục…" }).click();
  // CMB-002: the days and lines of each file, read from the data when asked.
  await dialog.getByRole("button", { name: "Kiểm tra tệp" }).click();
  await dialog.getByText("4/5 tệp đọc được · 01/12/2026 – 03/12/2026 · 160 dòng").click();
  const read = dialog.getByRole("table", { name: /^Các tệp của/ });
  await expect(read.getByRole("row", { name: "mau 1.12.2026.xlsx 01/12/2026 01/12/2026 40" })).toBeVisible();
  await expect(read.getByRole("row", { name: /EndOfDayDocument\.xlsx Không đọc được: Tệp không có dòng tiêu đề/ })).toBeVisible();
  const range = dialog.getByRole("region", { name: /^Khoảng ngày của/ });
  await expect(range.getByText(/gộp 4 tệp thành một bảng/)).toBeVisible();
  await expect(range.getByText(/Tệp trùng ngày nhau: mau 3\.12\.2026 \(1\)\.xlsx và mau 3\.12\.2026\.xlsx/)).toBeVisible();
  await expect(range.getByText(/Không rõ ngày, không đọc: EndOfDayDocument\.xlsx/)).toBeVisible();
  await range.getByText("Các tệp trong khoảng (4)").click();
  await range.getByRole("checkbox", { name: "mau 2.12.2026.xlsx" }).click();
  await expect(range.getByText(/gộp 3 tệp thành một bảng/)).toBeVisible();
  await expect(range.getByText("Không có tệp cho 1 ngày: 02/12/2026.")).toBeVisible();
  // No list of days: it is one run, filed under the last day.
  await expect(dialog.getByRole("region", { name: "Các ngày trong thư mục" })).toHaveCount(0);
  await expect(dialog.getByText("Lần chạy được ghi vào ngày 03/12/2026.")).toBeVisible();
  await dialog.getByRole("button", { name: "Chạy", exact: true }).click();
  await expect(dialog.getByRole("group", { name: "Kết quả trên sơ đồ" })).toBeVisible();
  // CR-046 §3.1: the files not read are named with the result, the gaps first.
  const gaps = dialog.getByRole("list", { name: "Tệp chưa đọc có dữ liệu của lần chạy" });
  await expect(gaps.getByRole("listitem")).toHaveText("mau 2.12.2026.xlsx có dòng của ngày 01/12/2026 nhưng không đọc (bỏ chọn).");
  await dialog.getByText("Tệp không đọc (1)").click();
  await expect(dialog.getByText("EndOfDayDocument.xlsx (không rõ một ngày)")).toBeVisible();
});

test("a Tệp Excel step still takes one file", async ({ page }) => {
  await openWorkflowScreen(page, WORKFLOW);
  await page.getByRole("button", { name: /^Chạy v\d+…$/ }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("button", { name: "Chọn tệp…" })).toHaveCount(2);
  await expect(dialog.getByRole("button", { name: "Chọn thư mục…" })).toHaveCount(0);
  await expect(dialog.getByLabel("Ngày bán")).toBeVisible();
});

test("Xuất Excel: tabs for the kind of file, a name and colours", async ({ page }) => {
  await openWorkflowScreen(page, WORKFLOW);
  await startEditing(page);
  await page.getByRole("button", { name: "Thêm bước Xuất Excel" }).click();
  await page.getByRole("group", { name: "Sơ đồ đang sửa" }).getByRole("button", { name: /^Xuất Excel/ }).click();
  const inspector = page.getByRole("complementary", { name: "Thuộc tính" });
  await expect(inspector.getByRole("tab", { name: "Tệp mới + ghi chú" })).toHaveAttribute("aria-selected", "true");
  await inspector.getByRole("tab", { name: "Tệp đã nạp, tô màu" }).click();
  await expect(inspector.getByText(/Tệp gốc không bị sửa/)).toBeVisible();
  await inspector.getByLabel("Tên tệp").fill("Đã soát");
  await inspector.getByLabel("Màu dòng Lỗi").fill("#ff0000");
  await expect(inspector.getByLabel("Màu dòng Lỗi")).toHaveValue("#ff0000");
  await expect(inspector.getByLabel("Màu dòng Cảnh báo")).toHaveValue(/#ffeb9c/i);
});
