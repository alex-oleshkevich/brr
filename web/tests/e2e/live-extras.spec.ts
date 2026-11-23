import AxeBuilder from '@axe-core/playwright';
import type { Page } from '@playwright/test';
import { expect, ready, seed, test } from './fixtures';

const AXE_TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'];

async function axe(page: Page) {
  const { violations } = await new AxeBuilder({ page }).withTags(AXE_TAGS).analyze();
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join(' | ')}`)).toEqual([]);
}

test('live view: Send login waits for control, then lists the vault logins in an accessible dialog', async ({ page, pageErrors }) => {
  const { instanceId, tabId } = seed();
  await page.goto(`/browsers/${instanceId}?tab=${tabId}`);
  await ready(page);

  const send = page.getByRole('button', { name: 'Send login' });
  await expect(send).toBeDisabled();
  await expect(send).toHaveAttribute('title', /Take control/);

  await page.getByRole('button', { name: 'Take control' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Take control' }).click();
  await expect(send).toBeEnabled();

  await send.click();
  const dialog = page.getByRole('dialog', { name: 'Send login' });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel('Filter logins')).toBeVisible();
  await expect(dialog.getByRole('checkbox', { name: 'Also submit' })).toBeChecked();
  await expect(dialog.locator('[aria-busy="true"]')).toHaveCount(0);
  // Either the vault has logins to pick from or it says it is empty.
  await expect(dialog.getByRole('radio').first().or(dialog.getByText('No logins in the vault yet.'))).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Send', exact: true })).toBeDisabled();
  await axe(page);

  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(dialog).toBeHidden();
  expect(pageErrors).toEqual([]);
});

test('the standalone viewer shows the tab alone, without the app navigation', async ({ page, pageErrors }) => {
  const { instanceId, tabId } = seed();
  await page.goto(`/browsers/${instanceId}/view?tab=${tabId}`);

  await expect(page.getByRole('heading', { level: 1, name: /^Live view/ })).toBeAttached();
  await expect(page.getByRole('navigation')).toHaveCount(0);
  await expect(page.getByRole('banner')).toHaveCount(0);
  await expect(page.getByRole('link', { name: 'Skip to content' })).toHaveCount(0);
  await expect(page.getByRole('img', { name: /^Live view of/ }).or(page.locator('[aria-busy="true"]')).first()).toBeAttached();
  await axe(page);
  expect(pageErrors).toEqual([]);
});
