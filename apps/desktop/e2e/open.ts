import { expect, type Page } from "@playwright/test";

/**
 * WF-166: the app opens on the workflow list; a card opens its workflow.
 * Opens the workflow named, or the first one listed.
 */
export async function openWorkflowScreen(page: Page, name?: string) {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Quy trình", exact: true })).toBeVisible();
  const card = name ? page.getByRole("listitem", { name, exact: true }) : page.getByRole("listitem").first();
  await card.getByRole("button").click();
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
}

/** WF-161: a new workflow starts from the list, on its name. */
export async function startNewWorkflow(page: Page) {
  await page.getByRole("navigation", { name: "Điều hướng chính" }).getByRole("button", { name: "Quy trình" }).click();
  await page.getByRole("button", { name: "Quy trình mới", exact: true }).click();
}
