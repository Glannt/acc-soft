import { expect, test, type Locator, type Page } from "@playwright/test";

// WF-105 (CR-008 §4.4, phần B): "Kiểm tra theo mã nhân viên" in the Kiểm tra
// editor, on the browser preview, over the seeded end-of-day report. Rows of
// prefixes are added, edited and removed; the unmatched checkbox has its own
// severity. Results and validation are the Rust core's.

const settings = (page: Page) => page.getByRole("dialog", { name: "Bộ tiêu chí kiểm tra" });
const prefixRows = (page: Page) => settings(page).getByTestId("prefix-row");

/** The house Select opens its own list; pick like a user does. */
async function pick(page: Page, select: Locator, option: string | RegExp) {
  // Scroll first and let the scroll event fire: a scroll arriving after the list opens closes it.
  await select.scrollIntoViewIfNeeded();
  await page.evaluate(() => new Promise(requestAnimationFrame));
  await select.click();
  await page
    .getByRole("listbox")
    .getByRole("option", { name: option, ...(typeof option === "string" ? { exact: true } : {}) })
    .click();
}

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Quy trình", exact: true })).toBeVisible();
  await expect(page.locator("option", { hasText: "Đối soát theo đơn (HDCT ↔ BC)" })).toHaveCount(1);
  await page.getByRole("button", { name: /Người dùng cục bộ/ }).click();
  await page.getByRole("menuitem", { name: "Cài đặt" }).click();
  await page.getByRole("button", { name: /Bộ tiêu chí kiểm tra/ }).click();
  await expect(settings(page)).toBeVisible();
  await pick(
    page,
    settings(page).getByRole("combobox", { name: "Tệp Excel", exact: true }),
    /^Báo cáo cuối ngày \(hóa đơn\) \(BC\)/,
  );
});

test("adds DT- and DN- rows, removes one, sets the unmatched report and saves", async ({ page }) => {
  const s = settings(page);
  const footer = s.locator(".wf-modal-foot");
  await s.getByRole("radio", { name: /Kiểm tra theo mã nhân viên/ }).check();
  await expect(s.getByRole("heading", { name: "Kiểm tra theo mã nhân viên" })).toBeVisible();
  await expect(s.getByRole("button", { name: "Thêm tiêu chí" })).toHaveCount(0);
  await s.getByLabel("Tên bộ tiêu chí").fill("Loại đơn theo mã nhân viên");
  await expect(footer).toContainText("Chọn cột nhân viên");
  await expect(footer).toContainText("Thêm ít nhất một dòng mẫu.");

  await pick(page, s.getByLabel("Cột nhân viên"), "Nhân viên");
  await expect(s.getByLabel("Cột nhân viên")).toHaveValue("staff_name");

  // Three rows: DT-, DN-, and one to remove.
  for (let i = 0; i < 3; i += 1) {
    await s.getByRole("button", { name: "+ Thêm dòng" }).click();
  }
  await expect(prefixRows(page)).toHaveCount(3);
  await s.getByLabel("Mẫu dòng 1").fill("DT-");
  await pick(page, s.getByLabel("Cột phải khác 0 dòng 1"), "Ghi nợ");
  await pick(page, s.getByLabel("Cột phải bằng 0 dòng 1"), "Thực thu");
  await pick(page, s.getByLabel("Mức độ dòng 1"), "Cảnh báo");
  await s.getByLabel("Mẫu dòng 2").fill("DN-");
  await pick(page, s.getByLabel("Cột phải khác 0 dòng 2"), "Thực thu");
  await pick(page, s.getByLabel("Cột phải bằng 0 dòng 2"), "Thực thu");
  await expect(footer).toContainText("Dòng mẫu 2: hai cột cần khác nhau.");
  await pick(page, s.getByLabel("Cột phải bằng 0 dòng 2"), "Ghi nợ");
  await pick(page, s.getByLabel("Mức độ dòng 2"), "Lỗi");
  await s.getByLabel("Mẫu dòng 3").fill("dt-hn");
  await expect(footer).toContainText("Dòng mẫu 3: mẫu “dt-hn” chồng với mẫu khác");

  await s.getByRole("button", { name: "Bỏ dòng mẫu 3" }).click();
  await expect(prefixRows(page)).toHaveCount(2);
  await expect(s.getByLabel("Mẫu dòng 1")).toHaveValue("DT-");
  await expect(s.getByLabel("Mẫu dòng 2")).toHaveValue("DN-");
  await expect(s.getByLabel("Mức độ dòng 1")).toHaveValue("WARNING");
  await expect(s.getByLabel("Mức độ dòng 2")).toHaveValue("ERROR");

  // Unmatched: on by default at Thông tin; its severity can change; off hides it.
  const unmatched = s.getByRole("checkbox", { name: /Đơn không khớp mẫu nào/ });
  await expect(unmatched).toBeChecked();
  await expect(s.getByLabel("Mức độ Chưa xác định loại")).toHaveValue("INFO");
  await pick(page, s.getByLabel("Mức độ Chưa xác định loại"), "Cảnh báo");
  await expect(s.getByLabel("Mức độ Chưa xác định loại")).toHaveValue("WARNING");
  await unmatched.uncheck();
  await expect(s.getByLabel("Mức độ Chưa xác định loại")).toHaveCount(0);
  await unmatched.check();
  await expect(s.getByLabel("Mức độ Chưa xác định loại")).toHaveValue("WARNING");
  await expect(footer).toContainText("Mỗi lần lưu là một phiên bản mới.");

  // The preview shows a column per compiled rule.
  const chooser = page.waitForEvent("filechooser");
  await s.getByRole("button", { name: /^Tệp mẫu BC/ }).click();
  await (
    await chooser
  ).setFiles({ name: "BAO CAO.xlsx", mimeType: "application/octet-stream", buffer: Buffer.from("") });
  await s.getByRole("button", { name: "Xem kết quả" }).click();
  await expect(s.getByRole("columnheader", { name: "Luật m1" })).toBeVisible();
  await expect(s.getByRole("columnheader", { name: "Luật chua_xac_dinh" })).toBeVisible();

  await s.getByRole("button", { name: "Lưu phiên bản mới" }).click();
  await expect(s.getByText(/Đã lưu bộ tiêu chí “loai_don_theo_ma_nhan_vien” v1/)).toBeVisible();

  // Reopened, the saved set is a table again.
  await pick(page, s.getByRole("combobox", { name: "Bộ tiêu chí", exact: true }), /^Loại đơn theo mã nhân viên · v1/);
  await expect(s.getByRole("radio", { name: /Kiểm tra theo mã nhân viên/ })).toBeChecked();
  await expect(prefixRows(page)).toHaveCount(2);
  await expect(s.getByLabel("Cột phải khác 0 dòng 1")).toHaveValue("debt_amount");
});
