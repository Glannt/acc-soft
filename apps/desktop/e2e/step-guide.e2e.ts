import { expect, test } from "@playwright/test";
import { openWorkflowScreen, startEditing } from "./open";

// CR-046 §6, §7 (UX-01): every step on offer says when to use it and has a
// guide button of its own; codes stay in the technical view.
test("the step list tells when to use each step and offers its guide", async ({ page }) => {
  await page.goto("/");
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await startEditing(page);
  const items = page.locator(".wf-palette-item");
  await expect(items.first()).toBeVisible();
  const count = await items.count();
  expect(count).toBeGreaterThan(8);
  for (let i = 0; i < count; i++) {
    const item = items.nth(i);
    const name = (await item.locator(".wf-palette-name").innerText()).trim();
    await expect(item.getByRole("button", { name: `Hướng dẫn: ${name}`, exact: true })).toBeVisible();
    // Owner, 28/12/2026: the text is in the popover, not in the list.
    await expect(item).toHaveText(new RegExp(`^${name}\\s*Thêm$`));
  }
  const list = page.locator("#wf-palette");
  expect(await list.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);

  // Under the pointer it shows; gone, it closes.
  const guide = page.getByRole("dialog", { name: "Hướng dẫn: Dò và ghép bảng" });
  const help = items.filter({ hasText: "Dò và ghép bảng" }).getByRole("button", { name: /^Hướng dẫn/ });
  await help.hover();
  await expect(guide).toContainText("Giống trong Excel: VLOOKUP");
  if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
  // It stays while the pointer goes into it.
  await guide.hover();
  await page.waitForTimeout(300);
  await expect(guide).toBeVisible();
  await page.mouse.move(700, 600);
  await expect(guide).toHaveCount(0);

  // A click keeps it until a click elsewhere, and adds or drags nothing.
  const steps = page.getByRole("group", { name: "Sơ đồ đang sửa" }).locator(".wf-node");
  const before = await steps.count();
  await help.click();
  await page.mouse.move(700, 600);
  await page.waitForTimeout(300);
  await expect(guide).toBeVisible();
  await page.mouse.click(700, 700);
  await expect(guide).toHaveCount(0);
  await expect(steps).toHaveCount(before);
});

test("a step's settings have the guide in their header", async ({ page }) => {
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await startEditing(page);
  await page.getByRole("group", { name: "Sơ đồ đang sửa" }).getByRole("button", { name: "Gom dòng", exact: true }).first().focus();
  const inspector = page.getByRole("complementary", { name: "Thuộc tính" });
  await inspector.getByRole("button", { name: "Chọn cách gom…" }).click();
  const settings = page.getByRole("dialog", { name: "Gom các dòng thành một dòng mỗi nhóm" });
  await expect(settings.getByText("Lấy 1 lần: số ghi lặp")).toHaveCount(0);
  await settings.getByRole("button", { name: "Hướng dẫn: Gom dòng" }).click();
  const guide = page.getByRole("dialog", { name: "Hướng dẫn: Gom dòng" });
  await expect(guide).toContainText("Lấy 1 lần: số ghi lặp trên mọi dòng của đơn");
  // The click elsewhere closes the guide only.
  await settings.getByRole("heading").click();
  await expect(guide).toHaveCount(0);
  await expect(settings).toBeVisible();
});
