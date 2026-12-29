import { expect, test, type Page } from "@playwright/test";
import { openWorkflowScreen, saveInEditor, startEditing } from "./open";

// CR-048: a run locks the dialog and its choices; looking at a stored run
// hides the dialog, it does not end the batch. The preview's runs are samples.

const WORKFLOW = "Đối soát theo đơn (HDCT ↔ BC)";
const dialogOf = (page: Page) => page.getByRole("dialog").filter({ hasText: "Chạy quy trình" });
const footer = (page: Page) => dialogOf(page).locator(".dialog-foot-note");
const day = (page: Page, date: string) => dialogOf(page).getByRole("row", { name: new RegExp(date) });
const shot = async (page: Page, name: string) => {
  if (process.env.SHOTS) {
    await page.screenshot({ path: `${process.env.SHOTS}/${name}.png` });
  }
};

/** The workflow with both files from folders, its run dialog open, three days ready. */
async function openThreeDays(page: Page, { ms, store }: { ms: number; store: boolean }) {
  await page.addInitScript(
    ([time, always]) => {
      localStorage.setItem("acc-soft.mock.run-ms", time!);
      localStorage.setItem("acc-soft.run.always-save", always!);
    },
    [String(ms), store ? "1" : "0"],
  );
  await openWorkflowScreen(page, WORKFLOW);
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
  const dialog = dialogOf(page);
  for (const button of await dialog.getByRole("button", { name: "Chọn thư mục…" }).all()) {
    await button.click();
    await expect(button).toBeEnabled();
  }
  const pickers = dialog.getByRole("region", { name: "Các ngày trong thư mục" }).getByRole("combobox");
  for (let i = 0; i < (await pickers.count()); i += 1) {
    await pickers.nth(i).click();
    await page.getByRole("listbox").getByRole("option", { name: "mau 3.12.2026.xlsx", exact: true }).click();
  }
  await expect(dialog.getByRole("button", { name: "Chạy 3 ngày" })).toBeEnabled();
}

test("a run locks the choices and the dialog; stopping after a day unlocks them", async ({ page }) => {
  await openThreeDays(page, { ms: 1500, store: false });
  const dialog = dialogOf(page);
  await dialog.getByRole("button", { name: "Chạy 3 ngày" }).click();
  await expect(footer(page)).toHaveText("Đang chạy ngày 01/12/2026 (1/3). Chạy xong mới đổi hoặc đóng được.");
  await shot(page, "khoa-1-dang-chay");
  for (const button of await dialog.getByRole("button", { name: "Chọn thư mục…" }).all()) {
    await expect(button).toBeDisabled();
  }
  await expect(dialog.getByRole("switch", { name: "Lưu khi chạy" })).toBeDisabled();
  await expect(dialog.getByRole("checkbox", { name: "Chạy ngày 02/12/2026" })).toBeDisabled();
  await expect(dialog.getByRole("button", { name: "Đóng", exact: true })).toBeDisabled();
  await expect(dialog.getByRole("button", { name: "Đóng hộp chạy" })).toBeDisabled();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeVisible();

  await dialog.getByRole("button", { name: "Dừng sau ngày này" }).click();
  await expect(dialog.getByRole("button", { name: "Sẽ dừng sau ngày này" })).toBeDisabled();
  await expect(dialog.getByRole("button", { name: "Chạy 3 ngày" })).toBeEnabled();
  await expect(day(page, "01/12/2026").getByRole("button", { name: /^Xem ngày/ })).toBeVisible();
  await expect(day(page, "02/12/2026").getByRole("button", { name: /^Xem ngày/ })).toHaveCount(0);
  await shot(page, "khoa-2-da-dung-mo-khoa");

  // Not stored: closing asks, staying keeps the result.
  await page.keyboard.press("Escape");
  const ask = page.getByRole("alertdialog");
  await expect(ask).toContainText("Kết quả của 1 ngày chưa lưu sẽ mất.");
  await shot(page, "khoa-3-hoi-khi-dong");
  await ask.getByRole("button", { name: "Ở lại" }).click();
  await expect(day(page, "01/12/2026").getByRole("button", { name: /^Xem ngày/ })).toBeVisible();

  // Another folder: the old results go, without a question.
  await dialog.getByRole("button", { name: "Chọn thư mục…" }).first().click();
  await expect(dialog.getByRole("button", { name: /^Xem ngày/ })).toHaveCount(0);
  await dialog.getByRole("button", { name: "Đóng", exact: true }).click();
  await expect(dialog).toHaveCount(0);

  // A closed dialog is over: the next one is empty.
  await page.getByRole("button", { name: /^Chạy v\d+…$/ }).click();
  await expect(dialogOf(page).getByText("Chưa chọn thư mục")).toHaveCount(2);
});

test("looking at a stored run and coming back keeps the dialog, its day and the batch", async ({ page }) => {
  await openThreeDays(page, { ms: 2500, store: true });
  const dialog = dialogOf(page);
  await dialog.getByRole("button", { name: "Chạy 3 ngày" }).click();
  await day(page, "01/12/2026").getByRole("button", { name: /^Xem ngày/ }).click();
  await shot(page, "xem-1-ket-qua-ngay-dau");
  await dialog.getByRole("button", { name: "Xem và xác minh kết quả" }).click();

  // The run page, while the batch goes on.
  await expect(dialog).toHaveCount(0);
  const back = page.getByRole("button", { name: "← Kết quả chạy" });
  await expect(back).toBeVisible();
  await expect(page.getByText(/^Đang chạy ngày 0[23]\/12\/2026 \([23]\/3\)$/)).toBeVisible();
  await expect(page.getByRole("button", { name: "Chạy lại" })).toBeDisabled();
  await shot(page, "xem-2-trang-lan-chay");

  await back.click();
  await expect(dialog).toBeVisible();
  await expect(footer(page)).toContainText("Chạy xong mới đổi hoặc đóng được.");
  await expect(day(page, "01/12/2026")).toHaveAttribute("aria-current", "true");
  await expect(dialog.getByRole("button", { name: "Xem và xác minh kết quả" })).toBeFocused();
  await shot(page, "xem-3-ve-hop-chay");

  // Away again until everything is done; Esc comes back as the button does.
  await dialog.getByRole("button", { name: "Xem và xác minh kết quả" }).click();
  await expect(page.getByText(/^Đang chạy ngày/)).toHaveCount(0, { timeout: 15_000 });
  await page.keyboard.press("Escape");
  await expect(dialog.getByRole("button", { name: /^Xem ngày/ })).toHaveCount(3);
  await expect(day(page, "01/12/2026")).toHaveAttribute("aria-current", "true");
  await shot(page, "xem-4-ca-dot-xong");

  // All stored: it closes at once. A run opened from the history has no dialog to go back to.
  await dialog.getByRole("button", { name: "Đóng", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await page.getByRole("tab", { name: "Lịch sử" }).click();
  await page.getByRole("button", { name: /^Mở lần chạy/ }).first().click();
  await page.getByRole("button", { name: "← Sơ đồ" }).click();
  await expect(page.getByRole("tab", { name: "Lịch sử" })).toHaveAttribute("aria-selected", "true");
  await expect(dialog).toHaveCount(0);
});

test("a result belongs to the day it ran for: another Ngày bán drops it", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-12-23T03:00:00Z"));
  await page.addInitScript(() => localStorage.setItem("acc-soft.mock.run-ms", "1500"));
  await openWorkflowScreen(page, WORKFLOW);
  await page.getByRole("button", { name: /^Chạy v\d+…$/ }).click();
  const dialog = dialogOf(page);
  for (const button of await dialog.getByRole("button", { name: "Chọn tệp…" }).all()) {
    const chooser = page.waitForEvent("filechooser");
    await button.click();
    // Locked while Windows' own window is open.
    await expect(button).toBeDisabled();
    await (await chooser).setFiles({ name: "mau.xlsx", mimeType: "application/octet-stream", buffer: Buffer.from("x") });
    await expect(button).toBeEnabled();
  }
  await dialog.getByRole("button", { name: "Chạy", exact: true }).click();
  // One run: locked as a batch is.
  await expect(footer(page)).toHaveText("Đang chạy. Chạy xong mới đổi hoặc đóng được.");
  await expect(dialog.getByRole("button", { name: "Chọn tệp…" }).first()).toBeDisabled();
  await expect(dialog.getByRole("button", { name: /^Ngày bán/ })).toBeDisabled();
  await page.keyboard.press("Escape");
  const result = dialog.getByRole("group", { name: "Kết quả trên sơ đồ" });
  await expect(result).toBeVisible();
  const field = dialog.getByRole("button", { name: /^Ngày bán/ });
  await field.click();
  await page.locator('[data-slot="calendar"]').getByRole("button", { name: /3 tháng 12/i }).first().click();
  await expect(field).toHaveText("03/12/2026");
  await expect(result).toHaveCount(0);
});

test("Chạy thử in the editor locks as a real run does, and closes without a question", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("acc-soft.mock.run-ms", "1500"));
  await openWorkflowScreen(page, WORKFLOW);
  await startEditing(page);
  await page.getByRole("button", { name: /^Chạy thử/ }).first().click();
  const dialog = page.getByRole("dialog").filter({ hasText: "Bản đang sửa, chưa lưu" });
  const chooser = page.waitForEvent("filechooser");
  await dialog.getByRole("button", { name: "Chọn tệp…" }).first().click();
  await (await chooser).setFiles({ name: "mau.xlsx", mimeType: "application/octet-stream", buffer: Buffer.from("x") });
  await dialog.getByRole("button", { name: "Chạy thử", exact: true }).click();
  await expect(dialog.getByRole("button", { name: "Đóng", exact: true })).toBeDisabled();
  await page.keyboard.press("Escape");
  await expect(dialog.getByRole("group", { name: "Kết quả trên sơ đồ" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
});

test("a run that could not compare every key is not shown as clean", async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem("acc-soft.mock.undecided-keys", localStorage.getItem("test.keys") ?? "3000");
  });
  const runOnce = async () => {
    await openWorkflowScreen(page, WORKFLOW);
    await page.getByRole("button", { name: /^Chạy v\d+…$/ }).click();
    const chooser = page.waitForEvent("filechooser");
    await dialogOf(page).getByRole("button", { name: "Chọn tệp…" }).first().click();
    await (await chooser).setFiles({ name: "mau.xlsx", mimeType: "application/octet-stream", buffer: Buffer.from("x") });
    await dialogOf(page).getByRole("button", { name: "Chạy", exact: true }).click();
    await expect(dialogOf(page).getByRole("group", { name: "Kết quả trên sơ đồ" })).toBeVisible();
  };
  await runOnce();
  await expect(dialogOf(page).getByText("✓ Không phát hiện sai sót")).toHaveCount(0);
  await expect(dialogOf(page).getByRole("list", { name: "Chưa đủ dữ liệu" })).toContainText("3.000 mã chưa đủ dữ liệu để so.");

  await page.evaluate(() => localStorage.setItem("test.keys", "0"));
  await runOnce();
  await expect(dialogOf(page).getByText("✓ Không phát hiện sai sót")).toBeVisible();
});

test("Chạy pressed right after Lưu runs the steps just saved", async ({ page }) => {
  await openWorkflowScreen(page, WORKFLOW);
  await startEditing(page);
  await page.getByRole("group", { name: "Sơ đồ đang sửa" }).getByRole("button", { name: /^Lấy một tệp Excel/ }).first().click();
  await page.getByRole("complementary", { name: "Thuộc tính" }).getByRole("button", { name: "Đổi sang Thư mục Excel" }).click();
  await saveInEditor(page);
  // In the page itself: before the diagram has been loaded again.
  await page.evaluate(
    () =>
      new Promise<void>((done) => {
        const press = () => {
          const run = document.querySelector<HTMLButtonElement>('button[aria-label^="Chạy v"]');
          if (run && !run.disabled) {
            run.click();
            done();
          } else {
            requestAnimationFrame(press);
          }
        };
        press();
      }),
  );
  await expect(dialogOf(page).getByRole("button", { name: "Chọn thư mục…" })).toHaveCount(1);
});
