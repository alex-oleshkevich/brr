import type { APIRequestContext, Page } from '@playwright/test';
import { expect, ready, test } from './fixtures';

const PROXY_HOST = 'e2e-proxy.invalid';
const PROXY_PORT = '3128';
const EDITED_PORT = '3129';
const PROXY_PASSWORD = 'e2e-pass-9f2a';
const IMPORT_HOSTS = ['e2e-import-1.invalid', 'e2e-import-2.invalid'];
const POOL = 'e2e-pool';
const POOL_RENAMED = 'e2e-pool-renamed';
const LOGIN_SITE = 'e2e-links.example.com';
const LINK_PROFILE = 'e2e-login-user';
const CHECK_URL = `https://${LOGIN_SITE}/account`;
const TEMPLATE = 'e2e-stale-template';
const TEMPLATE_FROM_UI = 'e2e-stale-ui';
const SEED_TEMPLATE = 'chromium-headless';
const BITWARDEN_URL = 'https://127.0.0.1:1';
const COMPANION_FILE = 'brr-companion.zip';
const ATTACH_REFUSAL = 'The companion extension did not connect in time.';
const DELETE_WORD = 'delete';

const sheet = (page: Page, name: string | RegExp) => page.getByRole('dialog', { name });

// What `brr template update` does: the page learns of it only when it is looked at again.
async function changeFromOutside(page: Page, request: APIRequestContext, data: Record<string, unknown>) {
  const response = await request.patch(`/v1/templates/${TEMPLATE}`, { data: { template: TEMPLATE, ...data } });
  expect(response.ok(), await response.text()).toBe(true);
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
}

test.describe.configure({ mode: 'serial' });

test('proxies: add, edit and check a proxy in its sheet, then delete it', async ({ page, request, pageErrors }) => {
  await page.goto('/proxies');
  await ready(page);

  await page.getByRole('button', { name: 'Add proxy' }).click();
  const add = sheet(page, 'Add proxy');
  await add.getByLabel('Host').fill(PROXY_HOST);
  await add.getByLabel('Port').fill(PROXY_PORT);
  await add.getByLabel('Password (optional)').fill(PROXY_PASSWORD);
  await add.getByRole('button', { name: 'Add proxy' }).click();
  await expect(page.getByText('Proxy added')).toBeVisible();

  // A bogus host fails its first check, and the row says why.
  const row = page.getByRole('row', { name: new RegExp(PROXY_HOST) });
  await expect(row.getByText('Unhealthy')).toBeVisible();
  await expect(row.getByText(/could not connect/)).toBeVisible();

  await row.getByRole('button', { name: `http://${PROXY_HOST}:${PROXY_PORT}`, exact: true }).click();
  const edit = sheet(page, 'Edit proxy');
  await expect(edit.getByText('•••• 9f2a')).toBeVisible();
  await expect(edit.locator('input[type="password"]')).toHaveCount(0);
  await edit.getByLabel('Port').fill(EDITED_PORT);

  // Esc with unsaved edits asks first.
  await page.keyboard.press('Escape');
  const discard = page.getByRole('dialog', { name: 'Discard changes?' });
  await discard.getByRole('button', { name: 'Cancel' }).click();
  await expect(edit).toBeVisible();
  await edit.getByRole('button', { name: 'Save proxy' }).click();
  await expect(page.getByText('Proxy saved')).toBeVisible();
  await expect(page.getByRole('row', { name: new RegExp(`${PROXY_HOST}:${EDITED_PORT}`) })).toBeVisible();

  const edited = page.getByRole('row', { name: new RegExp(`${PROXY_HOST}:${EDITED_PORT}`) });
  const checked = page.waitForResponse((r) => r.url().endsWith('/check') && r.request().method() === 'POST');
  await edited.getByRole('button', { name: 'Check now' }).click();
  expect((await checked).ok()).toBe(true);
  await expect(edited.getByText('Unhealthy')).toBeVisible();

  await edited.getByRole('button', { name: `http://${PROXY_HOST}:${EDITED_PORT}`, exact: true }).click();
  await sheet(page, 'Edit proxy').getByRole('button', { name: 'Delete proxy' }).click();
  await page.getByRole('dialog', { name: /^Delete / }).getByRole('button', { name: 'Delete proxy' }).click();
  await expect(page.getByText('Proxy deleted')).toBeVisible();
  await expect(edited).toHaveCount(0);

  const { proxies } = await (await request.get('/v1/proxies')).json();
  expect(proxies.some((p: { host: string }) => p.host === PROXY_HOST)).toBe(false);
  expect(pageErrors).toEqual([]);
});

test('proxies: import a list, then filter and sort it from the URL', async ({ page, pageErrors }) => {
  await page.goto('/proxies');
  await ready(page);

  await page.getByRole('button', { name: 'Import' }).click();
  const importing = page.getByRole('dialog', { name: 'Bulk import proxies' });
  await importing.getByLabel('Proxies').fill(IMPORT_HOSTS.map((host) => `${host}:8080`).join('\n'));
  await importing.getByRole('button', { name: 'Import 2 proxies' }).click();
  await expect(page.getByText('Imported 2 proxies')).toBeVisible();

  await page.getByRole('searchbox', { name: 'Filter proxies' }).fill('e2e-import');
  await expect(page).toHaveURL(/[?&]q=e2e-import(&|$)/);
  await page.getByRole('button', { name: 'Proxy', exact: true }).click();
  await page.getByRole('button', { name: 'Proxy', exact: true }).click();
  await expect(page).toHaveURL(/[?&]sort=-proxy(&|$)/);

  await page.reload();
  await ready(page);
  const rows = page.getByRole('table', { name: 'Proxies' }).locator('tbody tr');
  await expect(page.getByRole('searchbox', { name: 'Filter proxies' })).toHaveValue('e2e-import');
  await expect(page.getByRole('columnheader', { name: 'Proxy' })).toHaveAttribute('aria-sort', 'descending');
  await expect(rows).toHaveCount(2);
  await expect(rows.first()).toContainText(IMPORT_HOSTS[1]);
  await expect(page.getByRole('status').filter({ hasText: /^2 of \d+ proxies$/ })).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test('pools: create a pool from imported proxies, rename it, then delete it', async ({ page, request, pageErrors }) => {
  await page.goto('/proxies?view=pools');
  await ready(page);
  await expect(page.getByRole('link', { name: /^Pools/ })).toHaveAttribute('aria-current', 'page');

  await page.getByRole('button', { name: 'New pool' }).click();
  const create = sheet(page, 'New pool');
  await create.getByLabel('Name').fill(POOL);
  for (const host of IMPORT_HOSTS) await create.getByRole('checkbox', { name: new RegExp(host) }).check();
  await create.getByRole('button', { name: 'Create pool' }).click();
  await expect(page.getByText('Pool created')).toBeVisible();

  const row = page.getByRole('row', { name: new RegExp(POOL) });
  await expect(row).toContainText('0 of 2 healthy');
  await row.getByRole('button', { name: POOL, exact: true }).click();
  const edit = sheet(page, 'Edit pool');
  await edit.getByLabel('Name').fill(POOL_RENAMED);
  await edit.getByRole('button', { name: 'Save pool' }).click();
  await expect(page.getByText('Pool saved')).toBeVisible();

  await page.getByRole('searchbox', { name: 'Filter pools' }).fill(POOL_RENAMED);
  await expect(page).toHaveURL(/[?&]pq=/);
  const renamed = page.getByRole('row', { name: new RegExp(POOL_RENAMED) });
  await renamed.getByRole('button', { name: `Actions for ${POOL_RENAMED}` }).click();
  await page.getByRole('menuitem', { name: 'Delete…' }).click();
  await page.getByRole('dialog', { name: `Delete pool ${POOL_RENAMED}?` }).getByRole('button', { name: 'Delete pool' }).click();
  await expect(page.getByText('Pool deleted')).toBeVisible();
  await expect(page.getByText('No matching pools')).toBeVisible();

  const { proxies } = await (await request.get('/v1/proxies?limit=1000')).json();
  for (const p of proxies.filter((p: { host: string }) => IMPORT_HOSTS.includes(p.host))) await request.delete(`/v1/proxies/${p.id}`);
  expect(pageErrors).toEqual([]);
});

test('settings: Proxies keeps only the two health check fields and links to the page', async ({ page, pageErrors }) => {
  await page.goto('/settings/network');
  await ready(page);
  const dialog = page.locator('main');
  await expect(dialog.getByLabel('Check proxies every (min)')).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Add proxy' })).toHaveCount(0);

  await dialog.getByRole('link', { name: 'Open Proxies' }).click();
  await expect(page).toHaveURL((url) => url.pathname === '/proxies' && !url.searchParams.has('settings'));
  expect(pageErrors).toEqual([]);
});

test('logins: Bitwarden connect shows the daemon’s message when it fails', async ({ page, pageErrors }) => {
  await page.goto('/logins?view=bitwarden');
  await ready(page);
  await expect(page.getByRole('heading', { name: 'Connect Bitwarden' })).toBeVisible();

  await page.getByRole('radio', { name: 'Self-hosted' }).check();
  await page.getByLabel('Server URL').fill(BITWARDEN_URL);
  await page.getByLabel('Client ID').fill('user.e2e');
  await page.getByLabel('Client secret').fill('not-a-secret');
  await page.getByLabel('Master password').fill('not-a-password');
  await page.getByRole('button', { name: 'Connect' }).click();

  await expect(page.getByRole('alert')).toContainText(`The Bitwarden server ${BITWARDEN_URL}`);
  await expect(page.getByLabel('Master password')).toHaveValue('');
  expect(pageErrors).toEqual([]);
});

test('logins: a login links to its profiles and their login checks', async ({ page, request, pageErrors }) => {
  const profile = await (await request.post('/v1/profiles', { data: { name: LINK_PROFILE, template: SEED_TEMPLATE } })).json();
  const created = await request.post('/v1/credentials', { data: { site: LOGIN_SITE, username: 'e2e', password: 'hunter2', profile_ids: [profile.id] } });
  const credential = await created.json();
  const check = await request.post(`/v1/profiles/${profile.id}/login-checks`, {
    data: { profile: profile.id, site: `https://${LOGIN_SITE}`, url: CHECK_URL, credential_id: credential.id, expect_text: 'Signed in' },
  });
  expect(check.ok(), await check.text()).toBe(true);

  await page.goto('/logins');
  await ready(page);
  const row = page.getByRole('row', { name: new RegExp(LOGIN_SITE) });
  await expect(row.getByRole('link', { name: LINK_PROFILE })).toHaveAttribute('href', `/profiles/${profile.id}?tab=logins`);

  await row.getByRole('button', { name: `https://${LOGIN_SITE}`, exact: true }).click();
  const edit = sheet(page, `Login for ${LOGIN_SITE}`);
  await expect(edit.getByRole('checkbox', { name: LINK_PROFILE })).toBeChecked();
  await expect(edit.getByText(CHECK_URL)).toBeVisible();
  await edit.getByRole('link', { name: LINK_PROFILE }).click();
  await expect(page).toHaveURL(new RegExp(`/profiles/${profile.id}\\?tab=logins$`));
  await expect(page.getByRole('tab', { name: 'Logins & checks' })).toHaveAttribute('aria-selected', 'true');

  // Deleting a stored password is for good: the button waits for the typed word.
  await page.goto('/logins');
  await ready(page);
  await page.getByRole('button', { name: `Actions for https://${LOGIN_SITE}` }).click();
  await page.getByRole('menuitem', { name: 'Delete…' }).click();
  const confirm = page.getByRole('dialog', { name: /^Delete the login/ });
  await expect(confirm.getByRole('button', { name: 'Delete login' })).toBeDisabled();
  await confirm.getByLabel(`Type ${DELETE_WORD} to confirm`).fill(DELETE_WORD.toUpperCase());
  await confirm.getByRole('button', { name: 'Delete login' }).click();
  await expect(page.getByText('Login deleted')).toBeVisible();

  await request.delete(`/v1/profiles/${profile.id}`);
  expect(pageErrors).toEqual([]);
});

test('extensions: the companion extension downloads as a zip', async ({ page, pageErrors }) => {
  await page.goto('/extensions');
  await ready(page);
  await expect(page.getByRole('heading', { name: 'Companion extension' })).toBeVisible();

  const download = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Download companion zip' }).click();
  expect((await download).suggestedFilename()).toBe(COMPANION_FILE);
  expect(pageErrors).toEqual([]);
});

test('browsers: attach through the companion extension asks the daemon to wait for it', async ({ page, pageErrors }) => {
  let sent: unknown = null;
  // The real wait is 30 s for a click in another Chrome; the refusal it ends with is answered here at once.
  await page.route('**/v1/instances/attach', async (route) => {
    sent = route.request().postDataJSON();
    await route.fulfill({ status: 409, contentType: 'application/json', body: JSON.stringify({ code: 'Conflict', message: ATTACH_REFUSAL, details: {} }) });
  });
  await page.goto('/browsers');
  await ready(page);

  await page.getByRole('button', { name: 'Attach' }).click();
  const dialog = page.getByRole('dialog', { name: 'Attach a browser' });
  await dialog.getByRole('radio', { name: 'Extension' }).check();
  await expect(dialog.getByRole('link', { name: 'Get the companion extension' })).toHaveAttribute('href', '/extensions#companion');
  await dialog.getByRole('button', { name: 'Attach' }).click();

  await expect(dialog.getByRole('alert')).toContainText(ATTACH_REFUSAL);
  expect(sent).toEqual({ via: 'extension' });
  expect(pageErrors).toEqual([]);
});

test('templates: the editor follows a change made elsewhere, and warns instead when you have edits', async ({ page, request, pageErrors }) => {
  const base = await (await request.get(`/v1/templates/${SEED_TEMPLATE}`)).json();
  const created = await request.post('/v1/templates', { data: { name: TEMPLATE, settings: base.settings } });
  expect(created.ok(), await created.text()).toBe(true);

  try {
    await page.goto(`/templates/${TEMPLATE}`);
    await ready(page);

    await changeFromOutside(page, request, { description: 'Changed from the CLI' });
    await expect(page.getByText('Template updated')).toBeVisible();
    await expect(page.getByRole('alert').filter({ hasText: 'changed elsewhere while you were editing' })).toHaveCount(0);

    await page.getByLabel('Name', { exact: true }).fill(TEMPLATE_FROM_UI);
    await changeFromOutside(page, request, { description: 'Changed from the CLI again' });
    const stale = page.getByRole('alert').filter({ hasText: 'changed elsewhere while you were editing' });
    await expect(stale).toBeVisible();
    await expect(page.getByLabel('Name', { exact: true })).toHaveValue(TEMPLATE_FROM_UI);

    await stale.getByRole('button', { name: 'Discard my edits and reload' }).click();
    await expect(stale).toHaveCount(0);
    await expect(page.getByLabel('Name', { exact: true })).toHaveValue(TEMPLATE);
    expect(pageErrors).toEqual([]);
  } finally {
    await request.delete(`/v1/templates/${TEMPLATE}`);
  }
});

const LIBRARY_TABLES = [
  { path: '/templates', table: 'Templates', column: 'Name', filter: 'Filter templates', query: 'chrome' },
  { path: '/extensions', table: 'Extensions', column: 'Version', filter: null, query: '' },
  { path: '/logins', table: 'Logins', column: 'Username', filter: null, query: '' },
  { path: '/proxies', table: 'Proxies', column: 'Latency', filter: null, query: '' },
  { path: '/proxies?view=pools', table: 'Proxy pools', column: 'Mode', filter: null, query: '' },
  { path: '/versions', table: 'Installed browser versions', column: 'State', filter: 'Filter browser versions', query: 'chrome' },
];

for (const { path, table, column, filter, query } of LIBRARY_TABLES) {
  test(`${path}: a column sorts, and the sort survives a reload`, async ({ page, pageErrors }) => {
    await page.goto(path);
    await ready(page);
    const header = page.getByRole('table', { name: table }).getByRole('columnheader', { name: column });

    await header.getByRole('button').click();
    await expect(header).toHaveAttribute('aria-sort', /ascending|descending/);
    const sorted = await header.getAttribute('aria-sort');
    await expect(page).toHaveURL(/[?&]p?sort=/);
    if (filter) {
      await page.getByRole('searchbox', { name: filter }).fill(query);
      await expect(page).toHaveURL(new RegExp(`[?&]q=${query}`));
    }

    await page.reload();
    await ready(page);
    await expect(page.getByRole('table', { name: table }).getByRole('columnheader', { name: column })).toHaveAttribute('aria-sort', sorted!);
    if (filter) await expect(page.getByRole('searchbox', { name: filter })).toHaveValue(query);
    expect(pageErrors).toEqual([]);
  });
}
