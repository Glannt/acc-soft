import { expect, test, type Locator, type Page } from "@playwright/test";
import { openWorkflowScreen } from "./open";

// WF-093 (CR-004 §4.6, D-4, P-5): the result table on the browser preview.
// Its tables are stand-ins (synthetic values); the real ones are Rust's.
// Every cell shows a symbol (✓ / ✗ / ?) as well as its colour.

const settings = (page: Page) => page.getByRole("dialog", { name: "Cấu hình đối soát" });

/** The house Select opens its own list; pick like a user does. */
async function pick(page: Page, select: Locator, option: string | RegExp) {
  await select.click();
  await page
    .getByRole("listbox")
    .getByRole("option", { name: option, ...(typeof option === "string" ? { exact: true } : {}) })
    .click();
}

async function sampleFile(page: Page, button: Locator, name: string) {
  const chooser = page.waitForEvent("filechooser");
  await button.click();
  await (await chooser).setFiles({ name, mimeType: "application/octet-stream", buffer: Buffer.from("") });
}

test.beforeEach(async ({ page }) => {
  await openWorkflowScreen(page);
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
});

test("the Đối soát preview shows ✓ / ✗ / ?, filters and source rows", async ({ page }) => {
  await page.getByRole("button", { name: /Người dùng cục bộ/ }).click();
  await page.getByRole("menuitem", { name: "Cài đặt" }).click();
  const dialog = settings(page);
  await pick(page, dialog.getByLabel("Tệp bên trái"), /^Hóa đơn chi tiết \(theo đơn\) \(HDCT\)/);
  await pick(page, dialog.getByLabel("Tệp bên phải"), /^Báo cáo cuối ngày \(hóa đơn\) \(BC\)/);
  await pick(page, dialog.getByLabel("Cột khóa HDCT"), "Mã hóa đơn");
  await pick(page, dialog.getByLabel("Cột khóa BC"), "Mã chứng từ");
  await dialog.locator('input[name="aggregation-left"]').last().check();
  // So từng dòng on BC: a repeated key is reported, not summed.
  await dialog.locator('input[name="aggregation-right"]').first().check();
  await dialog.getByLabel("Tên cấu hình").fill("HDCT ↔ BC bảng kết quả");
  await dialog.getByRole("button", { name: "Thêm phép so", exact: true }).click();
  await sampleFile(page, dialog.getByRole("button", { name: "Tệp mẫu HDCT…" }), "HOA DON NGAY.xlsx");
  await sampleFile(page, dialog.getByRole("button", { name: "Tệp mẫu BC…" }), "BAO CAO CUOI NGAY.xls");
  await dialog.getByRole("button", { name: "Xem bảng đối soát" }).click();

  const rows = dialog.getByTestId("result-row");
  await expect(rows).toHaveCount(5);
  const rowOf = (key: string) => rows.filter({ hasText: key }).first();
  await expect(rowOf("HD1").getByTestId("result-mark")).toContainText("✓");
  await expect(rowOf("HD2").getByTestId("result-mark")).toContainText("✗");
  // The difference as the core gave it: 300 000 − 280 000.
  await expect(rowOf("HD2").getByTestId("result-mark")).toContainText("20.000");
  await expect(rowOf("HD3").getByTestId("result-mark")).toContainText("?");
  // The words are there for screen readers too.
  await expect(rowOf("HD2").getByText("Lệch", { exact: true })).toHaveCount(1);
  await expect(dialog.getByTestId("mismatch-count")).toHaveText("Đơn lệch (có ít nhất một ✗): 1 / 5 mã");

  // The filters sit behind the funnel next to the search box, each a switch.
  await dialog.getByRole("button", { name: "Bộ lọc", exact: true }).first().click();
  const menu = page.getByRole("dialog").last();
  const toggle = (name: string) => menu.getByRole("switch", { name }).click();
  await toggle("Chỉ đơn lệch (1)");
  await expect(rows).toHaveCount(1);
  await expect(rows.first()).toContainText("HD2");
  await expect(dialog.getByRole("button", { name: "Bộ lọc (1 đang bật)" })).toBeVisible();
  await toggle("Chỉ đơn lệch (1)");
  await toggle("Chỉ có ở một tệp (2)");
  await expect(rows).toHaveCount(2);
  await toggle("Chỉ có ở một tệp (2)");
  await toggle("Mã trùng (1)");
  await expect(rows).toHaveCount(1);
  await expect(rows.first()).toContainText("HD4");
  await expect(rows.first()).toContainText("mã lặp");
  await toggle("Mã trùng (1)");
  await page.keyboard.press("Escape");

  // A row opens its source rows on both sides.
  await rowOf("HD2").click();
  await expect(rowOf("HD2")).toHaveAttribute("aria-expanded", "true");
  const sources = dialog.getByTestId("result-sources");
  await expect(sources).toContainText("HDCT: HOA DON NGAY.xlsx · trang Sheet1 · dòng 3");
  await expect(sources).toContainText("BC: BAO CAO CUOI NGAY.xls · trang Sheet1 · dòng 4");
});

test("a stored run shows its result table and its checks by order on Quy trình", async ({ page }) => {
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await page.getByRole("button", { name: /^1\s*Lần chạy/ }).click();
  await page.getByRole("button", { name: /Ngày 03\/12\/2026/ }).click();

  const results = page.getByRole("region", { name: "Bảng kết quả theo đơn" });
  await expect(results).toBeVisible();
  const table = results.getByTestId("run-reconcile");
  await expect(table.getByTestId("mismatch-count")).toHaveText("Đơn lệch (có ít nhất một ✗): 1 / 5 mã");
  const rows = table.getByTestId("result-row");
  await expect(rows).toHaveCount(5);
  // The search box keeps the rows that contain what is typed.
  const search = table.getByRole("searchbox", { name: "Tìm trong bảng kết quả" });
  await search.fill("hd2");
  await expect(rows).toHaveCount(1);
  await expect(rows.first()).toContainText("HD2");
  await search.fill("");
  await expect(rows).toHaveCount(5);
  await table.getByRole("button", { name: "Bộ lọc", exact: true }).click();
  await page.getByRole("switch", { name: "Chỉ đơn lệch (1)" }).click();
  await page.keyboard.press("Escape");
  await expect(rows).toHaveCount(1);
  await expect(rows.first()).toContainText("HD2");
  await rows.first().click();
  await expect(table.getByTestId("result-sources")).toContainText(
    "Hóa đơn chi tiết (theo đơn): HDCT-mau.xlsx · trang Sheet1 · dòng 4",
  );

  // Two checks flagged HD2: one row with both, each with its own words.
  const checks = results.getByTestId("run-checks").getByTestId("check-row");
  await expect(checks).toHaveCount(1);
  await expect(checks.first()).toContainText("✗");
  await expect(checks.first()).toContainText("Đơn lệch giữa HDCT và BC");
  await expect(checks.first()).toContainText("R1 · SALE không giảm giá sản phẩm");
  await checks.first().click();
  await expect(results.getByTestId("run-checks").getByTestId("result-sources")).toContainText(
    "BC-mau.xls · trang EndOfDayDocumentLC · dòng 16",
  );
});
