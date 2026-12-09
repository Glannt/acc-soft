import { expect, test, type Page } from "@playwright/test";
import { openWorkflowScreen, startNewWorkflow } from "./open";
import { optionTexts } from "./select";

// CR-007 (WF-101, WF-102, WF-103) on the browser preview. The preview keeps
// its data in memory: every test starts from the sample workflow only.

const versionSelect = (page: Page) => page.getByLabel("Phiên bản sơ đồ");
const saveVersion = (page: Page) => page.getByRole("button", { name: "Lưu thành phiên bản" });
const description = (page: Page) => page.getByLabel("Mô tả");

async function createWorkflow(page: Page, name: string) {
  await startNewWorkflow(page);
  await page.getByLabel("Tên quy trình mới").fill(name);
  await page.getByRole("button", { name: "Tạo và mở sơ đồ" }).click();
  await page.getByRole("button", { name: "Lưu", exact: true }).click();
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
  await expect(versionSelect(page)).toHaveAttribute("data-value", "1");
}

/** The house Select opens its own list; pick like a user does. */
async function pickVersion(page: Page, version: number) {
  await versionSelect(page).click();
  await page.getByRole("listbox").getByRole("option", { name: new RegExp(`^v${version}( |$)`) }).click();
  await expect(versionSelect(page)).toHaveAttribute("data-value", String(version));
}

async function versionsListed(page: Page) {
  return optionTexts(page, versionSelect(page));
}

test.beforeEach(async ({ page }) => {
  await openWorkflowScreen(page);
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
});

test("one header line, then the version bar, then the canvas down to the bottom of the window", async ({ page }) => {
  await createWorkflow(page, "Bố cục");
  const header = page.getByRole("group", { name: "Quản lý quy trình" });
  const versionBar = page.getByRole("group", { name: "Phiên bản và thao tác" });
  const at = async (locator: ReturnType<Page["locator"]>) => (await locator.boundingBox())!;
  const back = await at(header.getByRole("button", { name: "Về danh sách quy trình" }));
  const tabs = await at(header.getByRole("tablist", { name: "Phần của quy trình" }));
  const run = await at(header.getByRole("button", { name: "Chạy v1…" }));
  // WF-161: back, name, tabs, Chạy on one line, in that order.
  for (const other of [tabs, run]) {
    expect(Math.abs(other.y + other.height / 2 - (back.y + back.height / 2))).toBeLessThan(12);
  }
  expect(back.x).toBeLessThan(tabs.x);
  expect(tabs.x).toBeLessThan(run.x);
  await expect(page.getByRole("tab", { name: "Sơ đồ" })).toHaveAttribute("aria-selected", "true");
  // Sửa and Tạo phiên bản mới belong to the diagram, under the header.
  const edit = await at(versionBar.getByRole("button", { name: "Sửa" }));
  expect(edit.y).toBeGreaterThan(run.y + run.height - 1);
  await expect(versionBar.getByRole("button", { name: "Tạo phiên bản mới" })).toBeVisible();
  const stage = await at(page.locator(".wf-view-stage"));
  expect(stage.y).toBeGreaterThan(edit.y + edit.height - 1);
  expect(stage.y + stage.height).toBeGreaterThan(page.viewportSize()!.height - 4);
});

test("a version with removed steps is view-only", async ({ page }) => {
  // The sample workflow of the preview still uses the CR-005 removed steps.
  await expect(page.getByRole("button", { name: "Sửa" })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Tạo phiên bản mới" })).toBeDisabled();
  await expect(page.getByRole("button", { name: /^Chạy v\d+…$/ })).toBeDisabled();
  await expect(page.getByText("chỉ xem được sơ đồ và các lần chạy cũ")).toBeVisible();
});

test("Lưu, Hủy and the note stay in view while editing", async ({ page }) => {
  await createWorkflow(page, "Thanh lưu");
  await page.getByRole("button", { name: "Sửa" }).click();
  await expect(saveVersion(page)).toBeInViewport();
  await expect(page.getByLabel("Ghi chú cho phiên bản")).toBeInViewport();
  await page.mouse.wheel(0, 3000);
  await page.waitForTimeout(200);
  await expect(saveVersion(page)).toBeInViewport();
  await expect(page.getByRole("button", { name: "Hủy" })).toBeInViewport();
});

test("Lưu nháp keeps a draft of the version without making a version", async ({ page }) => {
  await createWorkflow(page, "Bản nháp");
  await page.getByRole("button", { name: "Sửa" }).click();
  await expect(page.getByRole("button", { name: "Lưu nháp" })).toBeDisabled();
  await description(page).fill("đang sửa dở");
  await page.getByRole("button", { name: "Lưu nháp" }).click();
  await expect(page.getByText(/Bản nháp lưu lúc/)).toBeVisible();
  await page.getByRole("button", { name: "Hủy" }).click();

  await expect(page.getByText("Có bản nháp")).toBeVisible();
  expect(await versionsListed(page)).toHaveLength(1);

  // Sửa opens the draft.
  await page.getByRole("button", { name: "Sửa" }).click();
  await expect(description(page)).toHaveValue("đang sửa dở");
  // Bỏ bản nháp goes back to the version.
  await page.getByRole("button", { name: "Bỏ bản nháp" }).click();
  await expect(description(page)).toHaveValue("");
  await page.getByRole("button", { name: "Hủy" }).click();
  await expect(page.getByText("Có bản nháp")).toHaveCount(0);
});

test("Lưu thành phiên bản makes the next version and clears the draft", async ({ page }) => {
  await createWorkflow(page, "Phiên bản");
  await page.getByRole("button", { name: "Sửa" }).click();
  await expect(saveVersion(page)).toBeDisabled(); // no change yet
  await description(page).fill("đổi theo quy định mới");
  await page.getByRole("button", { name: "Lưu nháp" }).click();
  await page.getByLabel("Ghi chú cho phiên bản").fill("quy định mới");
  await saveVersion(page).click();

  await expect(versionSelect(page)).toHaveAttribute("data-value", "2");
  expect(await versionsListed(page)).toEqual(["v2 · quy định mới", "v1"]);
  await expect(page.getByText("Có bản nháp")).toHaveCount(0);
  await pickVersion(page, 1);
  await expect(page.getByText("Có bản nháp")).toHaveCount(0);
});

test("Tạo phiên bản mới copies the version on screen into the editor", async ({ page }) => {
  await createWorkflow(page, "Sao chép");
  // From the newest version a change is needed before saving.
  await page.getByRole("button", { name: "Tạo phiên bản mới" }).click();
  await expect(page.getByRole("heading", { name: "Phiên bản mới · sao chép từ v1" })).toBeVisible();
  await expect(saveVersion(page)).toBeDisabled();
  await description(page).fill("bản 2");
  await saveVersion(page).click();
  await expect(versionSelect(page)).toHaveAttribute("data-value", "2");

  // From an older version the copy can be saved as it is.
  await pickVersion(page, 1);
  await expect(page.getByRole("button", { name: "Chạy v1…" })).toBeVisible();
  await page.getByRole("button", { name: "Tạo phiên bản mới" }).click();
  await expect(page.getByRole("heading", { name: "Phiên bản mới · sao chép từ v1" })).toBeVisible();
  await expect(saveVersion(page)).toBeEnabled();
  await saveVersion(page).click();
  await expect(versionSelect(page)).toHaveAttribute("data-value", "3");
});

test("So sánh với shows only in the technical view", async ({ page }) => {
  await createWorkflow(page, "So sánh");
  await expect(page.getByLabel("So sánh với")).toHaveCount(0);
  await page.getByRole("button", { name: /Kỹ thuật/ }).click();
  await expect(page.getByLabel("So sánh với")).toBeVisible();
});

test("Sửa: step list, canvas and inspector side by side under one bar", async ({ page }) => {
  await createWorkflow(page, "Ba vùng");
  await page.getByRole("button", { name: "Sửa" }).click();
  const at = async (name: string) => (await page.getByRole("complementary", { name }).boundingBox())!;
  const palette = await at("Danh mục bước");
  const inspector = await at("Thuộc tính");
  // The frame, not the drawing: the drawing may be wider and scroll inside it.
  const canvas = (await page.locator(".wf-editor-canvas").boundingBox())!;
  const bar = (await page.getByRole("group", { name: "Lưu sơ đồ" }).boundingBox())!;
  // WF-163: left, middle, right; all start under the bar and reach the bottom of the window.
  expect(palette.x + palette.width).toBeLessThanOrEqual(canvas.x + 1);
  expect(canvas.x + canvas.width).toBeLessThanOrEqual(inspector.x + 1);
  for (const part of [palette, inspector]) {
    expect(part.y).toBeGreaterThanOrEqual(bar.y + bar.height - 1);
    expect(part.y + part.height).toBeGreaterThan(page.viewportSize()!.height - 4);
  }
  // Nothing selected: the inspector holds the workflow's own fields and the check.
  await expect(page.getByLabel("Tên quy trình")).toHaveValue("Ba vùng");
  await expect(page.getByRole("heading", { level: 3, name: /^Kiểm tra/ })).toBeVisible();
  // A step selected: its properties instead; closing them brings the workflow back.
  await page.getByRole("group", { name: "Sơ đồ đang sửa" }).getByRole("button", { name: "Bấm chạy", exact: true }).focus();
  await expect(page.getByLabel("Tên quy trình")).toHaveCount(0);
  await page.getByRole("button", { name: "Đóng thuộc tính" }).click();
  await expect(page.getByLabel("Tên quy trình")).toBeVisible();
});

test("the canvas zooms in steps and fits its frame, viewing and editing", async ({ page }) => {
  await createWorkflow(page, "Thu phóng");
  const zoom = page.getByRole("group", { name: "Thu phóng sơ đồ" });
  const svg = page.getByRole("group", { name: /^Sơ đồ Thu phóng/ });
  const width = async () => (await svg.boundingBox())!.width;
  const at100 = await width();
  await zoom.getByRole("button", { name: "Phóng to" }).click();
  await expect(zoom).toContainText("125 %");
  expect(await width()).toBeCloseTo(at100 * 1.25, 0);
  await zoom.getByRole("button", { name: "Vừa khung" }).click();
  await expect(zoom).toContainText("Vừa khung");
  await expect(zoom.getByRole("button", { name: "Vừa khung" })).toHaveAttribute("aria-pressed", "true");

  await page.getByRole("button", { name: "Sửa" }).click();
  await expect(page.getByRole("group", { name: "Lưu sơ đồ" })).toBeVisible();
  const editZoom = page.getByRole("group", { name: "Thu phóng sơ đồ" });
  await editZoom.getByRole("button", { name: "Thu nhỏ" }).click();
  await expect(editZoom).toContainText("75 %");
});

test("Phiên bản: Khôi phục v1 makes v3 the same as v1; nothing is overwritten", async ({ page }) => {
  await createWorkflow(page, "Khôi phục");
  await page.getByRole("button", { name: "Sửa" }).click();
  await description(page).fill("bản 2");
  await saveVersion(page).click();
  await expect(versionSelect(page)).toHaveAttribute("data-value", "2");

  await page.getByRole("tab", { name: "Phiên bản" }).click();
  const row = (version: number) => page.getByRole("row", { name: new RegExp(`^v${version} `) });
  await expect(row(2).getByText("Mới nhất")).toBeVisible();
  await expect(row(1).getByText("Đã lưu")).toBeVisible();
  await expect(row(2).getByRole("button", { name: "Khôi phục v2" })).toHaveCount(0);

  await row(1).getByRole("button", { name: "Khôi phục v1" }).click();
  await expect(page.getByText("Khôi phục v1 thành v3?")).toBeVisible();
  await page.getByRole("alertdialog").getByRole("button", { name: "Khôi phục v1" }).click();
  await expect(page.getByText("Đã tạo v3 giống hệt v1.")).toBeVisible();
  await expect(row(3).getByText("Mới nhất")).toBeVisible();
  await expect(row(3)).toContainText("Khôi phục từ v1");
  await expect(page.getByRole("row")).toHaveCount(4); // header + v3, v2, v1

  // v3 has v1's diagram: no description, where v2 has one.
  await page.getByRole("tab", { name: "Tổng quan" }).click();
  await expect(page.getByText("Chưa có mô tả")).toBeVisible();
});

test("Phiên bản: Sửa on the newest row opens the editor on it", async ({ page }) => {
  await createWorkflow(page, "Sửa từ bảng");
  await page.getByRole("tab", { name: "Phiên bản" }).click();
  await page.getByRole("button", { name: "Sửa v1" }).click();
  await expect(page.getByRole("heading", { name: "Sửa quy trình · v1" })).toBeVisible();
});

test("edges carry a flowing dash, and none when the system asks for less motion", async ({ page }) => {
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  const flow = page.locator(".wf-view-stage .wf-edge-flow");
  await expect(flow.first()).toBeAttached();
  expect(await flow.first().evaluate((el) => getComputedStyle(el).animationName)).toBe("wf-edge-flow");
  await page.emulateMedia({ reducedMotion: "reduce" });
  await expect(flow.first()).toBeHidden();
});

test("a step dialog: check state by the title, form left, preview right, Hủy left of Lưu", async ({ page }) => {
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await page.getByRole("button", { name: "Sửa" }).click();
  await page.getByRole("group", { name: "Sơ đồ đang sửa" }).getByRole("button", { name: /Đối soát/ }).first().focus();
  await page.getByRole("button", { name: "Cấu hình đối soát…" }).click();

  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("status").filter({ hasText: /Hợp lệ|lỗi/ })).toBeVisible();
  const preview = dialog.getByRole("region", { name: "Xem trước trên tệp thật" });
  await expect(preview.getByRole("button", { name: "Xem bảng đối soát" })).toBeVisible();
  const key = (await dialog.getByRole("heading", { name: "Cột khóa để ghép" }).boundingBox())!;
  expect((await preview.boundingBox())!.x).toBeGreaterThan(key.x + key.width);
  const cancel = (await dialog.getByRole("button", { name: "Hủy" }).boundingBox())!;
  const save = (await dialog.getByRole("button", { name: "Lưu phiên bản mới" }).boundingBox())!;
  expect(cancel.x).toBeLessThan(save.x);
});
