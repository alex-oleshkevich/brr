import type { Page } from '@playwright/test';
import { expect, ready, seed, test } from './fixtures';

const NOW = Date.now();
const DAY_MS = 86_400_000;
const NARROW = { width: 390, height: 844 };
const BALANCE_ERROR = '2captcha says the API key does not exist';
const HOSTILE_LINE = '\u001b[31mred alert\u001b[0m <b>not bold</b> <img src=x onerror=alert(1)>';
const HOST_NAME = 'e2e-host';
const HOST_URL = 'ssh://nobody@192.0.2.1';
const STORAGE_REJECTED = 'Connected to https://s3.example.com, but the access key or secret was rejected';

const solve = (id: string, site: string, type: string, result: 'solved' | 'failed', ageMs: number) => ({
  id,
  site,
  type,
  result,
  provider: '2captcha',
  cost_usd_micros: result === 'solved' ? 2990 : 0,
  duration_ms: 12_400,
  error: result === 'failed' ? 'ERROR_CAPTCHA_UNSOLVABLE' : null,
  ts: NOW - ageMs,
});

// A toast that sits over a row keeps the pointer from reaching it, and hovering pauses its timer.
async function dismissToast(page: Page, text: string) {
  const item = page.getByRole('region', { name: 'Status messages' }).locator('.toast').filter({ hasText: text });
  await item.getByRole('button', { name: 'Dismiss' }).click();
  await expect(item).toHaveCount(0);
}

async function noOverflow(page: Page) {
  const { scrollWidth, clientWidth } = await page.evaluate(() => ({ scrollWidth: document.documentElement.scrollWidth, clientWidth: document.documentElement.clientWidth }));
  expect(scrollWidth, 'horizontal scroll').toBeLessThanOrEqual(clientWidth);
}

test.describe.configure({ mode: 'serial' });

test('captcha page: spend, stats, a balance error and the solve log filters', async ({ page, pageErrors }) => {
  await page.route('**/v1/captcha/settings', (route) =>
    route.fulfill({
      json: { api_key: { set: true, hint: '…1234' }, provider: '2captcha', default_policy: 'auto', daily_usd_micros: 5_000_000, daily_solves: 200, human_wait_s: 300, spent_today_usd_micros: 4_500_000, solves_today: 12 },
    }),
  );
  await page.route('**/v1/captcha/stats?*', (route) => {
    const days = Number(new URL(route.request().url()).searchParams.get('days'));
    return route.fulfill({
      json: { days: Array.from({ length: days }, (_, i) => ({ day: `d${i}`, start_ms: NOW - (days - i) * DAY_MS, solves: 3, failures: 1, spend_usd_micros: 9000 })) },
    });
  });
  await page.route('**/v1/captcha/balance', (route) =>
    route.fulfill({ status: 400, json: { code: 'InvalidArgument', message: `invalid \`api_key\`: ${BALANCE_ERROR}`, details: { field: 'api_key', message: BALANCE_ERROR } } }),
  );
  await page.route('**/v1/captcha/solves?*', (route) =>
    route.fulfill({
      json: {
        solves: [solve('s1', 'shop.example.com', 'turnstile', 'solved', 60_000), solve('s2', 'news.example.org', 'recaptcha_v2', 'failed', 120_000), solve('s3', 'shop.example.com', 'hcaptcha', 'solved', 180_000)],
        next_cursor: null,
      },
    }),
  );

  await page.goto('/captcha');
  await ready(page);
  const main = page.locator('main');

  await expect(main.getByText('$4.50', { exact: true })).toBeVisible();
  await expect(main.getByText('of $5.00 a day')).toBeVisible();
  await expect(main.getByText('75%', { exact: true })).toBeVisible();
  await expect(main.getByText('Unknown', { exact: true })).toBeVisible();
  await expect(main.getByRole('status').filter({ hasText: `Couldn't check the balance: ${BALANCE_ERROR}` })).toBeVisible();
  const balanceCall = page.waitForRequest('**/v1/captcha/balance');
  await main.getByRole('button', { name: 'Refresh' }).click();
  await balanceCall;

  await expect(main.getByText('21 of 28 in 7 days')).toBeVisible();
  const longer = page.waitForRequest((r) => r.url().includes('/v1/captcha/stats') && r.url().includes('days=30'));
  await main.getByRole('radio', { name: '30 days' }).click();
  await longer;
  await expect(main.getByText('90 of 120 in 30 days')).toBeVisible();
  await expect(page).toHaveURL(/[?&]days=30/);

  const log = main.getByRole('table', { name: 'Captcha solves', exact: true });
  await expect(main.getByText('Newest first')).toBeVisible();
  await expect(log.getByRole('row')).toHaveCount(4);
  await main.getByRole('combobox', { name: 'Result' }).selectOption('failed');
  await expect(log.getByRole('row')).toHaveCount(2);
  await expect(log.getByText('news.example.org')).toBeVisible();
  await main.getByRole('button', { name: 'Clear filters' }).first().click();
  await main.getByRole('combobox', { name: 'Type' }).selectOption('hcaptcha');
  await expect(log.getByRole('row')).toHaveCount(2);
  await main.getByRole('button', { name: 'Clear filters' }).first().click();
  await main.getByRole('searchbox', { name: 'Filter solves' }).fill('shop');
  await expect(log.getByRole('row')).toHaveCount(3);
  await main.getByRole('searchbox', { name: 'Filter solves' }).fill('nothing-matches');
  await expect(main.getByRole('heading', { name: 'No matching solves' })).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test('captcha page: with no key it says solving is off and links to Settings', async ({ page, pageErrors }) => {
  await page.goto('/captcha');
  await ready(page);

  await expect(page.getByText('Captcha solving is off until you add a 2captcha key.')).toBeVisible();
  await expect(page.getByRole('link', { name: 'Add a key in Settings' })).toHaveAttribute('href', /\/settings\/captcha/);
  await expect(page.getByRole('table', { name: 'Captcha solves', exact: true }).or(page.getByRole('heading', { name: 'No captchas solved yet' })).first()).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test('agents connect: auth status and snippets for each agent copy to the clipboard', async ({ page, context, pageErrors }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.goto('/agents/connect');
  await ready(page);
  const main = page.locator('main');

  await expect(main.getByTestId('access-status')).toContainText('Open');
  await expect(main.getByTestId('access-status')).toContainText('Not set');

  await expect(main.getByLabel('MCP server entry', { exact: true })).toHaveText('{"command":"brr","args":["mcp"]}');
  await main.getByRole('button', { name: 'Copy MCP server entry' }).click();
  await expect(page.getByText('Copied', { exact: true })).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('{"command":"brr","args":["mcp"]}');

  await main.getByRole('tab', { name: 'Codex' }).click();
  await expect(main.getByLabel('MCP config for Codex', { exact: true })).toContainText('[mcp_servers.brr]');
  await main.getByRole('tab', { name: 'MCP over HTTP' }).click();
  await expect(main.getByLabel('HTTP MCP URL', { exact: true })).toHaveText(/\/mcp$/);
  await main.getByRole('tab', { name: 'Playwright' }).click();
  await expect(main.getByLabel('CDP URL', { exact: true })).toHaveText(/^ws:\/\/.+\/cdp$/);
  await main.getByRole('tab', { name: 'REST' }).click();
  await expect(page).toHaveURL(/[?&]agent=rest/);
  await expect(main.getByLabel('REST base URL', { exact: true })).toHaveText(/\/v1$/);
  await expect(main.getByLabel('Client header name', { exact: true })).toHaveText('Brr-Client');
  await main.getByRole('button', { name: 'Test the REST API' }).click();
  await expect(page.getByRole('status').filter({ hasText: 'The REST API answered' })).toBeVisible();
  await expect(main.getByLabel('Install the brr skill', { exact: true })).toHaveText('brr skill install');
  expect(pageErrors).toEqual([]);
});

test('agents connect: with an operator key and OAuth it says both, with the consequence', async ({ page, pageErrors }) => {
  await page.route('**/v1/system/info', async (route) => {
    const body = await (await route.fetch()).json();
    return route.fulfill({ json: { ...body, auth: { enabled: true, oauth: true, public_url: 'https://brr.example.com' } } });
  });
  await page.goto('/agents/connect');
  await ready(page);

  await expect(page.getByTestId('access-status')).toContainText('Operator key and OAuth');
  await expect(page.getByTestId('access-status')).toContainText('Served at https://brr.example.com');
  await expect(page.getByLabel('Claude Code OAuth command', { exact: true })).toHaveText('claude mcp add --transport http brr https://brr.example.com/mcp');
  expect(pageErrors).toEqual([]);
});

test('agents clients: Disconnect asks first, then ends the client', async ({ page, request, pageErrors }) => {
  const label = `e2e-agent-${Date.now()}`;
  const client = (await (await request.post('/v1/clients', { data: { label, kind: 'rest' } })).json()) as { id: string };

  await page.goto('/agents/clients');
  await ready(page);
  const table = page.getByRole('table', { name: 'Connected clients' });
  const row = table.getByRole('row', { name: new RegExp(label) });
  await expect(row).toBeVisible();

  await row.getByRole('button', { name: 'Disconnect' }).click();
  const confirm = page.getByRole('dialog', { name: `Disconnect ${label}?` });
  await expect(confirm).toBeVisible();
  await confirm.getByRole('button', { name: 'Cancel' }).click();
  await expect(row).toBeVisible();

  await row.getByRole('button', { name: 'Disconnect' }).click();
  await confirm.getByRole('button', { name: 'Disconnect' }).click();
  await expect(page.getByText(`Disconnected ${label}`)).toBeVisible();
  await expect(row).toHaveCount(0);
  const { clients } = (await (await request.get('/v1/clients')).json()) as { clients: { id: string }[] };
  expect(clients.some((c) => c.id === client.id)).toBe(false);
  expect(pageErrors).toEqual([]);
});

test('agents clients: Revoke removes a signed-in agent after a confirm', async ({ page, pageErrors }) => {
  const grant = { id: 'grant-e2e', client_name: 'Claude Code', redirect_host: 'localhost', created_at: NOW - DAY_MS, last_used_at: NOW - 60_000 };
  let revoked: string | null = null;
  await page.route('**/v1/oauth/grants', (route) => route.fulfill({ json: { grants: revoked ? [] : [grant] } }));
  await page.route('**/v1/oauth/grants/*', (route) => {
    revoked = new URL(route.request().url()).pathname.split('/').pop() ?? null;
    return route.fulfill({ json: {} });
  });

  await page.goto('/agents/clients');
  await ready(page);
  const table = page.getByRole('table', { name: 'Signed-in agents' });
  await table.getByRole('row', { name: /Claude Code/ }).getByRole('button', { name: 'Revoke' }).click();
  const confirm = page.getByRole('dialog', { name: 'Revoke Claude Code?' });
  await confirm.getByRole('button', { name: 'Revoke' }).click();

  await expect(page.getByText('Revoked Claude Code')).toBeVisible();
  expect(revoked).toBe(grant.id);
  await expect(page.getByRole('row', { name: /Claude Code/ })).toHaveCount(0);
  expect(pageErrors).toEqual([]);
});

test('hosts: add in a sheet, check, edit and delete; an unreachable host says why', async ({ page, request, pageErrors }) => {
  test.setTimeout(90_000);
  await page.goto('/hosts');
  await ready(page);

  await page.locator('main').getByRole('button', { name: 'Add host' }).first().click();
  const sheet = page.getByRole('dialog', { name: 'Add host' });
  await sheet.getByLabel('Name').fill(HOST_NAME);
  await sheet.getByLabel('SSH URL').fill('not a url');
  await sheet.getByRole('button', { name: 'Add host' }).click();
  await expect(sheet.getByText('Enter ssh://user@host or ssh://user@host:port.')).toBeVisible();
  await sheet.getByLabel('SSH URL').fill(HOST_URL);
  await sheet.getByLabel('Max browsers').fill('2');
  await sheet.getByRole('button', { name: 'Add host' }).click();
  await dismissToast(page, 'Host added');

  const row = page.getByRole('table', { name: 'Hosts' }).getByRole('row', { name: new RegExp(HOST_NAME) });
  await expect(row.getByText('Unreachable')).toBeVisible({ timeout: 45_000 });
  await expect(row.getByText(/did not answer/)).toBeVisible();
  await expect(row.getByText('0 of 2')).toBeVisible();

  await row.getByRole('button', { name: 'Check now' }).click();
  await expect(row.getByText('Unreachable')).toBeVisible({ timeout: 45_000 });

  await row.getByRole('button', { name: `Actions for ${HOST_NAME}` }).click();
  await page.getByRole('menuitem', { name: 'Edit…' }).click();
  const edit = page.getByRole('dialog', { name: 'Edit host' });
  await edit.getByLabel('Max browsers').fill('3');
  await edit.getByRole('button', { name: 'Save host' }).click();
  await dismissToast(page, 'Host saved');
  await expect(row.getByText('0 of 3')).toBeVisible();

  await row.getByRole('button', { name: `Actions for ${HOST_NAME}` }).click();
  await page.getByRole('menuitem', { name: 'Delete…' }).click();
  await page.getByRole('dialog', { name: `Delete host ${HOST_NAME}?` }).getByRole('button', { name: 'Delete host' }).click();
  await expect(page.getByText('Host deleted')).toBeVisible();
  await expect(row).toHaveCount(0);
  const { hosts } = (await (await request.get('/v1/hosts')).json()) as { hosts: { name: string }[] };
  expect(hosts.some((h) => h.name === HOST_NAME)).toBe(false);
  expect(pageErrors).toEqual([]);
});

test('storage page: the backend test error, every backup, and the Clean now preview', async ({ page, pageErrors }) => {
  await page.route('**/v1/storage/backend', (route) =>
    route.fulfill({
      json: { backend: 's3', local_root: '/tmp/x', endpoint: 'https://s3.example.com', region: 'auto', bucket: 'brr', access_key_id: 'AKIAE2E', path_style: false, secret_access_key: { set: true, hint: '…9f' } },
    }),
  );
  await page.route('**/v1/storage/backend/test', (route) =>
    route.fulfill({ status: 503, json: { code: 'StorageUnavailable', message: `storage backend unavailable: ${STORAGE_REJECTED}`, details: {} } }),
  );
  await page.route('**/v1/backups', (route) =>
    route.fulfill({
      json: {
        backups: [
          { id: 'b1', profile_id: seed().profileId, profile_name: 'e2e-seed', profile_deleted: false, created_at: NOW - DAY_MS, size_bytes: 5_242_880, backend: 's3', location: 'x' },
          { id: 'b2', profile_id: '01ZZZZZZZZZZZZZZZZZZZZZZZZ', profile_name: 'gone-profile', profile_deleted: true, created_at: NOW - 2 * DAY_MS, size_bytes: 1024, backend: 'local', location: 'y' },
        ],
      },
    }),
  );
  await page.route('**/v1/retention/sweep', (route) =>
    route.fulfill({
      json: { dry_run: true, bytes: 3_145_728, groups: [{ rule: 'artifacts_age', bytes: 3_145_728, items: [{ id: 'a1', kind: 'artifact', label: 'old-screenshot.png', bytes: 3_145_728 }] }] },
    }),
  );

  await page.goto('/storage');
  await ready(page);
  const main = page.locator('main');

  await expect(main.getByText('S3-compatible').first()).toBeVisible();
  await main.getByRole('button', { name: 'Test connection' }).click();
  await expect(main.getByText(`Couldn't connect: ${STORAGE_REJECTED}`)).toBeVisible();

  const backups = main.getByRole('table', { name: 'Backups' });
  await expect(backups.getByRole('row')).toHaveCount(3);
  await expect(backups.getByRole('link', { name: 'e2e-seed' })).toHaveAttribute('href', `/profiles/${seed().profileId}`);
  await expect(backups.getByText('Profile deleted')).toBeVisible();

  await main.getByRole('button', { name: 'Clean now…' }).first().click();
  const clean = page.getByRole('dialog', { name: 'Clean up' });
  await expect(clean.getByText('Files older than the retention age')).toBeVisible();
  await expect(clean.getByText('3.0 MB from 1 item right now')).toBeVisible();
  await clean.getByRole('button', { name: 'Cancel' }).click();
  await expect(clean).toBeHidden();
  expect(pageErrors).toEqual([]);
});

test('health: doctor checks, a browser log with tail size and download, and hostile log text stays text', async ({ page, pageErrors }) => {
  const { instanceId } = seed();
  await page.goto(`/health?log=${instanceId}`);
  await ready(page);
  const main = page.locator('main');

  await expect(main.getByText(/checks (pass|fail|warn)/)).toBeVisible();
  await expect(main.getByText('Data folder').first()).toBeVisible();
  await expect(main.getByRole('combobox', { name: 'Log' })).toHaveValue(instanceId);
  await expect(main.locator('pre[aria-label="The browser log"]')).toBeVisible();

  const bigger = page.waitForRequest((r) => r.url().includes(`/v1/instances/${instanceId}/log`) && r.url().includes('max_kb=256'));
  await main.getByRole('radio', { name: '256 KB' }).click();
  await bigger;
  await expect(page).toHaveURL(/[?&]tail=256/);

  const download = page.waitForEvent('download');
  await main.getByRole('link', { name: 'Download' }).click();
  expect((await download).suggestedFilename()).toBe(`${instanceId}.log`);

  await page.route('**/v1/system/log?*', (route) => route.fulfill({ json: { text: `first line\n${HOSTILE_LINE}\nlast line`, size_bytes: 4096, truncated: false } }));
  await main.getByRole('combobox', { name: 'Log' }).selectOption('');
  const daemon = main.locator('pre[aria-label="The daemon log"]');
  await expect(daemon).toContainText('<b>not bold</b>');
  await expect(daemon).toContainText('<img src=x onerror=alert(1)>');
  await expect(daemon.locator('b, img')).toHaveCount(0);
  await expect(main.getByText('The whole log, 4.0 KB')).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test('the browser detail Browser log row opens the log viewer', async ({ page, pageErrors }) => {
  const { instanceId } = seed();
  await page.goto(`/browsers/${instanceId}`);
  await ready(page);

  await page.getByRole('button', { name: 'Run details', exact: true }).click();
  await page.getByRole('region', { name: 'Run details' }).getByRole('link', { name: /\.log$/ }).click();
  await expect(page).toHaveURL(new RegExp(`/health\\?log=${instanceId}#logs$`));
  await expect(page.getByRole('combobox', { name: 'Log' })).toHaveValue(instanceId);
  expect(pageErrors).toEqual([]);
});

test.describe('at 390 px', () => {
  test.use({ viewport: NARROW });

  for (const route of ['/events', '/captcha', '/agents/connect', '/agents/clients', '/agents/tools', '/hosts', '/storage', '/health']) {
    test(`${route} has no sideways scroll`, async ({ page, pageErrors }) => {
      await page.goto(route);
      await ready(page);
      await noOverflow(page);
      expect(pageErrors).toEqual([]);
    });
  }
});
