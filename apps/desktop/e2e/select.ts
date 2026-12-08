import { expect, type Locator, type Page } from "@playwright/test";

// The house Select is a Radix Select (CR-012, WF-119): a button that opens a
// listbox in a portal, with its value on `data-value`. Read its options like a
// user does: open, look, close with Esc.

/** The option texts of a Select. */
export async function optionTexts(page: Page, select: Locator): Promise<string[]> {
  await select.click();
  const list = page.getByRole("listbox");
  await expect(list).toBeVisible();
  const texts = await list.getByRole("option").allTextContents();
  await page.keyboard.press("Escape");
  await expect(list).toHaveCount(0);
  return texts;
}

/** Waits until a Select offers exactly one option named `text`. */
export async function expectOption(page: Page, select: Locator, text: string) {
  await select.click();
  await expect(page.getByRole("listbox").getByRole("option", { name: text, exact: true })).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("listbox")).toHaveCount(0);
}

/** Checks that a Select does not offer an option named `text`. */
export async function expectNoOption(page: Page, select: Locator, text: string) {
  await select.click();
  const list = page.getByRole("listbox");
  await expect(list.getByRole("option").first()).toBeVisible();
  await expect(list.getByRole("option", { name: text, exact: true })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(list).toHaveCount(0);
}
