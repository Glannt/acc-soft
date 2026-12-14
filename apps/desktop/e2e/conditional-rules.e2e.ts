import { expect, test, type Locator, type Page } from "@playwright/test";
import { openWorkflowScreen, startNewWorkflow } from "./open";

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
  await startNewWorkflow(page);
  await page.getByLabel("Tên quy trình mới").fill("SALE");
  await page.getByRole("button", { name: "Tạo và mở sơ đồ" }).click();
  await page.getByRole("button", { name: "Thêm bước Tệp Excel" }).click();
  // CR-019: a new step waits on the canvas; picking it opens its dialog.
  await page.getByRole("group", { name: "Sơ đồ đang sửa" }).getByRole("button", { name: /^Tệp Excel/ }).click();
  await page.getByRole("button", { name: "Khai báo cột…" }).click();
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
  await excel(page).getByRole("button", { name: "Lưu", exact: true }).click();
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

  // 1. Criteria (CR-023 §3.4: each in its own dialog): SALE in Tên hàng; each discount group has a value.
  const added = (name: string) => page.getByRole("dialog", { name });
  await s.getByRole("button", { name: "Thêm tiêu chí" }).click();
  let c = added("Thêm tiêu chí");
  await c.getByLabel("Tên tiêu chí 1", { exact: true }).fill("Sản phẩm SALE");
  await pick(page, c.getByRole("combobox", { name: "Cột của Sản phẩm SALE", exact: true }), /^Tên hàng/);
  await pick(page, c.getByRole("combobox", { name: "Phép Sản phẩm SALE", exact: true }), "chứa từ khóa (nguyên từ)");
  await c.getByLabel("Giá trị Sản phẩm SALE").fill("SALE");
  await c.getByRole("button", { name: "Thêm", exact: true }).click();
  await expect(c).toHaveCount(0);

  await s.getByRole("button", { name: "Thêm tiêu chí" }).click();
  c = added("Thêm tiêu chí");
  await c.getByLabel("Tên tiêu chí 2", { exact: true }).fill("Có giảm giá sản phẩm");
  await pick(
    page,
    c.getByRole("combobox", { name: "Cột của Có giảm giá sản phẩm", exact: true }),
    /^Giảm giá · /,
  );
  await pick(page, c.getByRole("combobox", { name: "Phép Có giảm giá sản phẩm", exact: true }), "có giá trị");
  await c.getByRole("button", { name: "Thêm", exact: true }).click();

  await s.getByRole("button", { name: "Thêm tiêu chí" }).click();
  c = added("Thêm tiêu chí");
  await c.getByLabel("Tên tiêu chí 3", { exact: true }).fill("Có giảm giá hóa đơn");
  await pick(
    page,
    c.getByRole("combobox", { name: "Cột của Có giảm giá hóa đơn", exact: true }),
    /^Giảm giá hóa đơn · /,
  );
  await pick(page, c.getByRole("combobox", { name: "Phép Có giảm giá hóa đơn", exact: true }), "có giá trị");
  await c.getByRole("button", { name: "Thêm", exact: true }).click();

  // Criteria are plain cards, in no order of priority: no drag, no ↑ / ↓.
  const criteria = s.getByRole("list", { name: "Tiêu chí" });
  await expect(criteria.getByTestId("criterion-card")).toHaveCount(3);
  await expect(criteria.getByTestId("criterion-card").first()).toContainText("Tên hàng · chứa từ khóa (nguyên từ) · SALE");
  await expect(s.getByRole("button", { name: /^Kéo để đổi thứ tự Sản phẩm SALE/ })).toHaveCount(0);

  // 2. Rules: their own list, apart from the criteria.
  await s.getByRole("button", { name: "Thêm quy tắc" }).click();
  let r1 = added("Thêm quy tắc");
  await r1.getByLabel("Tên quy tắc 1", { exact: true }).fill("R1");
  await r1.getByRole("button", { name: "Thêm điều kiện" }).click();
  await pick(page, r1.getByRole("combobox", { name: "Điều kiện 1 của R1", exact: true }), /Sản phẩm SALE$/);
  await pick(page, r1.getByRole("combobox", { name: "Tiêu chí tiếp theo 1 của R1", exact: true }), /Có giảm giá sản phẩm$/);
  await pick(page, r1.getByRole("combobox", { name: "Hành động 1 của R1", exact: true }), /^phải sai/);
  await pick(page, r1.getByRole("combobox", { name: "Mức độ của R1", exact: true }), "Cảnh báo");
  await r1.getByRole("button", { name: "Thêm", exact: true }).click();
  const rules = s.getByRole("list", { name: "Quy tắc" });
  await expect(rules).toContainText("Nếu Sản phẩm SALE đúng thì Có giảm giá sản phẩm phải sai");
  // A rule dialog closed with Đóng adds nothing.
  await s.getByRole("button", { name: "Thêm quy tắc" }).click();
  await added("Thêm quy tắc").getByRole("button", { name: "Đóng" }).click();
  await expect(rules.getByTestId("sortable-card")).toHaveCount(1);
  await expect(s.locator("[data-slot=dialog-footer]")).toContainText("R1: chưa nhập câu báo.");

  // Opened again, the rule is edited and kept with "Lưu".
  await s.getByRole("button", { name: "Mở R1" }).click();
  r1 = added("Sửa quy tắc");
  await r1.getByLabel("Câu báo 1 của R1").fill("Sản phẩm SALE có giảm giá trên sản phẩm");
  // The scenario table: SALE and a discount fails, everything else passes.
  await r1.getByText("Bảng tình huống").click();
  const table = r1.getByRole("table", { name: "Bảng tình huống: Có giảm giá sản phẩm" });
  await expect(table.locator("tbody tr")).toHaveCount(4);
  await expect(table.locator("tbody tr").first()).toContainText("Không đạt");
  // CR-024: one rule, two branches — "Ngược lại thì" has its own criterion.
  await r1.getByRole("button", { name: "Thêm tiêu chí ngược lại thì" }).click();
  await pick(page, r1.getByRole("combobox", { name: "Tiêu chí ngược lại thì 1 của R1", exact: true }), /Có giảm giá hóa đơn$/);
  await pick(page, r1.getByRole("combobox", { name: "Hành động ngược lại thì 1 của R1", exact: true }), /^phải sai/);
  await r1.getByLabel("Câu báo ngược lại thì 1 của R1").fill("Không SALE nhưng có giảm giá hóa đơn");
  await expect(r1.getByRole("table", { name: "Bảng tình huống: ngược lại thì Có giảm giá hóa đơn" })).toBeVisible();
  await r1.getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(rules).toContainText("ngược lại thì Có giảm giá hóa đơn phải sai");

  // CR-027: per order is a "Gom nhóm" step before the check; this set reads lines.
  await expect(s.getByText(/thêm bước Gom nhóm/)).toBeVisible();
  await s.getByRole("button", { name: "Thêm quy tắc" }).click();
  const r2 = added("Thêm quy tắc");
  await r2.getByLabel("Tên quy tắc 2", { exact: true }).fill("R2");
  await r2.getByRole("button", { name: "Thêm điều kiện" }).click();
  await pick(page, r2.getByRole("combobox", { name: "Điều kiện 1 của R2", exact: true }), /Sản phẩm SALE$/);
  await pick(page, r2.getByRole("combobox", { name: "Tiêu chí tiếp theo 1 của R2", exact: true }), /Có giảm giá hóa đơn$/);
  await pick(page, r2.getByRole("combobox", { name: "Hành động 1 của R2", exact: true }), /^phải sai/);
  await r2.getByLabel("Câu báo 1 của R2").fill("Đơn có sản phẩm SALE nhưng có giảm giá hóa đơn");
  await pick(page, r2.getByRole("combobox", { name: "Mức độ của R2", exact: true }), "Cảnh báo");
  await r2.getByRole("button", { name: "Thêm", exact: true }).click();
  // Rules run top to bottom: ↑ / ↓ change their priority.
  await s.getByRole("button", { name: "Đưa R2 lên" }).click();
  await expect(rules.getByTestId("sortable-card").first()).toContainText("R2");
  await s.getByRole("button", { name: "Đưa R2 xuống" }).click();
  await expect(s.locator("[data-slot=dialog-footer]")).toContainText("Lưu sẽ ghi đè cấu hình này, không tạo phiên bản.");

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

  await s.getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(
    s.getByText(/Đã lưu bộ tiêu chí “sale_theo_nhom_cot” v1/),
  ).toBeVisible();

  // Reopened, the rules are as saved.
  await pick(
    page,
    s.getByRole("combobox", { name: "Bộ tiêu chí", exact: true }),
    /^SALE theo nhóm cột · v1/,
  );
  await s.getByRole("button", { name: "Mở R2" }).click();
  await expect(added("Sửa quy tắc").getByRole("combobox", { name: "Hành động 1 của R2", exact: true })).toHaveAttribute(
    "data-value",
    "FORBID",
  );
});

test("an old criteria set opens read-only and can be rewritten the new way", async ({
  page,
}) => {
  // The seeded workflows load first; the end-of-day report is one of their files.
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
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
    s.getByRole("button", { name: "Lưu", exact: true }),
  ).toBeDisabled();
  await expect(s.getByRole("button", { name: "Thêm tiêu chí" })).toHaveCount(0);
  await s.getByRole("button", { name: "Tạo bản mới theo cách mới" }).click();
  await expect(s.getByRole("button", { name: "Thêm tiêu chí" })).toBeVisible();
});
