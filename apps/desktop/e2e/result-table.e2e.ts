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

// The Đối soát dialog lost its sample-file preview (owner 15/12/2026, commit 9cca1f0); its
// result table is still checked below on a stored run.

test("a stored run shows its result table and its checks by order on Quy trình", async ({ page }) => {
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  // CR-035: runs open from Lịch sử, not from the canvas.
  await page.getByRole("tab", { name: "Lịch sử" }).click();
  await page.getByRole("button", { name: /^Mở lần chạy/ }).first().click();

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
