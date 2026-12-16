import { expect, type Page } from "@playwright/test";

/**
 * WF-166: the app opens on the workflow list; a card opens its workflow.
 * Opens the workflow named, or the first one listed.
 */
export async function openWorkflowScreen(page: Page, name?: string) {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Quy trình", exact: true })).toBeVisible();
  const cards = page.getByRole("main").getByRole("listitem");
  const card = name ? cards.and(page.getByRole("listitem", { name, exact: true })) : cards.first();
  await card.getByRole("button").click();
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
}

/** WF-161: a new workflow starts from the list, on its name. */
export async function startNewWorkflow(page: Page) {
  // A workflow's page hides the side bar (owner, 15/12/2026): go back first.
  const back = page.getByRole("button", { name: "Về danh sách quy trình" });
  if (await back.isVisible()) {
    await back.click();
  } else {
    await page.getByRole("navigation", { name: "Điều hướng chính" }).getByRole("button", { name: "Quy trình" }).click();
  }
  await page.getByRole("button", { name: "Quy trình mới", exact: true }).click();
}

/** Sửa sits in the ⋯ menu of the workflow (CR-032). */
export async function startEditing(page: Page) {
  await page.getByRole("button", { name: "Thao tác với quy trình" }).click();
  await page.getByRole("menuitem", { name: "Sửa", exact: true }).click();
}

/** Tạo phiên bản mới sits in the ⋯ menu of the workflow. */
export async function makeNewVersion(page: Page) {
  await page.getByRole("button", { name: "Thao tác với quy trình" }).click();
  await page.getByRole("menuitem", { name: "Tạo phiên bản mới" }).click();
}

/** Lưu nháp, Tạo phiên bản mới and Bỏ bản nháp sit in the editor's ⋯ menu; returns the item. */
export async function editorMenuItem(page: Page, name: string) {
  await page.getByRole("button", { name: "Thao tác với bản đang sửa" }).click();
  return page.getByRole("menuitem", { name, exact: true });
}

/** Lưu and Hủy of the editor are in its ⋯ menu only (owner, 15/12/2026). */
export async function saveInEditor(page: Page) {
  await (await editorMenuItem(page, "Lưu")).click();
}

export async function cancelEditor(page: Page) {
  await (await editorMenuItem(page, "Hủy")).click();
}
