import { expect, test, type Page } from '@playwright/test';
import {
  editorMenuItem,
  makeNewVersion,
  openWorkflowScreen,
  startEditing,
  startNewWorkflow,
  saveInEditor,
  cancelEditor,
} from './open';
import { optionTexts } from './select';

// CR-007 (WF-101, WF-102, WF-103) on the browser preview. The preview keeps
// its data in memory: every test starts from the sample workflow only.

const versionSelect = (page: Page) => page.getByLabel('Phiên bản sơ đồ');
// Lưu sits in the editor's ⋯ menu (owner, 15/12/2026): opens the menu, gives the item.
const saveVersion = (page: Page) => editorMenuItem(page, 'Lưu');

/** CR-019: name and description sit in a dialog behind the pencil on the bar. */
async function setDescription(page: Page, text: string) {
  await page.getByRole('button', { name: 'Sửa tên và mô tả' }).click();
  await page.getByRole('dialog').getByLabel('Mô tả').fill(text);
  await page.getByRole('dialog').getByRole('button', { name: 'Xong' }).click();
}

async function expectDescription(page: Page, text: string) {
  await page.getByRole('button', { name: 'Sửa tên và mô tả' }).click();
  await expect(page.getByRole('dialog').getByLabel('Mô tả')).toHaveValue(text);
  await page.getByRole('dialog').getByRole('button', { name: 'Hủy' }).click();
}

async function createWorkflow(page: Page, name: string) {
  await startNewWorkflow(page);
  await page.getByLabel('Tên quy trình mới').fill(name);
  await page.getByRole('button', { name: 'Tạo và mở sơ đồ' }).click();
  await saveInEditor(page);
  await expect(
    page.getByRole('group', { name: 'Quản lý quy trình' }),
  ).toBeVisible();
  await expect(versionSelect(page)).toHaveAttribute('data-value', '1');
}

/** The house Select opens its own list; pick like a user does. */
async function pickVersion(page: Page, version: number) {
  await versionSelect(page).click();
  await page
    .getByRole('listbox')
    .getByRole('option', { name: new RegExp(`^v${version}( |$)`) })
    .click();
  await expect(versionSelect(page)).toHaveAttribute(
    'data-value',
    String(version),
  );
}

async function versionsListed(page: Page) {
  return optionTexts(page, versionSelect(page));
}

test.beforeEach(async ({ page }) => {
  await openWorkflowScreen(page);
  await expect(
    page.getByRole('group', { name: 'Quản lý quy trình' }),
  ).toBeVisible();
});

test('one header line, then the version bar, then the canvas down to the bottom of the window', async ({
  page,
}) => {
  await createWorkflow(page, 'Bố cục');
  const header = page.getByRole('group', { name: 'Quản lý quy trình' });
  const at = async (locator: ReturnType<Page['locator']>) =>
    (await locator.boundingBox())!;
  const back = await at(
    header.getByRole('button', { name: 'Về danh sách quy trình' }),
  );
  const tabs = await at(
    header.getByRole('tablist', { name: 'Phần của quy trình' }),
  );
  const run = await at(header.getByRole('button', { name: 'Chạy v1…' }));
  // WF-161: back, name, tabs, Chạy on one line, in that order.
  for (const other of [tabs, run]) {
    expect(
      Math.abs(other.y + other.height / 2 - (back.y + back.height / 2)),
    ).toBeLessThan(12);
  }
  expect(back.x).toBeLessThan(tabs.x);
  expect(tabs.x).toBeLessThan(run.x);
  await expect(page.getByRole('tab', { name: 'Sơ đồ' })).toHaveAttribute(
    'aria-selected',
    'true',
  );
  // CR-032: the version picker sits on the header, Chạy (icon only) right of it.
  const picker = await at(
    header.getByRole('combobox', { name: 'Phiên bản sơ đồ' }),
  );
  expect(
    Math.abs(picker.y + picker.height / 2 - (run.y + run.height / 2)),
  ).toBeLessThan(4);
  expect(picker.x).toBeLessThan(run.x);
  await expect(header.getByRole('button', { name: 'Chạy v1…' })).toHaveText('');
  await expect(
    page.getByRole('button', { name: 'Sửa', exact: true }),
  ).toHaveCount(0);
  await expect(
    page.getByRole('button', { name: 'Tạo phiên bản mới' }),
  ).toHaveCount(0);
  const stage = await at(page.locator('.wf-view-stage'));
  expect(stage.y).toBeGreaterThan(run.y + run.height - 1);
  expect(stage.y + stage.height).toBeGreaterThan(
    page.viewportSize()!.height - 4,
  );
});

test('a version with removed steps is view-only', async ({ page }) => {
  // The sample workflow of the preview still uses the CR-005 removed steps.
  await expect(
    page.getByRole('button', { name: /^Chạy v\d+…$/ }),
  ).toBeDisabled();
  await page.getByRole('button', { name: 'Thao tác với quy trình' }).click();
  await expect(
    page.getByRole('menuitem', { name: 'Sửa', exact: true }),
  ).toBeDisabled();
  await expect(
    page.getByRole('menuitem', { name: 'Tạo phiên bản mới' }),
  ).toBeDisabled();
  await page.keyboard.press('Escape');
  await expect(
    page.getByText('chỉ xem được sơ đồ và các lần chạy cũ'),
  ).toBeVisible();
});

test('the ⋯ menu (Lưu, Hủy) and the note stay in view while editing', async ({ page }) => {
  await createWorkflow(page, 'Thanh lưu');
  await startEditing(page);
  const menu = page.getByRole('button', { name: 'Thao tác với bản đang sửa' });
  await expect(menu).toBeInViewport();
  await expect(page.getByLabel('Ghi chú cho phiên bản')).toBeInViewport();
  await page.mouse.wheel(0, 3000);
  await page.waitForTimeout(200);
  await expect(menu).toBeInViewport();
  // No Lưu or Hủy button on the bar any more.
  const bar = page.getByRole('group', { name: 'Lưu sơ đồ' });
  await expect(bar.getByRole('button', { name: 'Lưu', exact: true })).toHaveCount(0);
  await expect(bar.getByRole('button', { name: 'Hủy', exact: true })).toHaveCount(0);
});

test('Hủy asks first when there are unsaved changes; Esc and Ctrl+W are Hủy', async ({ page }) => {
  await createWorkflow(page, 'Hủy sửa');
  const menu = page.getByRole('button', { name: 'Thao tác với bản đang sửa' });
  // Nothing changed: Esc leaves at once.
  await startEditing(page);
  await page.keyboard.press('Escape');
  await expect(menu).toHaveCount(0);

  await startEditing(page);
  await setDescription(page, 'chưa lưu');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await page.keyboard.press('Escape');
  const confirm = page.getByRole('alertdialog', { name: 'Hủy các thay đổi chưa lưu?' });
  await expect(confirm).toBeVisible();
  // The red Hủy and Đóng together at the end, Đóng on the right.
  const yes = confirm.getByRole('button', { name: 'Hủy', exact: true });
  const no = confirm.getByRole('button', { name: 'Đóng', exact: true });
  expect((await yes.boundingBox())!.x).toBeLessThan((await no.boundingBox())!.x);
  await no.click();
  await expect(confirm).toHaveCount(0);
  await expect(menu).toBeVisible();

  await page.keyboard.press('Control+w');
  await expect(confirm).toBeVisible();
  await yes.click();
  await expect(menu).toHaveCount(0);
  await expect(page.getByText('Có bản nháp')).toHaveCount(0);

  // From the menu, likewise.
  await startEditing(page);
  await setDescription(page, 'lại chưa lưu');
  await cancelEditor(page);
  await expect(confirm).toBeVisible();
  await confirm.getByRole('button', { name: 'Hủy', exact: true }).click();
  await expect(menu).toHaveCount(0);
});

test('Lưu nháp keeps a draft of the version without making a version', async ({
  page,
}) => {
  await createWorkflow(page, 'Bản nháp');
  await startEditing(page);
  await expect(await editorMenuItem(page, 'Lưu nháp')).toBeDisabled();
  await page.keyboard.press('Escape');
  await setDescription(page, 'đang sửa dở');
  await (await editorMenuItem(page, 'Lưu nháp')).click();
  await expect(page.getByText(/Bản nháp lưu lúc/)).toBeVisible();
  await cancelEditor(page);

  await expect(page.getByText('Có bản nháp')).toBeVisible();
  expect(await versionsListed(page)).toHaveLength(1);

  // Sửa opens the draft.
  await startEditing(page);
  await expectDescription(page, 'đang sửa dở');
  // Bỏ bản nháp goes back to the version.
  await (await editorMenuItem(page, 'Bỏ bản nháp')).click();
  await expectDescription(page, '');
  await expect(await editorMenuItem(page, 'Bỏ bản nháp')).toBeDisabled();
  await page.keyboard.press('Escape');
  await cancelEditor(page);
  await expect(page.getByText('Có bản nháp')).toHaveCount(0);
});

test('Ctrl+S keeps a draft; Ctrl+Shift+S saves the version', async ({
  page,
}) => {
  await createWorkflow(page, 'Phím tắt');
  await startEditing(page);
  await setDescription(page, 'lưu bằng phím');
  await page.getByLabel('Ghi chú cho phiên bản').click();
  await page.keyboard.press('Control+s');
  await expect(page.getByText(/Bản nháp lưu lúc/)).toBeVisible();
  await expect(await saveVersion(page)).toBeEnabled();
  await page.keyboard.press('Escape');
  await page.keyboard.press('Control+Shift+s');
  await expect(
    page.getByRole('button', { name: 'Thao tác với bản đang sửa' }),
  ).toHaveCount(0);
  await expect(page.getByText('Có bản nháp')).toHaveCount(0);
  expect(await versionsListed(page)).toEqual(['v1']);
});

test('CR-023: Lưu overwrites the version and clears the draft', async ({
  page,
}) => {
  await createWorkflow(page, 'Phiên bản');
  await startEditing(page);
  await expect(await saveVersion(page)).toBeDisabled(); // no change yet
  await page.keyboard.press('Escape');
  await setDescription(page, 'đổi theo quy định mới');
  await (await editorMenuItem(page, 'Lưu nháp')).click();
  await (await saveVersion(page)).click();

  await expect(versionSelect(page)).toHaveAttribute('data-value', '1');
  expect(await versionsListed(page)).toEqual(['v1']);
  await expect(page.getByText('Có bản nháp')).toHaveCount(0);
  await startEditing(page);
  await expectDescription(page, 'đổi theo quy định mới');
});

test('CR-023: Tạo phiên bản mới makes the next version at once', async ({
  page,
}) => {
  await createWorkflow(page, 'Sao chép');
  await makeNewVersion(page);
  await expect(versionSelect(page)).toHaveAttribute('data-value', '2');
  await expect(page.getByText('Đã tạo v2 từ v1')).toBeVisible();
  expect(await versionsListed(page)).toEqual(['v2', 'v1']);
});

test('So sánh với shows only in the technical view', async ({ page }) => {
  await createWorkflow(page, 'So sánh');
  await expect(page.getByLabel('So sánh với')).toHaveCount(0);
  await page.getByRole('button', { name: /Kỹ thuật/ }).click();
  await expect(page.getByLabel('So sánh với')).toBeVisible();
});

test('Sửa: step list, canvas and inspector side by side under one bar', async ({
  page,
}) => {
  await createWorkflow(page, 'Ba vùng');
  await startEditing(page);
  const at = async (name: string) =>
    (await page.getByRole('complementary', { name }).boundingBox())!;
  const palette = await at('Danh mục bước');
  const inspector = await at('Thuộc tính');
  // The frame, not the drawing: the drawing may be wider and scroll inside it.
  const canvas = (await page.locator('.wf-editor-canvas').boundingBox())!;
  const bar = (await page
    .getByRole('group', { name: 'Lưu sơ đồ' })
    .boundingBox())!;
  // WF-163: left, middle, right; all start under the bar and reach the bottom of the window.
  expect(palette.x + palette.width).toBeLessThanOrEqual(canvas.x + 1);
  expect(canvas.x + canvas.width).toBeLessThanOrEqual(inspector.x + 1);
  for (const part of [palette, inspector]) {
    expect(part.y).toBeGreaterThanOrEqual(bar.y + bar.height - 1);
    expect(part.y + part.height).toBeGreaterThan(
      page.viewportSize()!.height - 4,
    );
  }
  // CR-019: the name and the check state are on the bar; nothing selected, the inspector says what to do.
  await expect(
    page.getByRole('heading', { level: 2, name: 'Ba vùng' }),
  ).toBeVisible();
  await expect(
    page.getByRole('button', { name: 'Kiểm tra sơ đồ' }),
  ).toContainText(/Hợp lệ|lỗi/);
  await expect(
    page.getByText('Bấm một bước hoặc một đường nối để xem và sửa.'),
  ).toBeVisible();
  // A step selected: its properties instead.
  await page
    .getByRole('group', { name: 'Sơ đồ đang sửa' })
    .getByRole('button', { name: 'Bấm chạy', exact: true })
    .focus();
  await expect(
    page.getByRole('button', { name: 'Xóa bước này' }),
  ).toBeVisible();
  // Closing hides the panel; the canvas takes its room.
  await page.getByRole('button', { name: 'Đóng thuộc tính' }).click();
  await expect(
    page.getByRole('complementary', { name: 'Thuộc tính' }),
  ).toBeHidden();
});

test('CR-019: the step list folds from a tab on the canvas edge; the inspector from its close button', async ({
  page,
}) => {
  await createWorkflow(page, 'Gấp');
  await startEditing(page);
  const bar = page.getByRole('group', { name: 'Lưu sơ đồ' });
  // No fold buttons on the bar.
  await expect(
    bar.getByRole('button', { name: /Thu gọn|Mở danh mục/ }),
  ).toHaveCount(0);
  const canvas = page.locator('.wf-editor-canvas');
  const list = page.getByRole('complementary', { name: 'Danh mục bước' });
  const before = (await canvas.boundingBox())!;

  // Open: the tab sits on the list's right edge, at the top of the canvas.
  const tab = page.getByRole('button', { name: 'Thu gọn danh mục bước' });
  const listBox = (await list.boundingBox())!;
  const tabBox = (await tab.boundingBox())!;
  expect(Math.abs(tabBox.x - (listBox.x + listBox.width))).toBeLessThan(3);
  expect(tabBox.y - before.y).toBeLessThan(20);

  // Folded: the list is gone and the tab is back on the canvas's left edge.
  await tab.click();
  await expect(list).toBeHidden();
  const after = (await canvas.boundingBox())!;
  expect(after.width).toBeGreaterThan(before.width + 200);
  const folded = (await page
    .getByRole('button', { name: 'Mở danh mục bước' })
    .boundingBox())!;
  expect(Math.abs(folded.x - after.x)).toBeLessThan(3);
  await page.getByRole('button', { name: 'Mở danh mục bước' }).click();
  await expect(list).toBeVisible();

  // The inspector closes from its own button and comes back with a selected step.
  const inspector = page.getByRole('complementary', { name: 'Thuộc tính' });
  await inspector
    .getByRole('button', { name: 'Đóng khung thuộc tính' })
    .click();
  await expect(inspector).toBeHidden();
  await page
    .getByRole('group', { name: 'Sơ đồ đang sửa' })
    .getByRole('button', { name: 'Bấm chạy', exact: true })
    .click();
  await expect(inspector).toBeVisible();
  await inspector.getByRole('button', { name: 'Đóng thuộc tính' }).click();
  await expect(inspector).toBeHidden();

  // Dragging a step or a wire does not open it again.
  const step = page.getByRole('group', { name: 'Sơ đồ đang sửa' }).getByRole('button', { name: 'Bấm chạy', exact: true });
  const box = (await step.boundingBox())!;
  await page.mouse.move(box.x + 40, box.y + 20);
  await page.mouse.down();
  await page.mouse.move(box.x + 120, box.y + 80, { steps: 6 });
  await page.mouse.up();
  await expect(inspector).toBeHidden();

  // The ordinary arrow on the canvas, not the white grab hand.
  expect(
    await page
      .locator('.wf-canvas-edit')
      .evaluate((el) => getComputedStyle(el).cursor),
  ).toBe('auto');
});

test('CR-019: the check state on the bar lists the problems', async ({
  page,
}) => {
  await createWorkflow(page, 'Trạng thái');
  await startEditing(page);
  await page.getByRole('button', { name: 'Thêm bước Kiểm tra' }).click();
  const check = page.getByRole('button', { name: 'Kiểm tra sơ đồ' });
  await expect(check).toContainText(/lỗi/);
  await check.click();
  await expect(
    page.getByRole('heading', { name: 'Kiểm tra sơ đồ' }),
  ).toBeVisible();
  await expect(
    page.getByRole('dialog').getByRole('listitem').first(),
  ).toBeVisible();
});

test('CR-019: Thêm puts the step in the middle of the screen; its dialog waits for the user', async ({
  page,
}) => {
  await createWorkflow(page, 'Giữa');
  await startEditing(page);
  const frame = (await page.locator('.wf-editor-canvas').boundingBox())!;
  await page.getByRole('button', { name: 'Thêm bước Kiểm tra' }).click();
  await expect(
    page
      .getByRole('group', { name: 'Sơ đồ đang sửa' })
      .getByRole('button', { name: /^Kiểm tra/ }),
  ).toBeVisible();
  // Owner 10/12/2026: no dialog until the step is picked.
  await expect(page.getByRole('dialog')).toHaveCount(0);
  const step = (await page
    .getByRole('group', { name: 'Sơ đồ đang sửa' })
    .getByRole('button', { name: /^Kiểm tra/ })
    .boundingBox())!;
  const middle = { x: step.x + step.width / 2, y: step.y + step.height / 2 };
  expect(Math.abs(middle.x - (frame.x + frame.width / 2))).toBeLessThan(60);
  expect(Math.abs(middle.y - (frame.y + frame.height / 2))).toBeLessThan(80);
});

test('CR-019: dragging empty space moves the view; the drawing reaches past the frame', async ({
  page,
}) => {
  await createWorkflow(page, 'Kéo');
  await startEditing(page);
  const frame = page.locator('.wf-canvas-edit');
  const box = (await frame.boundingBox())!;
  // At least one frame of room on each side of the steps.
  const svg = (await page
    .getByRole('group', { name: 'Sơ đồ đang sửa' })
    .boundingBox())!;
  expect(svg.width).toBeGreaterThan(box.width * 2);
  const start = await frame.evaluate((el) => ({
    left: el.scrollLeft,
    top: el.scrollTop,
  }));
  // An empty spot near the corner of the frame.
  const x = box.x + 30;
  const y = box.y + 30;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 120, y + 80, { steps: 4 });
  await page.mouse.up();
  const after = await frame.evaluate((el) => ({
    left: el.scrollLeft,
    top: el.scrollTop,
  }));
  expect(start.left - after.left).toBeCloseTo(120, -1);
  expect(start.top - after.top).toBeCloseTo(80, -1);
});

test('CR-019: Chạy thử runs the draft and says nothing is stored', async ({
  page,
}) => {
  await createWorkflow(page, 'Chạy thử');
  await startEditing(page);
  await page.getByRole('button', { name: 'Chạy thử' }).click();
  const dialog = page.getByRole('dialog');
  await expect(
    dialog.getByRole('heading', { name: 'Bản đang sửa, chưa lưu' }),
  ).toBeVisible();
  await expect(dialog).toContainText(
    'Chạy thử không lưu kết quả và không ghi vào Lịch sử.',
  );
  await dialog.getByRole('button', { name: 'Chạy thử' }).click();
  await expect(dialog.getByText('Chạy thử — không lưu kết quả')).toBeVisible();
  // CR-022: the result on the diagram; a picked step shows its own result.
  const onDiagram = dialog.getByRole('group', { name: 'Kết quả trên sơ đồ' });
  await expect(onDiagram.locator('.wf-node').first()).toBeVisible();
  await onDiagram.locator('.wf-node').first().click();
  // Feedback 10/12/2026: the details open in their own dialog, closed with Đóng.
  const detail = page.getByRole('dialog').filter({ hasText: 'Chi tiết bước' });
  await expect(detail).toContainText('Thiếu dữ liệu');
  await detail.getByRole('button', { name: 'Đóng' }).click();
  await expect(detail).toHaveCount(0);
});

test('CR-019: why Lưu thành phiên bản is off, in words', async ({ page }) => {
  await createWorkflow(page, 'Lý do');
  await startEditing(page);
  await expect(await saveVersion(page)).toBeDisabled();
  await page.keyboard.press('Escape');
  await expect(
    page.getByText(/Sơ đồ chưa khác v1. Cột, cấu hình đối soát và bộ tiêu chí/),
  ).toBeVisible();
});

test('the canvas zooms in steps and fits its frame, viewing and editing', async ({
  page,
}) => {
  await createWorkflow(page, 'Thu phóng');
  const zoom = page.getByRole('group', { name: 'Thu phóng sơ đồ' });
  const svg = page.getByRole('group', { name: /^Sơ đồ Thu phóng/ });
  const width = async () => (await svg.boundingBox())!.width;
  const at100 = await width();
  await zoom.getByRole('button', { name: 'Phóng to' }).click();
  await expect(zoom).toContainText('125 %');
  expect(await width()).toBeCloseTo(at100 * 1.25, 0);
  await zoom.getByRole('button', { name: 'Vừa khung' }).click();
  await expect(zoom).toContainText('Vừa khung');
  await expect(zoom.getByRole('button', { name: 'Vừa khung' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );

  await startEditing(page);
  await expect(page.getByRole('group', { name: 'Lưu sơ đồ' })).toBeVisible();
  const editZoom = page.getByRole('group', { name: 'Thu phóng sơ đồ' });
  await editZoom.getByRole('button', { name: 'Thu nhỏ' }).click();
  await expect(editZoom).toContainText('75 %');
});

test('Phiên bản: Khôi phục v1 makes v3 the same as v1; nothing is overwritten', async ({
  page,
}) => {
  await createWorkflow(page, 'Khôi phục');
  await makeNewVersion(page);
  await expect(versionSelect(page)).toHaveAttribute('data-value', '2');
  await expect(page.getByRole('button', { name: 'Chạy v2…' })).toBeVisible();
  await startEditing(page);
  await setDescription(page, 'bản 2');
  await (await saveVersion(page)).click();
  await expect(versionSelect(page)).toHaveAttribute('data-value', '2');

  await page.getByRole('tab', { name: 'Phiên bản' }).click();
  const row = (version: number) =>
    page.getByRole('row', { name: new RegExp(`^v${version} `) });
  await expect(row(2).getByText('Mới nhất')).toBeVisible();
  await expect(row(1).getByText('Đã lưu')).toBeVisible();
  await expect(
    row(2).getByRole('button', { name: 'Khôi phục v2' }),
  ).toHaveCount(0);

  await row(1).getByRole('button', { name: 'Khôi phục v1' }).click();
  await expect(page.getByText('Khôi phục v1 thành v3?')).toBeVisible();
  await page
    .getByRole('alertdialog')
    .getByRole('button', { name: 'Khôi phục v1' })
    .click();
  await expect(page.getByText('Đã tạo v3 giống hệt v1.')).toBeVisible();
  await expect(row(3).getByText('Mới nhất')).toBeVisible();
  await expect(row(3)).toContainText('Khôi phục từ v1');
  await expect(page.getByRole('row')).toHaveCount(4); // header + v3, v2, v1

  // v3 has v1's diagram: no description, where v2 has one.
  await page.getByRole('tab', { name: 'Tổng quan' }).click();
  await expect(page.getByText('Chưa có mô tả')).toBeVisible();
});

test('Phiên bản: Sửa on the newest row opens the editor on it', async ({
  page,
}) => {
  await createWorkflow(page, 'Sửa từ bảng');
  await page.getByRole('tab', { name: 'Phiên bản' }).click();
  await page.getByRole('button', { name: 'Sửa v1' }).click();
  await expect(
    page.getByRole('heading', { name: 'Sửa từ bảng' }),
  ).toBeVisible();
  await expect(page.getByText('Sửa v1', { exact: true })).toBeVisible();
});

test('edges carry a flowing dash, also when Windows turns animation effects off', async ({
  page,
}) => {
  await openWorkflowScreen(page, 'Đối soát theo đơn (HDCT ↔ BC)');
  const flow = page.locator('.wf-view-stage .wf-edge-flow');
  await expect(flow.first()).toBeAttached();
  expect(
    await flow.first().evaluate((el) => getComputedStyle(el).animationName),
  ).toBe('wf-edge-flow');
  // CR-019 (owner 10/12/2026): the flow stays when the system asks for less motion.
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await expect(flow.first()).toBeVisible();
  expect(
    await flow.first().evaluate((el) => getComputedStyle(el).animationDuration),
  ).toBe('1.2s');
});

test('CR-019: the diagram opens showing every step, without scrollbars; Ctrl + wheel and Ctrl + = / − / 0 zoom', async ({
  page,
}) => {
  await openWorkflowScreen(page, 'Đối soát theo đơn (HDCT ↔ BC)');
  const frame = page.locator('.wf-view-stage .wf-canvas');
  const box = (await frame.boundingBox())!;
  for (const node of await frame.locator('.wf-node').all()) {
    const b = (await node.boundingBox())!;
    expect(b.x).toBeGreaterThanOrEqual(box.x - 1);
    expect(b.x + b.width).toBeLessThanOrEqual(box.x + box.width + 1);
    expect(b.y).toBeGreaterThanOrEqual(box.y - 1);
    expect(b.y + b.height).toBeLessThanOrEqual(box.y + box.height + 1);
  }
  expect(await frame.evaluate((el) => el.offsetWidth - el.clientWidth)).toBe(0);

  const level = page.locator('.wf-zoom-level');
  const before = await level.textContent();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.keyboard.down('Control');
  await page.mouse.wheel(0, -100);
  await page.keyboard.up('Control');
  await expect(level).not.toHaveText(before!);
  await page.keyboard.press('Control+0');
  await expect(level).toHaveText('Vừa khung');
  await page.keyboard.press('Control+-');
  await expect(level).toHaveText('75 %');
});

test('CR-019: the editor opens with the steps in the middle of the canvas', async ({
  page,
}) => {
  await openWorkflowScreen(page, 'Đối soát theo đơn (HDCT ↔ BC)');
  await startEditing(page);
  const frame = page.locator('.wf-canvas-edit');
  await expect(frame.locator('.wf-node').first()).toBeVisible();
  const box = (await frame.boundingBox())!;
  // Every step is in view, after the catalog and step names have loaded.
  await expect
    .poll(async () => {
      let inside = 0;
      for (const node of await frame.locator('.wf-node').all()) {
        const b = (await node.boundingBox())!;
        if (
          b.x >= box.x - 1 &&
          b.x + b.width <= box.x + box.width + 1 &&
          b.y >= box.y - 1 &&
          b.y + b.height <= box.y + box.height + 1
        ) {
          inside += 1;
        }
      }
      return inside;
    })
    .toBe(await frame.locator('.wf-node').count());
});

test('the reconcile dialog: check state by the title, no sample-file pane, Hủy left of Lưu', async ({
  page,
}) => {
  await openWorkflowScreen(page, 'Đối soát theo đơn (HDCT ↔ BC)');
  await startEditing(page);
  await page
    .getByRole('group', { name: 'Sơ đồ đang sửa' })
    .getByRole('button', { name: /Đối soát/ })
    .first()
    .focus();
  await page.getByRole('button', { name: 'Cấu hình đối soát…' }).click();

  const dialog = page.getByRole('dialog');
  await expect(
    dialog.getByRole('status').filter({ hasText: /Hợp lệ|lỗi/ }),
  ).toBeVisible();
  // Owner 15/12/2026: no sample-file pane on the right.
  await expect(
    dialog.getByRole('region', { name: 'Xem trước trên tệp thật' }),
  ).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: /^Tệp mẫu/ })).toHaveCount(0);
  // The plain words for how each file is taken: BC is asked, HDCT was grouped
  // by its key in a Gom nhóm step, so nothing is asked for it.
  await expect(dialog.getByText('Khi một mã có nhiều dòng')).toHaveCount(1);
  await expect(dialog.getByText(/^Đã gom theo/)).toContainText(
    'ở bước Gom nhóm trước',
  );
  const cancel = (await dialog
    .getByRole('button', { name: 'Hủy' })
    .boundingBox())!;
  const save = (await dialog
    .getByRole('button', { name: 'Lưu', exact: true })
    .boundingBox())!;
  expect(cancel.x).toBeLessThan(save.x);
});

test("CR-019: a step's drawer says what it does; the runs badge stays left of it", async ({
  page,
}) => {
  await openWorkflowScreen(page, 'Đối soát theo đơn (HDCT ↔ BC)');
  await page
    .locator('.wf-view-stage [role=button]', { hasText: 'Đối soát' })
    .first()
    .click();
  const drawer = page.locator('.wf-drawer');
  await expect(drawer).toContainText(
    'Ghép hai tệp theo cấu hình “HDCT ↔ BC theo đơn”',
  );
  await expect(drawer).toContainText('Mã hóa đơn ↔ Mã chứng từ');
  await expect(drawer).toContainText('Nhận từ');
  // The badge and the drawer's close button do not overlap.
  const badge = (await page.locator('.wf-runs-anchor').boundingBox())!;
  const box = (await drawer.boundingBox())!;
  expect(badge.x + badge.width).toBeLessThanOrEqual(box.x);
  await drawer.getByRole('button', { name: 'Đóng chi tiết bước' }).click();
  await expect(drawer).toHaveCount(0);
});

test("CR-019: the line between a dialog's form and its preview drags, and moves with ← / →", async ({
  page,
}) => {
  await openWorkflowScreen(page, 'Đối soát theo đơn (HDCT ↔ BC)');
  await startEditing(page);
  await page
    .getByRole('group', { name: 'Sơ đồ đang sửa' })
    .getByRole('button', { name: /Đối soát/ })
    .first()
    .click();
  await page.getByRole('button', { name: 'Cấu hình đối soát…' }).click();
  const dialog = page.getByRole('dialog');
  const handle = dialog.getByRole('separator', {
    name: 'Kéo để đổi độ rộng hai khung',
  });
  const form = dialog.locator('.dialog-form');
  const before = (await form.boundingBox())!.width;
  const box = (await handle.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + 160, box.y + box.height / 2, { steps: 5 });
  await page.mouse.up();
  expect((await form.boundingBox())!.width).toBeGreaterThan(before + 100);
  const value = Number(await handle.getAttribute('aria-valuenow'));
  await handle.focus();
  await page.keyboard.press('ArrowLeft');
  await expect(handle).toHaveAttribute('aria-valuenow', String(value - 5));
  // The plain words for how each file is taken: BC is asked, HDCT was grouped
  // by its key in a Gom nhóm step, so nothing is asked for it.
  await expect(dialog.getByText('Khi một mã có nhiều dòng')).toHaveCount(1);
  await expect(dialog.getByText(/^Đã gom theo/)).toContainText(
    'ở bước Gom nhóm trước',
  );
});

test('CR-019: a wire dropped anywhere on a step connects to it; the step lights up first', async ({
  page,
}) => {
  await createWorkflow(page, 'Thả dây');
  await startEditing(page);
  await page.getByRole('button', { name: 'Thêm bước Tệp Excel' }).click();
  await page.getByRole('button', { name: 'Thêm bước Kiểm tra' }).click();
  const diagram = page.getByRole('group', { name: 'Sơ đồ đang sửa' });
  const edges = diagram.locator('path.wf-edge');
  const before = await edges.count();
  const excel = diagram
    .locator('.wf-node', { has: page.locator('text=Tệp Excel') })
    .first();
  const out = (await excel
    .locator('.wf-port-out circle')
    .first()
    .boundingBox())!;
  const check = diagram.getByRole('button', { name: /^Kiểm tra/ });
  const target = (await check.boundingBox())!;
  await page.mouse.move(out.x + out.width / 2, out.y + out.height / 2);
  await page.mouse.down();
  // The middle of the step, far from its input circle.
  await page.mouse.move(
    target.x + target.width * 0.6,
    target.y + target.height / 2,
    { steps: 6 },
  );
  await expect(check).toHaveClass(/is-drop-target/);
  await page.mouse.up();
  await expect(edges).toHaveCount(before + 1);
  await expect(check).not.toHaveClass(/is-drop-target/);
});

test('CR-019: a step drags from the list onto the canvas with the pointer', async ({
  page,
}) => {
  await createWorkflow(page, 'Kéo từ danh mục');
  await startEditing(page);
  const diagram = page.getByRole('group', { name: 'Sơ đồ đang sửa' });
  await expect(diagram.locator('.wf-node').first()).toBeVisible();
  const before = await diagram.locator('.wf-node').count();
  const item = page
    .locator('.wf-palette-item', { hasText: 'Kiểm tra' })
    .first()
    .locator('span')
    .first();
  const from = (await item.boundingBox())!;
  const canvas = (await page.locator('.wf-canvas-edit').boundingBox())!;
  await page.mouse.move(from.x + 10, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(
    canvas.x + canvas.width / 2,
    canvas.y + canvas.height / 2,
    { steps: 8 },
  );
  await expect(page.locator('.wf-palette-ghost')).toHaveText('Kiểm tra');
  await page.mouse.up();
  await expect(diagram.locator('.wf-node')).toHaveCount(before + 1);
  await expect(page.locator('.wf-palette-ghost')).toHaveCount(0);
  // The new step has no wires yet: its panel says why it is marked.
  await diagram.getByRole('button', { name: /^Kiểm tra, có lỗi/ }).click();
  await expect(page.locator('.wf-node-problems')).toContainText(
    'Bước này còn lỗi',
  );
});

test('the run dialog names each file by its declaration, not by its step id', async ({
  page,
}) => {
  await openWorkflowScreen(page, 'Đối soát theo đơn (HDCT ↔ BC)');
  await page.getByRole('button', { name: 'Chạy v1…' }).click();
  const files = page.getByRole('dialog').locator('.run-files li');
  await expect(files.first()).toContainText(
    /Hóa đơn chi tiết \(theo đơn\)|Báo cáo cuối ngày \(hóa đơn\)/,
  );
  await expect(
    files.filter({ hasText: 'Báo cáo cuối ngày (hóa đơn)' }),
  ).toContainText('· Tệp Excel');
});
