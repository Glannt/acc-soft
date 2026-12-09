import { expect, test, type Locator, type Page } from "@playwright/test";
import { openWorkflowScreen } from "./open";
import { expectOption } from "./select";

// WF-127 (CR-014 §3–§5): the "Nếu – thì" criteria editor on the browser
// preview. SALE R1–R2 are built on a declared file with two column groups, the
// scenario table is checked, the preview runs, the set is saved; an old set
// opens read-only. Results and validation are the Rust core's.

const excel = (page: Page) => page.getByRole("dialog", { name: /Tệp Excel/ });
const settings = (page: Page) =>
  page.getByRole("dialog", { name: "Bộ tiêu chí kiểm tra" });
const columnRow = (page: Page, label: string) =>
  excel(page)
    .locator("tbody tr")
    .filter({ has: page.getByText(label, { exact: true }) });

/** The house Select opens its own list; pick like a user does. */
async function pick(page: Page, select: Locator, option: string | RegExp) {
  // Scroll first and let the scroll event fire: a scroll arriving after the list opens closes it.
  await select.scrollIntoViewIfNeeded();
  await page.evaluate(() => new Promise(requestAnimationFrame));
  await select.click();
  await page
    .getByRole("listbox")
    .getByRole("option", {
      name: option,
      ...(typeof option === "string" ? { exact: true } : {}),
    })
    .click();
}

async function addGroup(
  page: Page,
  n: number,
  name: string,
  columns: string[],
) {
  await excel(page).getByRole("button", { name: "Thêm nhóm cột" }).click();
  const group = excel(page).getByTestId("column-group").nth(n);
  await group.getByLabel("Tên nhóm cột").fill(name);
  for (const c of columns)
    await group.getByLabel(`Nhóm ${name}: cột ${c}`, { exact: true }).check();
}

async function openSettings(page: Page) {
  await page.getByRole("button", { name: /Người dùng cục bộ/ }).click();
  await page.getByRole("menuitem", { name: "Cài đặt" }).click();
  await page.getByRole("button", { name: /Bộ tiêu chí kiểm tra/ }).click();
  await expect(settings(page)).toBeVisible();
}

test.beforeEach(async ({ page }) => {
  await openWorkflowScreen(page);
  await expect(
    page.getByRole("group", { name: "Quản lý quy trình" }),
  ).toBeVisible();
});

test("builds SALE R1–R2 as “Nếu – thì” rules, checks the scenario table, previews and saves", async ({
  page,
}) => {
  await page.getByRole("button", { name: "Quy trình mới ▾" }).click();
  await page.getByRole("menuitem", { name: /Tạo quy trình mới/ }).click();
  await page.getByLabel("Tên quy trình mới").fill("SALE");
  await page.getByRole("button", { name: "Tạo và mở sơ đồ" }).click();
  await page.getByRole("button", { name: "Danh mục bước" }).click();
  await page.getByRole("button", { name: "Thêm bước Tệp Excel" }).click();
  await excel(page).getByLabel("Tên tệp").fill("Hóa đơn SALE");
  await excel(page).getByLabel("Mã ngắn").fill("HDS");
  const file = page.waitForEvent("filechooser");
  await excel(page).getByRole("button", { name: "Chọn tệp Excel…" }).click();
  await (
    await file
  ).setFiles({
    name: "HOA DON NGAY.xlsx",
    mimeType: "application/octet-stream",
    buffer: Buffer.from(""),
  });
  for (const label of [
    "Mã hóa đơn",
    "Tên hàng",
    "Giảm giá %",
    "Giảm giá",
    "Giảm giá hóa đơn",
  ]) {
    await columnRow(page, label).getByLabel(`Dùng cột ${label}`).check();
  }
  await addGroup(page, 0, "Giảm giá sản phẩm", ["Giảm giá %", "Giảm giá"]);
  await addGroup(page, 1, "Giảm giá hóa đơn", ["Giảm giá hóa đơn"]);
  await excel(page).getByRole("button", { name: "Lưu phiên bản mới" }).click();
  await expect(
    page.getByText(/Đã lưu khai báo cột “Hóa đơn SALE” v1/),
  ).toBeVisible();

  await openSettings(page);
  const s = settings(page);
  await pick(
    page,
    s.getByRole("combobox", { name: "Tệp Excel", exact: true }),
    /^Hóa đơn SALE \(HDS\)/,
  );
  await s.getByLabel("Tên bộ tiêu chí").fill("SALE theo nhóm cột");

  // 1. Criteria: SALE in Tên hàng; each discount group has a value.
  for (let i = 0; i < 3; i += 1)
    await s.getByRole("button", { name: "Thêm tiêu chí" }).click();
  await s.getByLabel("Tên tiêu chí 1", { exact: true }).fill("Sản phẩm SALE");
  await s
    .getByLabel("Tên tiêu chí 2", { exact: true })
    .fill("Có giảm giá sản phẩm");
  await s
    .getByLabel("Tên tiêu chí 3", { exact: true })
    .fill("Có giảm giá hóa đơn");
  await pick(
    page,
    s.getByRole("combobox", { name: "Cột của Sản phẩm SALE", exact: true }),
    /^Tên hàng/,
  );
  await pick(
    page,
    s.getByRole("combobox", { name: "Phép Sản phẩm SALE", exact: true }),
    "chứa từ khóa (nguyên từ)",
  );
  await s.getByLabel("Giá trị Sản phẩm SALE").fill("SALE");
  await pick(
    page,
    s.getByRole("combobox", {
      name: "Cột của Có giảm giá sản phẩm",
      exact: true,
    }),
    "Nhóm cột: Giảm giá sản phẩm · 2 cột",
  );
  // A group offers “có giá trị” / “trống” only.
  const groupTest = s.getByRole("combobox", {
    name: "Phép Có giảm giá sản phẩm",
    exact: true,
  });
  await groupTest.click();
  await expect(page.getByRole("listbox").getByRole("option")).toHaveText([
    "có giá trị",
    "trống",
  ]);
  await page
    .getByRole("listbox")
    .getByRole("option", { name: "có giá trị", exact: true })
    .click();
  await pick(
    page,
    s.getByRole("combobox", {
      name: "Cột của Có giảm giá hóa đơn",
      exact: true,
    }),
    "Nhóm cột: Giảm giá hóa đơn · 1 cột",
  );
  await pick(
    page,
    s.getByRole("combobox", { name: "Phép Có giảm giá hóa đơn", exact: true }),
    "có giá trị",
  );

  // 2. R1: Nếu SALE thì Cấm có giảm giá sản phẩm.
  await s.getByRole("button", { name: "Thêm quy tắc" }).click();
  await s.getByLabel("Tên quy tắc 1", { exact: true }).fill("R1");
  const r1 = s.getByRole("region", { name: "R1" });
  await r1.getByRole("button", { name: "Thêm điều kiện" }).click();
  await pick(
    page,
    r1.getByRole("combobox", { name: "Điều kiện 1 của R1", exact: true }),
    /Sản phẩm SALE$/,
  );
  await pick(
    page,
    r1.getByRole("combobox", {
      name: "Tiêu chí tiếp theo 1 của R1",
      exact: true,
    }),
    /Có giảm giá sản phẩm$/,
  );
  await pick(
    page,
    r1.getByRole("combobox", { name: "Hành động 1 của R1", exact: true }),
    /^Cấm có/,
  );
  await pick(
    page,
    r1.getByRole("combobox", { name: "Mức độ của R1", exact: true }),
    "Cảnh báo",
  );
  await expect(s.locator("footer")).toContainText("R1: chưa nhập câu báo.");
  await r1
    .getByLabel("Câu báo 1 của R1")
    .fill("Sản phẩm SALE có giảm giá trên sản phẩm");

  // The scenario table: SALE and a discount fails, everything else passes.
  await r1.getByText("Bảng tình huống").click();
  const table = r1.getByRole("table", {
    name: "Bảng tình huống: Có giảm giá sản phẩm",
  });
  await expect(table.locator("tbody tr")).toHaveCount(4);
  await expect(table.locator("tbody tr").first()).toContainText("Không đạt");

  // R2 per order: any SALE line forbids an order discount; per-line discount is optional.
  await s.getByLabel("Mã hóa đơn", { exact: true }).check();
  await s.getByRole("button", { name: "Thêm quy tắc" }).click();
  await s.getByLabel("Tên quy tắc 2", { exact: true }).fill("R2");
  const r2 = s.getByRole("region", { name: "R2" });
  await pick(
    page,
    r2.getByRole("combobox", { name: "Xét theo của R2", exact: true }),
    "Từng nhóm",
  );
  await r2.getByRole("button", { name: "Thêm điều kiện" }).click();
  await pick(
    page,
    r2.getByRole("combobox", { name: "Điều kiện 1 của R2", exact: true }),
    /Sản phẩm SALE$/,
  );
  await pick(
    page,
    r2.getByRole("combobox", {
      name: "Dòng của điều kiện 1 · R2",
      exact: true,
    }),
    "ở ít nhất 1 dòng",
  );
  await pick(
    page,
    r2.getByRole("combobox", {
      name: "Tiêu chí tiếp theo 1 của R2",
      exact: true,
    }),
    /Có giảm giá hóa đơn$/,
  );
  await pick(
    page,
    r2.getByRole("combobox", { name: "Hành động 1 của R2", exact: true }),
    /^Cấm có/,
  );
  await r2
    .getByLabel("Câu báo 1 của R2")
    .fill("Đơn có sản phẩm SALE nhưng có giảm giá hóa đơn");
  await pick(
    page,
    r2.getByRole("combobox", { name: "Mức độ của R2", exact: true }),
    "Cảnh báo",
  );
  await expect(s.locator("footer")).toContainText(
    "Mỗi lần lưu là một phiên bản mới.",
  );

  const sample = page.waitForEvent("filechooser");
  await s.getByRole("button", { name: /^Tệp mẫu HDS/ }).click();
  await (
    await sample
  ).setFiles({
    name: "HOA DON NGAY.xlsx",
    mimeType: "application/octet-stream",
    buffer: Buffer.from(""),
  });
  await s.getByRole("button", { name: "Xem kết quả" }).click();
  await expect(s.getByRole("table").last()).toBeVisible();

  await s.getByRole("button", { name: "Lưu phiên bản mới" }).click();
  await expect(
    s.getByText(/Đã lưu bộ tiêu chí “sale_theo_nhom_cot” v1/),
  ).toBeVisible();

  // Reopened, the rules are as saved.
  await pick(
    page,
    s.getByRole("combobox", { name: "Bộ tiêu chí", exact: true }),
    /^SALE theo nhóm cột · v1/,
  );
  await expect(s.getByTestId("rule")).toHaveCount(2);
  await expect(
    s.getByRole("combobox", { name: "Xét theo của R2", exact: true }),
  ).toHaveAttribute("data-value", "GROUP");
  await expect(
    s.getByRole("combobox", { name: "Hành động 1 của R1", exact: true }),
  ).toHaveAttribute("data-value", "FORBID");
});

test("an old criteria set opens read-only and can be rewritten the new way", async ({
  page,
}) => {
  // The seeded workflows load first; the end-of-day report is one of their files.
  await expectOption(
    page,
    page.getByRole("combobox", { name: "Quy trình", exact: true }),
    "Đối soát theo đơn (HDCT ↔ BC)",
  );
  await openSettings(page);
  const s = settings(page);
  await pick(
    page,
    s.getByRole("combobox", { name: "Tệp Excel", exact: true }),
    /^Báo cáo cuối ngày \(hóa đơn\) \(BC\)/,
  );
  await pick(
    page,
    s.getByRole("combobox", { name: "Bộ tiêu chí", exact: true }),
    /^Loại đơn theo mã nhân viên \(WF-105\) · v1/,
  );
  await expect(
    s.getByRole("button", { name: "Lưu phiên bản mới" }),
  ).toBeDisabled();
  await expect(s.getByRole("button", { name: "Thêm quy tắc" })).toHaveCount(0);
  await s.getByRole("button", { name: "Tạo bản mới theo cách mới" }).click();
  await expect(s.getByRole("button", { name: "Thêm quy tắc" })).toBeVisible();
});
