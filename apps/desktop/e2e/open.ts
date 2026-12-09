import { expect, type Page } from "@playwright/test";

/**
 * WF-166: the app opens on the workflow list; a card opens its workflow.
 * Opens the first workflow listed, as the screen used to on its own.
 */
export async function openWorkflowScreen(page: Page) {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Quy trình", exact: true })).toBeVisible();
  await page.getByRole("listitem").first().getByRole("button").click();
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
}
