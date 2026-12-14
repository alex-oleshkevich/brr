import AxeBuilder from '@axe-core/playwright';
import type { APIRequestContext, Page } from '@playwright/test';
import { expect, ready, test } from './fixtures';

const AXE_TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'];
const BULK_PREFIX = 'e2e-bulk-';
// More than one API page (100), so a list that reads only the first page shows fewer.
const BULK_COUNT = 130;
const BULK_TEMPLATE = 'chromium-headless';
const LAST_BULK = `${BULK_PREFIX}${BULK_COUNT - 1}`;
const PHONE = { width: 390, height: 844 };
const THEMES = ['light', 'dark'] as const;

const bulkName = (i: number) => `${BULK_PREFIX}${String(i).padStart(3, '0')}`;

async function axe(page: Page) {
  const { violations } = await new AxeBuilder({ page }).withTags(AXE_TAGS).analyze();
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join(' | ')}`)).toEqual([]);
}

async function bulkProfiles(request: APIRequestContext): Promise<{ id: string; name: string }[]> {
  const response = await request.get('/v1/profiles?limit=1000');
  const { profiles } = (await response.json()) as { profiles: { id: string; name: string }[] };
  return profiles.filter((p) => p.name.startsWith(BULK_PREFIX));
}

const bodyRows = (page: Page) => page.getByRole('table', { name: 'Profiles' }).locator('tbody tr');

test.describe.configure({ mode: 'serial' });

test.beforeAll(async ({ request }) => {
  const existing = new Set((await bulkProfiles(request)).map((p) => p.name));
  for (let i = 0; i < BULK_COUNT; i++) {
    if (existing.has(bulkName(i))) continue;
    const response = await request.post('/v1/profiles', { data: { name: bulkName(i), template: BULK_TEMPLATE } });
    expect(response.ok()).toBe(true);
  }
});

test.afterAll(async ({ request }) => {
  for (const profile of await bulkProfiles(request)) await request.delete(`/v1/profiles/${profile.id}`);
});

test('profiles: every profile past the first API page is listed, filtered and sorted', async ({ page, pageErrors }) => {
  await page.goto(`/profiles?q=${BULK_PREFIX}`);
  await ready(page);

  await expect(bodyRows(page)).toHaveCount(BULK_COUNT);
  await expect(page.getByRole('status').filter({ hasText: /^130 of \d+ profiles$/ })).toBeVisible();

  await page.getByRole('button', { name: 'Name' }).click();
  await expect(page).toHaveURL(/[?&]sort=name(&|$)/);
  await expect(bodyRows(page).first()).toContainText(bulkName(0));

  await page.getByRole('button', { name: 'Name' }).click();
  await expect(page).toHaveURL(/[?&]sort=-name(&|$)/);
  await expect(page.getByRole('columnheader', { name: 'Name' })).toHaveAttribute('aria-sort', 'descending');
  await expect(bodyRows(page).first()).toContainText(bulkName(BULK_COUNT - 1));
  expect(pageErrors).toEqual([]);
});

test('profiles: filters and sort come back from the URL, and Clear filters resets them', async ({ page, pageErrors }) => {
  await page.goto(`/profiles?q=${LAST_BULK.slice(0, -1)}&sort=-name`);
  await ready(page);

  await expect(page.getByRole('searchbox', { name: 'Filter profiles' })).toHaveValue(LAST_BULK.slice(0, -1));
  await expect(page.getByRole('columnheader', { name: 'Name' })).toHaveAttribute('aria-sort', 'descending');
  await expect(bodyRows(page)).toHaveCount(10);
  await expect(bodyRows(page).first()).toContainText(bulkName(129));

  await page.reload();
  await ready(page);
  await expect(bodyRows(page)).toHaveCount(10);

  await page.getByRole('button', { name: 'Clear filters' }).click();
  await expect(page.getByRole('searchbox', { name: 'Filter profiles' })).toHaveValue('');
  await expect(page).toHaveURL((url) => !url.searchParams.has('q'));
  expect(pageErrors).toEqual([]);
});

test('events: the order toggle flips the log and is kept in the URL', async ({ page, pageErrors }) => {
  await page.goto('/events');
  await ready(page);

  await page.getByRole('button', { name: 'Newest first' }).click();
  await expect(page).toHaveURL(/[?&]order=asc(&|$)/);
  await expect(page.getByRole('button', { name: 'Oldest first' })).toBeVisible();

  await page.reload();
  await ready(page);
  await expect(page.getByRole('button', { name: 'Oldest first' })).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test('runs: the log says its fixed order', async ({ page, pageErrors }) => {
  await page.goto('/runs');
  await ready(page);
  await expect(page.getByText('Newest first', { exact: true })).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test('command palette: Ctrl+K finds a profile past the first page and offers to launch it', async ({ page, pageErrors }) => {
  await page.goto('/');
  await ready(page);

  await page.keyboard.press('Control+k');
  const palette = page.getByRole('dialog', { name: 'Command palette' });
  await expect(palette).toBeVisible();
  await axe(page);

  await palette.getByRole('combobox').fill(LAST_BULK);
  await expect(palette.getByRole('option', { name: new RegExp(`^Launch ${LAST_BULK}`) })).toBeVisible();
  await palette.getByRole('option', { name: new RegExp(`^${LAST_BULK}`) }).click();
  await expect(page).toHaveURL(/\/profiles\/[^/?]+$/);
  await expect(palette).toBeHidden();

  await page.keyboard.press('Control+k');
  await palette.getByRole('combobox').fill('browser vers');
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL((url) => url.pathname === '/versions');
  expect(pageErrors).toEqual([]);
});

for (const theme of THEMES) {
  test(`navigation passes axe in the ${theme} theme, wide and on a phone`, async ({ page, pageErrors }) => {
    await page.emulateMedia({ colorScheme: theme });
    await page.goto('/profiles');
    await ready(page);
    await axe(page);

    await page.setViewportSize(PHONE);
    await page.getByRole('button', { name: 'Open navigation' }).click();
    const drawer = page.getByRole('dialog', { name: 'Navigation' });
    await expect(drawer.getByRole('link', { name: 'Profiles', exact: true })).toHaveAttribute('aria-current', 'page');
    await axe(page);

    await drawer.getByRole('link', { name: 'Templates', exact: true }).click();
    await expect(drawer).toBeHidden();
    await ready(page);
    await axe(page);
    expect(pageErrors).toEqual([]);
  });
}
