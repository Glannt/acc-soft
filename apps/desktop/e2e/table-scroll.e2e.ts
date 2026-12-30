import { expect, test } from "@playwright/test";
import { openWorkflowScreen } from "./open";

// Owner 15/12/2026: in a table only the data scrolls; the header rows and the
// first (identifying) column stay where they are.

// 1920×1080 at 100 %, and the same screen at the recommended 150 % (1280×720 CSS px).
for (const [width, height] of [
  [1920, 1080],
  [1280, 720],
]) {
test(`at ${width}×${height}, scrolling a result table moves the data, not its header rows or first column`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await page.getByRole("tab", { name: "Lịch sử" }).click();
  await page.getByRole("button", { name: /^Mở lần chạy/ }).first().click();

  // The reconcile table: two header rows.
  const frame = page.getByTestId("run-reconcile").locator(".table-frame").first();
  await expect(frame).toBeVisible();
  await expect(frame.locator("thead tr")).toHaveCount(2);
  // The frame follows the screen height instead of a fixed size.
  const frameHeight = await frame.evaluate((el) => el.getBoundingClientRect().height);
  expect(frameHeight).toBeLessThanOrEqual(height * 0.65 + 1);
  const at = (selector: string) =>
    frame.locator(selector).first().evaluate((el) => {
      const r = el.getBoundingClientRect();
      return { x: Math.round(r.x), y: Math.round(r.y) };
    });
  const heads = frame.locator("thead tr");
  const lastHead = heads.last().locator("th").first();
  // The narrow STT column and the code beside it stay together.
  const firstCell = "tbody tr td:first-child";
  const codeCell = "tbody tr td:nth-child(2)";

  const before = { head: await at("thead tr:first-child th:first-child"), sub: await lastHead.evaluate((el) => Math.round(el.getBoundingClientRect().y)), cell: await at(firstCell), code: await at(codeCell) };
  await frame.evaluate((el) => {
    el.scrollTop = 200;
    el.scrollLeft = 400;
  });
  const scrolled = await frame.evaluate((el) => ({ top: el.scrollTop, left: el.scrollLeft }));
  const after = { head: await at("thead tr:first-child th:first-child"), sub: await lastHead.evaluate((el) => Math.round(el.getBoundingClientRect().y)), cell: await at(firstCell), code: await at(codeCell) };

  // The header rows keep their place (and every header row stays below the one before).
  // Within 1 px: collapsed borders round.
  const near = (a: number, b: number) => expect(Math.abs(a - b)).toBeLessThanOrEqual(1);
  near(after.head.x, before.head.x);
  near(after.head.y, before.head.y);
  near(after.sub, before.sub);
  if ((await heads.count()) > 1) {
    expect(after.sub).toBeGreaterThan(after.head.y);
  }
  // The first column keeps its x when the table scrolls sideways.
  if (scrolled.left > 0) {
    near(after.cell.x, before.cell.x);
    near(after.code.x, before.code.x);
  }
  // Something did scroll, so the check means something.
  expect(scrolled.top + scrolled.left).toBeGreaterThan(0);
});
}
