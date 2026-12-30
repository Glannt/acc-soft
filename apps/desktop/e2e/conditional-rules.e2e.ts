import { expect, test, type Locator, type Page } from "@playwright/test";
import { openWorkflowScreen, startEditing, startNewWorkflow } from "./open";

// WF-127 (CR-014 §3–§5, CR-033): the "Nếu – thì" criteria editor on the browser
// preview. SALE R1–R2 are built on a declared file with two column groups, the
// scenario table is checked, the preview runs, the set is saved; an old set
// opens read-only. Results and validation are the Rust core's.

const excel = (page: Page) => page.getByRole("dialog", { name: /Lấy một tệp Excel/ });
const criteria = (page: Page) => page.getByRole("dialog", { name: /^Kiểm tra/ });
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

const step = (page: Page, name: RegExp) =>
  page.getByRole("group", { name: "Sơ đồ đang sửa" }).getByRole("button", { name });

/** Criteria sets are set up in a "Kiểm tra" step only (owner, 23/12/2026). */
async function openCriteria(page: Page) {
  await step(page, /^Kiểm tra/).last().click();
  await page.getByRole("button", { name: "Bộ tiêu chí…" }).click();
  await expect(criteria(page)).toBeVisible();
}

/** Adds a "Kiểm tra" step reading the file step given, and opens its criteria. */
async function addCheck(page: Page, file: Locator) {
  await page.getByRole("button", { name: "Thêm bước Kiểm tra" }).click();
  // The new step lands over it; its left edge stays free.
  await file.click({ position: { x: 8, y: 8 } });
  const inspector = page.getByRole("complementary", { name: "Thuộc tính" });
  await inspector.getByRole("combobox", { name: /^Nối .* tới$/ }).first().click();
  await page.getByRole("listbox").getByRole("option", { name: /^Kiểm tra/ }).last().click();
  await inspector.getByRole("button", { name: "Nối", exact: true }).first().click();
  // Once it has data to read, the dialog opens by itself.
  await expect(criteria(page)).toBeVisible();
}

test.beforeEach(async ({ page }) => {
  await openWorkflowScreen(page);
  await expect(
    page.getByRole("group", { name: "Quản lý quy trình" }),
  ).toBeVisible();
});

test("builds SALE rules from library criteria, nests one, shows the diagram, previews and saves", async ({
  page,
}) => {
  // One long story, about 23 s on an idle machine: 30 s is too close.
  test.slow();
  await startNewWorkflow(page);
  await page.getByLabel("Tên quy trình mới").fill("SALE");
  await page.getByRole("button", { name: "Tạo và mở sơ đồ" }).click();
  await page.getByRole("button", { name: "Thêm bước Lấy một tệp Excel" }).click();
  // CR-019: a new step waits on the canvas; picking it opens its dialog.
  await page.getByRole("group", { name: "Sơ đồ đang sửa" }).getByRole("button", { name: /^Lấy một tệp Excel/ }).click();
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

  await addCheck(page, step(page, /^Lấy một tệp Excel/).first());
  const s = criteria(page);
  await s.getByLabel("Tên bộ tiêu chí").fill("SALE theo nhóm cột");

  // CR-033: criteria are made once in the shared library (left), then used in rules.
  const dialog = (name: string) => page.getByRole("dialog", { name });
  const library = s.getByRole("complementary", { name: "Thư viện tiêu chí" });
  const newCriterion = async (name: string, column: RegExp, op: string, value?: string) => {
    await library.getByRole("button", { name: "Mới" }).click();
    const c = dialog("Thêm tiêu chí");
    await c.getByLabel("Tên tiêu chí 1", { exact: true }).fill(name);
    await pick(page, c.getByRole("combobox", { name: `Cột của ${name}`, exact: true }), column);
    await pick(page, c.getByRole("combobox", { name: `Phép ${name}`, exact: true }), op);
    if (value) {
      await c.getByLabel(`Giá trị ${name}`).fill(value);
    }
    await c.getByRole("button", { name: "Thêm", exact: true }).click();
    await expect(c).toHaveCount(0);
  };
  await newCriterion("SALE trong tên", /^Tên hàng/, "chứa từ khóa (nguyên từ)", "SALE");
  await newCriterion("Giảm giá SP", /^Giảm giá · /, "có giá trị");
  await newCriterion("Giảm giá HĐ", /^Giảm giá hóa đơn · /, "có giá trị");

  // Owner, 29/12/2026: "5%" typed as an amount. Thêm says why, in the dialog, however often it is pressed.
  await library.getByRole("button", { name: "Mới" }).click();
  const c = dialog("Thêm tiêu chí");
  const add = c.getByRole("button", { name: "Thêm", exact: true });
  await add.click();
  await expect(c.getByRole("alert")).toHaveText("Chưa thêm được: đặt tên tiêu chí.");
  await c.getByLabel("Tên tiêu chí 1", { exact: true }).fill("Giảm giá hóa đơn bằng 5%/đơn hàng");
  await expect(c.getByRole("alert")).toHaveCount(0);
  await pick(page, c.getByRole("combobox", { name: "Cột của Giảm giá hóa đơn bằng 5%/đơn hàng", exact: true }), /^Giảm giá hóa đơn · /);
  await pick(page, c.getByRole("combobox", { name: "Phép Giảm giá hóa đơn bằng 5%/đơn hàng", exact: true }), "= bằng");
  await c.getByLabel("Giá trị Giảm giá hóa đơn bằng 5%/đơn hàng").fill("5%");
  for (let press = 0; press < 2; press += 1) {
    await add.click();
    await expect(c.getByRole("alert")).toContainText("Muốn so với phần trăm của một cột: chọn cột đó ở Vế phải, rồi chọn %.");
  }
  // As it says: 5% of a column.
  await pick(page, c.getByRole("combobox", { name: "So với Giảm giá hóa đơn bằng 5%/đơn hàng", exact: true }), "Cột Giảm giá");
  await pick(page, c.getByRole("combobox", { name: "Nhân, chia, phần trăm Giảm giá hóa đơn bằng 5%/đơn hàng", exact: true }), "% của cột");
  await c.getByLabel("Số phần trăm Giảm giá hóa đơn bằng 5%/đơn hàng").fill("5");
  // Owner, 29/12/2026: with two terms the boxes ran out of the dialog and the column could not be read.
  await c.getByRole("button", { name: "+ cột hoặc số" }).click();
  const terms = c.locator(".criteria-equation .reconcile-term");
  await expect(terms).toHaveCount(2);
  const size = page.viewportSize()!;
  for (const width of [1920, size.width, 1024, 800]) {
    await page.setViewportSize({ width, height: 900 });
    const outside = await c.locator(".criteria-equation > .reconcile-terms").last().evaluate((box) => {
      const edge = box.getBoundingClientRect().right;
      return [...box.querySelectorAll("button, input")].filter((el) => el.getBoundingClientRect().right > edge).length;
    });
    expect(outside, `boxes outside at ${width}`).toBe(0);
    expect(await c.locator(".overflow-y-auto").first().evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
    const columns = [/^So với Giảm giá/, /^Vế phải 2 Giảm giá/];
    for (const column of columns) {
      expect((await c.getByRole("combobox", { name: column }).boundingBox())!.width).toBeGreaterThan(120);
    }
    if (process.env.SHOTS) await c.screenshot({ path: `${process.env.SHOTS}/tieu-chi-${width}.png` });
  }
  await page.setViewportSize(size);
  await c.getByRole("button", { name: /^Bỏ vế phải 2/ }).click();
  await add.click();
  await expect(c).toHaveCount(0);
  await expect(library.getByTestId("library-card").filter({ hasText: "Giảm giá hóa đơn bằng 5%/đơn hàng" })).toContainText("Giảm giá hóa đơn · = bằng · 5% cột Giảm giá");
  await library.getByRole("searchbox", { name: "Tìm tiêu chí" }).fill("sale trong");
  await expect(library.getByTestId("library-card")).toHaveCount(1);
  await expect(library.getByTestId("library-card")).toContainText("Tên hàng · chứa từ khóa (nguyên từ) · SALE");
  await library.getByRole("searchbox", { name: "Tìm tiêu chí" }).fill("");

  // R1: "+" on a library card puts it in the rule's "Nếu".
  await s.getByRole("button", { name: "Thêm quy tắc" }).click();
  const r1 = s.getByRole("article", { name: "Quy tắc 1", exact: true });
  await r1.getByLabel("Tên quy tắc 1", { exact: true }).fill("R1");
  await library.getByRole("button", { name: "Dùng SALE trong tên" }).click();
  const rule1 = s.getByRole("article", { name: "R1", exact: true });
  await expect(rule1.getByTestId("condition")).toHaveCount(1);
  await rule1.getByTestId("then-branch").first().getByRole("button", { name: "Tiêu chí" }).click();
  await pick(page, rule1.getByRole("combobox", { name: "Tiêu chí thì 1 · R1", exact: true }), "Giảm giá SP");
  await rule1.getByRole("button", { name: "Yêu cầu · Thì 1 · R1", exact: true }).click();
  await pick(page, rule1.getByRole("combobox", { name: "Mức độ của R1", exact: true }), "Cảnh báo");
  // CR-033 Q-33.5: an empty text is allowed (written from the rule).
  await expect(s.locator("[data-slot=dialog-footer]")).not.toContainText("câu báo");
  await rule1.getByLabel("Câu báo · Thì 1 · R1").fill("Sản phẩm SALE có giảm giá trên sản phẩm");

  // CR-033: "Ngược lại" nests a new rule, checked only when R1's "Nếu" does not hold.
  // It is its own card right under R1, its name in focus; the branch names it.
  await pick(page, rule1.getByRole("combobox", { name: "Thêm quy tắc vào Ngược lại · R1", exact: true }), "Quy tắc mới");
  const nested = s.getByRole("article", { name: "Quy tắc 1.1", exact: true });
  await expect(nested.getByLabel("Tên quy tắc 1.1", { exact: true })).toBeFocused();
  await expect(rule1.getByRole("article")).toHaveCount(0);
  await nested.getByLabel("Tên quy tắc 1.1", { exact: true }).fill("R1b");
  const r1b = s.getByRole("article", { name: "R1b", exact: true });
  await expect(rule1.getByTestId("else-branch").getByTestId("nested-rule")).toHaveText(/Quy tắc 1\.1 · R1b/);

  // UX-049: a long name stays inside its branch, whole, and leaves ✕ in reach.
  const longName = "Hàng ATN, ASN, VN, TXN, QJN, QSN giảm 10% và không giảm giá hóa đơn";
  await r1b.getByLabel("Tên quy tắc 1.1", { exact: true }).fill(longName);
  const link = rule1.getByTestId("nested-rule");
  await expect(link).toContainText(longName);
  const window0 = page.viewportSize()!;
  for (const width of [1920, window0.width, 1024, 800]) {
    await page.setViewportSize({ width, height: 900 });
    const box = await rule1.getByTestId("else-branch").evaluate((branch) => {
      const edge = branch.getBoundingClientRect().right;
      const row = branch.querySelector('[data-testid="nested-rule"]')!;
      const name = row.querySelector(".link-button")!;
      const cross = row.querySelector('[aria-label="Bỏ lồng"]')!;
      return {
        inside: [row, name, cross].every((el) => el.getBoundingClientRect().right <= edge),
        whole: name.scrollWidth <= name.clientWidth,
        apart: name.getBoundingClientRect().right <= cross.getBoundingClientRect().left,
      };
    });
    expect(box, `nested rule at ${width}`).toEqual({ inside: true, whole: true, apart: true });
    if (process.env.SHOTS) await rule1.screenshot({ path: `${process.env.SHOTS}/quy-tac-long-${width}.png` });
  }
  await page.setViewportSize(window0);
  await s.getByRole("article", { name: longName, exact: true }).getByLabel("Tên quy tắc 1.1", { exact: true }).fill("R1b");

  // UX-050: a cut criterion is read whole on hover and on keyboard focus; dragging hides it.
  const cut = library.getByTestId("library-card").filter({ hasText: "Giảm giá hóa đơn bằng 5%/đơn hàng" });
  const tip = page.getByRole("tooltip");
  await cut.hover();
  await expect(tip).toContainText("Giảm giá hóa đơn bằng 5%/đơn hàng");
  await expect(tip).toContainText("Giảm giá hóa đơn · = bằng · 5% cột Giảm giá");
  if (process.env.SHOTS) await s.screenshot({ path: `${process.env.SHOTS}/the-tieu-chi.png` });
  await page.mouse.down();
  await page.mouse.move(600, 500, { steps: 4 });
  await expect(tip).toHaveCount(0);
  await page.mouse.move(5, 5);
  await page.mouse.up();
  await cut.getByRole("button", { name: /^Kéo/ }).focus();
  await expect(tip).toContainText("Giảm giá hóa đơn bằng 5%/đơn hàng");
  await page.keyboard.press("Tab");
  await library.getByRole("searchbox", { name: "Tìm tiêu chí" }).focus();
  await expect(tip).toHaveCount(0);
  await expect(s.getByTestId("rule").nth(1)).toHaveAccessibleName("R1b");
  await r1b.getByTestId("then-branch").getByRole("button", { name: "Tiêu chí" }).click();
  await pick(page, r1b.getByRole("combobox", { name: "Tiêu chí thì 1 · R1b", exact: true }), "Giảm giá HĐ");
  await r1b.getByRole("button", { name: "Yêu cầu · Thì 1 · R1b", exact: true }).click();
  await r1b.getByLabel("Câu báo · Thì 1 · R1b").fill("Không SALE nhưng có giảm giá hóa đơn");
  await pick(page, r1b.getByRole("combobox", { name: "Mức độ của R1b", exact: true }), "Cảnh báo");

  // R2, a top-level rule; ↑ / ↓ change the order (top first).
  await s.getByRole("button", { name: "Thêm quy tắc" }).click();
  const r2 = s.getByRole("article", { name: "Quy tắc 2", exact: true });
  await r2.getByLabel("Tên quy tắc 2", { exact: true }).fill("R2");
  const rule2 = s.getByRole("article", { name: "R2", exact: true });
  await library.getByRole("button", { name: "Dùng SALE trong tên" }).click();
  await rule2.getByTestId("then-branch").getByRole("button", { name: "Tiêu chí" }).click();
  await pick(page, rule2.getByRole("combobox", { name: "Tiêu chí thì 1 · R2", exact: true }), "Giảm giá HĐ");
  await rule2.getByRole("button", { name: "Yêu cầu · Thì 1 · R2", exact: true }).click();
  await rule2.getByLabel("Câu báo · Thì 1 · R2").fill("Đơn có sản phẩm SALE nhưng có giảm giá hóa đơn");
  await pick(page, rule2.getByRole("combobox", { name: "Mức độ của R2", exact: true }), "Cảnh báo");
  await s.getByRole("button", { name: "Đưa R2 lên" }).click();
  await expect(s.getByTestId("rule").first()).toHaveAccessibleName("R2");
  await s.getByRole("button", { name: "Đưa R2 xuống" }).click();
  await expect(s.getByTestId("rule").first()).toHaveAccessibleName("R1");
  // The grip drags a card onto another of its list: R2 first, R1 keeps R1b under it.
  // Folded, the cards fit on screen together.
  for (const name of ["R1", "R1b", "R2"]) {
    await s.getByRole("button", { name: `Thu ${name}`, exact: true }).click();
  }
  await rule1.scrollIntoViewIfNeeded();
  const grip = (await s.getByRole("button", { name: "Kéo R2", exact: true }).boundingBox())!;
  const onto = (await rule1.boundingBox())!;
  await page.mouse.move(grip.x + grip.width / 2, grip.y + grip.height / 2);
  await page.mouse.down();
  await page.mouse.move(onto.x + onto.width / 2, onto.y + 20, { steps: 6 });
  await expect(rule1).toHaveClass(/ring-2/);
  await page.mouse.up();
  for (const [i, name] of ["R2", "R1", "R1b"].entries()) {
    await expect(s.getByTestId("rule").nth(i)).toHaveAccessibleName(name);
  }
  await s.getByRole("button", { name: "Đưa R2 xuống" }).click();
  await expect(s.getByTestId("rule").first()).toHaveAccessibleName("R1");
  for (const name of ["R1", "R1b", "R2"]) {
    await s.getByRole("button", { name: `Mở ${name}`, exact: true }).click();
  }

  // An existing rule picked into a branch moves right under the rule that holds it.
  await pick(page, r1b.getByRole("combobox", { name: "Thêm quy tắc vào Thì · R1b", exact: true }), "2 · R2");
  for (const [i, name] of ["R1", "R1b", "R2"].entries()) {
    await expect(s.getByTestId("rule").nth(i)).toHaveAccessibleName(name);
  }
  await expect(r1b.getByTestId("nested-rule")).toHaveText(/Quy tắc 1\.1\.1 · R2/);
  await r1b.getByTestId("then-branch").getByRole("button", { name: "Bỏ lồng" }).click();
  await expect(r1b.getByTestId("nested-rule")).toHaveCount(0);

  // The diagram: R1 with R1b under "Sai", then R2; back to the list.
  await s.getByRole("button", { name: "Xem sơ đồ" }).click();
  await expect(s.getByTestId("diagram-node")).toHaveCount(3);
  await expect(s.getByTestId("diagram-node").first()).toContainText("R1b");
  await expect(s.getByTestId("diagram-target").first()).toContainText("Không đạt →");
  await s.getByRole("button", { name: "Về danh sách quy tắc" }).click();

  // The preview is a tab, so the rules keep the full width.
  await s.getByRole("tab", { name: "Xem trước" }).click();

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
    page.getByText(/Đã lưu bộ tiêu chí v1/),
  ).toBeVisible();

  // Reopened, the rules are as saved, R1b still inside R1.
  await openCriteria(page);
  await expect(
    s.getByRole("article", { name: "R1", exact: true }).getByTestId("nested-rule"),
  ).toHaveText(/Quy tắc 1\.1 · R1b/);
  await expect(s.getByRole("button", { name: "Yêu cầu · Thì 1 · R2", exact: true })).toHaveAttribute(
    "data-value",
    "FORBID",
  );

  // Q-33.2: from another set, editing or deleting a library criterion warns where it is used.
  await pick(page, s.getByRole("combobox", { name: "Bộ tiêu chí", exact: true }), /^SALE và giảm giá · v1/);
  await library.getByRole("button", { name: "Sửa Giảm giá SP" }).click();
  const edit = dialog("Sửa tiêu chí: Giảm giá SP");
  await expect(edit.getByTestId("usage-notice")).toContainText("1 bộ tiêu chí");
  // "Chỉ bộ này": saved in this set only, so no overwrite warning.
  await pick(page, edit.getByRole("combobox", { name: "Dùng cho" }), /^Chỉ bộ/);
  await expect(edit.getByTestId("usage-notice")).toHaveCount(0);
  await edit.getByRole("button", { name: "Hủy" }).click();
  await library.getByRole("button", { name: "Xóa SALE trong tên" }).click();
  const confirm = page.getByRole("alertdialog");
  await expect(confirm.getByTestId("usage-notice")).toContainText("Được dùng trong quy trình khác.");
  await confirm.getByRole("button", { name: "Chi tiết" }).click();
  await expect(confirm).toContainText("SALE theo nhóm cột");
  await confirm.getByRole("button", { name: "Xóa", exact: true }).click();
  await expect(library.getByRole("button", { name: "Xóa SALE trong tên" })).toHaveCount(0);
});

test("an old criteria set opens read-only and can be rewritten the new way", async ({
  page,
}) => {
  // The seeded workflows load first; the end-of-day report is one of their files.
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await startEditing(page);
  await addCheck(page, page.locator('[data-node-id="bc"]'));
  const s = criteria(page);
  await pick(
    page,
    s.getByRole("combobox", { name: "Bộ tiêu chí", exact: true }),
    /^Loại đơn theo mã nhân viên · v1/,
  );
  await expect(
    s.getByRole("button", { name: "Lưu", exact: true }),
  ).toBeDisabled();
  await expect(s.getByRole("button", { name: "Thêm quy tắc" })).toHaveCount(0);
  await s.getByRole("button", { name: "Tạo bản mới theo cách mới" }).click();
  await expect(s.getByRole("button", { name: "Thêm quy tắc" })).toBeVisible();
});
