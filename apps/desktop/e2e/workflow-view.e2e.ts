import { expect, test } from '@playwright/test';
import { openWorkflowScreen } from './open';

// View mode of a workflow: steps move on the canvas (nothing saved), a step's
// settings open read-only, and the pencil in their header opens the editor.

test('a step opens read-only from the view; the pencil opens it in the editor', async ({ page }) => {
  await page.goto('/');
  await openWorkflowScreen(page, 'Đối soát theo đơn (HDCT ↔ BC)');

  const step = page.getByRole('button', { name: 'Đối soát hai bảng', exact: true });
  await step.click();
  await expect(page.getByRole('button', { name: 'Xem cấu hình' })).toBeVisible();
  await step.dblclick();

  const view = page.getByRole('dialog', { name: /Đối soát/ });
  await expect(view.locator('fieldset[disabled]')).toHaveCount(1);
  await expect(view.getByRole('textbox').first()).toBeDisabled();
  await expect(view.getByRole('button', { name: 'Lưu', exact: true })).toHaveCount(0);
  await view.getByRole('button', { name: 'Sửa', exact: true }).click();

  // The editor, with the same step's settings open and editable.
  await expect(page.getByRole('dialog').locator('fieldset[disabled]')).toHaveCount(0);
  await expect(page.getByRole('dialog').getByRole('button', { name: 'Lưu', exact: true })).toBeVisible();
});
