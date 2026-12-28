import { expect, test } from "@playwright/test";
import { openWorkflowScreen, startEditing } from "./open";

// CR-046 §6, §7 (UX-01): every step on offer says when to use it and has a
// guide button of its own; codes stay in the technical view.
test("the step list tells when to use each step and offers its guide", async ({ page }) => {
  await page.goto("/");
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await startEditing(page);
  const items = page.locator(".wf-palette-item");
  const count = await items.count();
  expect(count).toBeGreaterThan(8);
  for (let i = 0; i < count; i++) {
    const item = items.nth(i);
    const name = (await item.locator(".wf-palette-name").innerText()).trim();
    await expect(item.getByRole("button", { name: `Hướng dẫn: ${name}`, exact: true })).toBeVisible();
    await expect(item.locator("p").first()).not.toBeEmpty();
    await expect(item.locator("code")).toHaveCount(0);
  }
  await expect(items.filter({ hasText: "Dò và ghép bảng" })).toContainText("Giống trong Excel: VLOOKUP");

  const list = page.locator("#wf-palette");
  expect(await list.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
  await page.getByRole("group", { name: "Sơ đồ đang sửa" }).getByRole("button", { name: /^Gom dòng/ }).first().click();
  await expect(page.getByText("Hướng dẫn", { exact: true })).toBeVisible();
  if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
});
