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

  const results = page.getByRole("region", { name: "Bảng đối soát" });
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

  // Owner, 29/12/2026: one table of what is wrong, by step; one of what passed.
  const outcome = page.getByRole("region", { name: "Kết quả lần chạy" }).first();
  await expect(outcome.getByRole("tab", { name: "Lỗi (2)" })).toHaveAttribute("aria-selected", "true");
  const wrong = outcome.getByRole("row", { name: /^Mở chi tiết/ });
  await expect(wrong).toHaveCount(2);
  await expect(wrong.first()).toContainText("Kiểm tra điều kiện · ");
  await outcome.getByRole("tab", { name: "Đạt (1)" }).click();
  await expect(outcome.getByRole("cell", { name: "HD1" })).toBeVisible();
  // Neither wrong nor passed: named, never lost.
  await outcome.getByRole("tab", { name: "Chưa kết luận (3)" }).click();
  await expect(outcome.getByRole("cell", { name: "CHHD9" })).toBeVisible();
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/kq-trang-tong.png` });

  // A step picked on the diagram shows its own result only.
  const stage = page.locator(".wf-run-stage");
  await stage.getByRole("button", { name: /^Kiểm tra điều kiện/ }).first().click();
  await expect(page.locator(".wf-run-step-detail")).toBeVisible();
  await expect(outcome.getByRole("tab", { name: "Lỗi (1)" })).toBeVisible();
  await expect(table).toHaveCount(0);
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/kq-trang-buoc.png` });
  await stage.getByRole("button", { name: /^Đối soát hai bảng/ }).click();
  await expect(table).toBeVisible();
  await stage.getByRole("button", { name: /^Lấy một tệp Excel/ }).first().click();
  await expect(outcome).toHaveCount(0);
  await expect(table).toHaveCount(0);
  await page.getByRole("button", { name: "Đóng chi tiết bước" }).click();
  await expect(outcome.getByRole("tab", { name: "Lỗi (2)" })).toBeVisible();
});

test("the run dialog ends with Lỗi, Đạt and the reconciliation table; a step's result is behind its node", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("acc-soft.mock.results", "1"));
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await page.getByRole("button", { name: /^Chạy v\d+…$/ }).click();
  const dialog = page.getByRole("dialog").filter({ hasText: "Chạy quy trình" });
  await sampleFile(page, dialog.getByRole("button", { name: "Chọn tệp…" }).first(), "HDCT.xlsx");
  await dialog.getByRole("button", { name: "Chạy", exact: true }).click();
  const last = dialog.getByRole("region", { name: "Kết quả đang xem" });
  await expect(last.getByRole("tab")).toHaveText(["Lỗi (2)", "Đạt (1)", "Chưa kết luận (3)"]);
  await expect(last.getByRole("table")).toHaveCount(2);
  const wrong = last.getByRole("table", { name: "Lỗi của lần chạy, theo bước" });
  await expect(wrong.getByRole("row")).toHaveCount(3);
  await expect(wrong.getByRole("cell", { name: /^Kiểm tra điều kiện · / })).toHaveCount(2);
  // Owner, 30/12/2026: a narrow STT first; the code and its rows in columns of their own.
  await expect(wrong.getByRole("columnheader")).toHaveText(["#STT", "Bước", "Mức", "Mã chứng từ", "Dòng", "Nội dung", "Nguồn"]);
  const firstWrong = wrong.getByRole("row").nth(1).getByRole("cell");
  await expect(firstWrong.nth(0)).toHaveText("1");
  await expect(firstWrong.nth(3)).toHaveText("HD2");
  await expect(firstWrong.nth(4)).toHaveText("Tất cả");
  await expect(wrong.getByRole("row").nth(2).getByRole("cell").nth(4)).toHaveText("4");
  // As wide for 1 as for 100, about 3 px free on each side; wider only from 1.000.
  const fit = (text: string, wide = false) =>
    firstWrong.nth(0).evaluate(
      (cell, [value, big]) => {
        const old = cell.textContent;
        cell.textContent = value as string;
        cell.toggleAttribute("data-wide", big as boolean);
        const range = document.createRange();
        range.selectNodeContents(cell);
        const [box, ink] = [cell.getBoundingClientRect(), range.getBoundingClientRect()];
        const next = cell.nextElementSibling!;
        const got = { width: box.width, left: ink.left - box.left, right: box.right - ink.right, sticks: parseFloat(getComputedStyle(next).left) };
        cell.textContent = old;
        cell.removeAttribute("data-wide");
        return got;
      },
      [text, wide] as const,
    );
  const [one, hundred, most] = [await fit("1"), await fit("100"), await fit("99.999", true)];
  expect(one.width).toBe(hundred.width);
  for (const cell of [hundred, most]) {
    expect(Math.min(cell.left, cell.right)).toBeGreaterThanOrEqual(2.5);
    expect(Math.max(cell.left, cell.right)).toBeLessThanOrEqual(6);
    expect(Math.abs(cell.sticks - cell.width)).toBeLessThanOrEqual(1);
  }
  // By step, when more than one has something to say.
  await last.getByRole("button", { name: "Bộ lọc", exact: true }).first().click();
  const first = (await wrong.getByRole("cell", { name: /^Kiểm tra điều kiện · / }).first().textContent())!;
  await pick(page, page.getByRole("combobox", { name: "Lọc theo bước" }), first);
  await page.keyboard.press("Escape");
  await expect(wrong.getByRole("row")).toHaveCount(2);
  if (process.env.SHOTS) await last.screenshot({ path: `${process.env.SHOTS}/kq-hop.png` });
  await last.getByRole("tab", { name: "Đạt (1)" }).click();
  await expect(last.getByRole("cell", { name: "HD1" }).first()).toBeVisible();
  await expect(last.getByTestId("run-reconcile")).toBeVisible();
});
