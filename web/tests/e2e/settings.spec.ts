import type { Locator, Page } from '@playwright/test';
import { expect, ready, test } from './fixtures';

const SECTIONS = [
  { id: 'general', label: 'General' },
  { id: 'capacity', label: 'Capacity' },
  { id: 'resources', label: 'Memory & CPU' },
  { id: 'lifecycle', label: 'Lifecycle & idle' },
  { id: 'sandbox', label: 'Sandbox' },
  { id: 'network', label: 'Proxies & blocking' },
  { id: 'captcha', label: 'Captcha' },
  { id: 'logins', label: 'Logins' },
  { id: 'agents', label: 'Agents & MCP' },
  { id: 'web', label: 'Web tools' },
  { id: 'storage', label: 'Storage & data' },
  { id: 'updates', label: 'Updates & sources' },
] as const;

type SectionId = (typeof SECTIONS)[number]['id'];

const DISCARD_TITLE = 'Discard unsaved changes?';
const IDLE_TAB_LABEL = 'Close an idle tab after (min)';
const IDLE_TAB_KEY = 'idle.tab_min';
const RESTART_BADGE = 'Restart required';
const RESTART_NOTICE = 'Restart the daemon to apply';
const EXTENSION_ID = 'abcdefghijklmnopabcdefghijklmnop';
const PHONE = { width: 390, height: 844 };
const COVERAGE_TIMEOUT_MS = 180_000;

const main = (page: Page) => page.locator('main');
const tree = (page: Page) => page.getByRole('navigation', { name: 'Settings sections' });
const saveBar = (page: Page) => main(page).getByRole('region', { name: 'Unsaved changes' });
const discardDialog = (page: Page) => page.getByRole('dialog', { name: DISCARD_TITLE });
const path = (page: Page) => new URL(page.url()).pathname;

async function noOverflow(page: Page) {
  const { scrollWidth, clientWidth } = await page.evaluate(() => ({ scrollWidth: document.documentElement.scrollWidth, clientWidth: document.documentElement.clientWidth }));
  expect(scrollWidth, 'horizontal scroll').toBeLessThanOrEqual(clientWidth);
}

test.describe.configure({ mode: 'serial' });

test('the sidebar Settings link opens the Settings page with every section in its tree', async ({ page, pageErrors }) => {
  await page.goto('/profiles');
  await ready(page);

  await page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Settings', exact: true }).click();

  await expect(page).toHaveURL((url) => url.pathname === '/settings');
  await expect(main(page).getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible();
  await expect(page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Settings', exact: true })).toHaveAttribute('aria-current', 'page');
  for (const { label } of SECTIONS) await expect(tree(page).getByRole('link', { name: label, exact: true })).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test('every section is a page of its own and the tree marks it', async ({ page, pageErrors }) => {
  await page.goto('/settings');
  await ready(page);

  for (const { id, label } of SECTIONS) {
    await tree(page).getByRole('link', { name: label, exact: true }).click();
    await expect.poll(() => path(page)).toBe(`/settings/${id}`);
    await expect(main(page).getByRole('heading', { level: 1, name: label, exact: true })).toBeVisible();
    await expect(tree(page).getByRole('link', { name: label, exact: true })).toHaveAttribute('aria-current', 'page');
  }
  expect(pageErrors).toEqual([]);
});

test('an unknown section is not found', async ({ page, pageErrors }) => {
  await page.goto('/settings/nope');

  await expect(page.getByRole('heading', { name: 'Page not found' })).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test('search finds a setting by label, key or description and jumps to it', async ({ page, pageErrors }) => {
  await page.goto('/settings');
  await ready(page);
  const search = page.getByRole('searchbox', { name: 'Search settings' });
  const results = main(page).getByRole('list', { name: 'Matching settings' });

  for (const query of ['close an idle tab', IDLE_TAB_KEY, 'nobody has used']) {
    await search.fill(query);
    await expect(results.getByRole('link', { name: new RegExp(`^${IDLE_TAB_LABEL.replace(/[()]/g, '\\$&')}`) })).toHaveAttribute('href', `/settings/lifecycle?focus=${IDLE_TAB_KEY}`);
  }

  await search.fill('no setting is called this');
  await expect(main(page).getByRole('heading', { name: 'No settings match' })).toBeVisible();

  await search.fill(IDLE_TAB_KEY);
  await search.press('Enter');
  await expect(page).toHaveURL(`/settings/lifecycle?focus=${IDLE_TAB_KEY}`);
  await expect(main(page).getByLabel(IDLE_TAB_LABEL)).toBeFocused();
  expect(pageErrors).toEqual([]);
});

test('a deep link to an Advanced field opens the group and focuses the field', async ({ page, pageErrors }) => {
  await page.goto('/settings/lifecycle?focus=tab.console_buffer');
  await ready(page);

  const field = main(page).getByLabel('Console messages kept per tab');
  await expect(field).toBeVisible();
  await expect(field).toBeFocused();
  expect(pageErrors).toEqual([]);
});

test('unsaved edits: the tree, Back and the sidebar ask first', async ({ page, pageErrors }) => {
  await page.goto('/settings/capacity');
  await ready(page);
  await tree(page).getByRole('link', { name: 'Lifecycle & idle', exact: true }).click();
  await expect.poll(() => path(page)).toBe('/settings/lifecycle');

  const field = main(page).getByLabel(IDLE_TAB_LABEL);
  const original = await field.inputValue();
  const edited = String(Number(original) + 1);
  await field.fill(edited);
  await expect(saveBar(page)).toBeVisible();

  await tree(page).getByRole('link', { name: 'Sandbox', exact: true }).click();
  await expect(discardDialog(page)).toContainText('Lifecycle & idle has unsaved changes');
  await discardDialog(page).getByRole('button', { name: 'Cancel' }).click();
  await expect(discardDialog(page)).toBeHidden();
  expect(path(page)).toBe('/settings/lifecycle');
  await expect(field).toHaveValue(edited);

  await page.goBack();
  await expect(discardDialog(page)).toBeVisible();
  await discardDialog(page).getByRole('button', { name: 'Cancel' }).click();
  expect(path(page)).toBe('/settings/lifecycle');

  await page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Overview' }).click();
  await discardDialog(page).getByRole('button', { name: 'Discard' }).click();
  await expect.poll(() => path(page)).toBe('/');

  await page.goto('/settings/lifecycle');
  await ready(page);
  await expect(main(page).getByLabel(IDLE_TAB_LABEL)).toHaveValue(original);
  await expect(saveBar(page)).toBeHidden();
  await tree(page).getByRole('link', { name: 'Sandbox', exact: true }).click();
  await expect.poll(() => path(page)).toBe('/settings/sandbox');
  await expect(discardDialog(page)).toHaveCount(0);
  expect(pageErrors).toEqual([]);
});

test('Ctrl+S saves, Discard puts the loaded value back', async ({ page, request, pageErrors }) => {
  await page.goto('/settings/lifecycle');
  await ready(page);
  const field = main(page).getByLabel(IDLE_TAB_LABEL);
  const original = await field.inputValue();

  await field.fill(String(Number(original) + 5));
  await saveBar(page).getByRole('button', { name: 'Discard' }).click();
  await expect(field).toHaveValue(original);
  await expect(saveBar(page)).toBeHidden();

  const next = String(Number(original) + 1);
  await field.fill(next);
  await page.keyboard.press('Control+s');
  await expect(page.getByText('Settings saved')).toBeVisible();
  await expect(saveBar(page)).toBeHidden();
  const { settings } = await (await request.get('/v1/settings')).json();
  expect(String(settings.idle.tab_min)).toBe(next);

  await request.patch('/v1/settings', { data: { [IDLE_TAB_KEY]: Number(original) } });
  expect(pageErrors).toEqual([]);
});

test('validation: an out-of-range value shows under the field and blocks Save', async ({ page, pageErrors }) => {
  await page.goto('/settings/sandbox?focus=sandbox.memory_mb');
  await ready(page);
  const field = main(page).getByLabel('Memory limit per browser (MB)');

  await field.fill('100');
  await expect(field).toHaveAttribute('aria-invalid', 'true');
  await expect(main(page).getByText('Must be at least 256.')).toBeVisible();
  await expect(saveBar(page).getByRole('button', { name: 'Save' })).toBeDisabled();

  await field.fill('');
  await expect(main(page).getByText('Enter a number.')).toBeVisible();
  await saveBar(page).getByRole('button', { name: 'Discard' }).click();
  await expect(field).not.toHaveAttribute('aria-invalid', 'true');
  expect(pageErrors).toEqual([]);
});

test('a validation error from the daemon lands under its field', async ({ page, pageErrors }) => {
  await page.route('**/v1/settings', (route) =>
    route.request().method() === 'PATCH'
      ? route.fulfill({ status: 400, json: { code: 'InvalidArgument', message: 'idle.grace_s: must be at most 600', details: { field: 'idle.grace_s' } } })
      : route.fallback(),
  );
  await page.goto('/settings/lifecycle');
  await ready(page);
  const field = main(page).getByLabel('Warning period before closing an idle browser (s)');

  await field.fill('900');
  await saveBar(page).getByRole('button', { name: 'Save' }).click();
  await expect(field).toHaveAttribute('aria-invalid', 'true');
  await expect(main(page).getByText(/at most 600/i)).toBeVisible();

  await field.fill('30');
  await expect(field).not.toHaveAttribute('aria-invalid', 'true');
  await saveBar(page).getByRole('button', { name: 'Discard' }).click();
  expect(pageErrors).toEqual([]);
});

test('a field set by the environment is read-only and names its variable', async ({ page, pageErrors }) => {
  await page.goto('/settings/general');
  await ready(page);

  const bind = main(page).getByLabel('Listen address');
  await expect(bind).toHaveAttribute('readonly', '');
  await expect(main(page).getByText('Set by BRR_SERVER__BIND. Remove that environment variable to change it here.')).toBeVisible();
  await expect(main(page).getByRole('note')).toContainText('BRR_SERVER__BIND');
  expect(pageErrors).toEqual([]);
});

test('restart-required fields carry a badge, and a saved change asks for a restart until it is undone', async ({ page, request, pageErrors }) => {
  await page.goto('/settings/general');
  await ready(page);
  await expect(main(page).getByText(RESTART_BADGE)).toHaveCount(3);

  await main(page).getByLabel('Companion extension ID').fill(EXTENSION_ID);
  await saveBar(page).getByRole('button', { name: 'Save' }).click();
  await expect(page.getByText('Restart the daemon to apply: Companion extension ID.')).toBeVisible();
  const notice = main(page).getByRole('status').filter({ hasText: RESTART_NOTICE });
  await expect(notice).toContainText('Companion extension ID');

  await tree(page).getByRole('link', { name: 'Capacity', exact: true }).click();
  await expect(notice).toBeVisible();

  await request.patch('/v1/settings', { data: { 'server.extension_id': null } });
  await expect(notice).toHaveCount(0);
  expect(pageErrors).toEqual([]);
});

test.describe('at 390 px', () => {
  test.use({ viewport: PHONE });

  test('the section list becomes a picker and nothing scrolls sideways', async ({ page, pageErrors }) => {
    await page.goto('/settings');
    await ready(page);
    await noOverflow(page);
    await main(page).getByRole('link', { name: /^Capacity/ }).click();
    await expect.poll(() => path(page)).toBe('/settings/capacity');
    await ready(page);
    await noOverflow(page);

    await main(page).getByRole('combobox', { name: 'Section' }).selectOption('sandbox');
    await expect.poll(() => path(page)).toBe('/settings/sandbox');
    await expect(main(page).getByRole('heading', { level: 1, name: 'Sandbox' })).toBeVisible();
    expect(pageErrors).toEqual([]);
  });
});

test('MCP tools page: a toolset that is off shows its tools unchecked and out of the count', async ({ page, pageErrors }) => {
  const tool = (name: string, toolset: string) => ({ name, op: name, summary: `${name} summary`, toolset, enabled: true, read_only: true });
  await page.route('**/v1/mcp/tools', (route) =>
    route.fulfill({ json: { tools: [tool('navigate', 'browser'), tool('screenshot', 'browser'), tool('build_available', 'builds'), tool('system_doctor', 'system')] } }),
  );
  await page.route('**/v1/settings', async (route) => {
    if (route.request().method() !== 'GET') return route.fallback();
    const body = await (await route.fetch()).json();
    body.settings.mcp.default_toolsets = ['browser', 'system'];
    body.settings.mcp.disabled_tools = ['stale_tool'];
    return route.fulfill({ json: body });
  });
  await page.goto('/agents/tools');
  await ready(page);

  const main = page.locator('main');
  await expect(main.getByText('Agents see 3 of 4 tools.')).toBeVisible();
  await expect(main.getByRole('checkbox', { name: 'build_available', exact: true })).not.toBeChecked();
  await expect(main.getByRole('checkbox', { name: 'navigate', exact: true })).toBeChecked();
  await expect(main.getByRole('button', { name: /^builds/ })).toContainText('0/1');

  await main.getByRole('checkbox', { name: 'Offer builds tools' }).check();
  await expect(main.getByText('Agents see 4 of 4 tools.')).toBeVisible();
  await expect(main.getByRole('checkbox', { name: 'build_available', exact: true })).toBeChecked();

  await main.getByRole('checkbox', { name: 'Offer builds tools' }).uncheck();
  await expect(main.getByText('Agents see 3 of 4 tools.')).toBeVisible();

  await main.getByRole('checkbox', { name: 'screenshot', exact: true }).uncheck();
  await expect(main.getByRole('button', { name: /^browser/ })).toContainText('1/2');
  await expect(main.getByRole('checkbox', { name: 'Offer browser tools' })).toHaveJSProperty('indeterminate', true);

  await main.getByRole('checkbox', { name: 'build_available', exact: true }).check();
  await expect(main.getByRole('button', { name: /^builds/ })).toContainText('1/1');
  expect(pageErrors).toEqual([]);
});

// A key edited on a page of its own (MCP tools) has that page as its home, not a Settings section.
type Home = { section: SectionId | `/${string}`; backend?: 's3' | 'r2' };

const home = (section: Home['section'], backend?: Home['backend']): Home => ({ section, backend });
const HOME_PAGES = ['/agents/tools'] as const;

const HOMES: Record<string, Home> = {
  'ui.theme': home('general'),
  'server.bind': home('general'),
  'server.socket': home('general'),
  'server.public_url': home('general'),
  'server.extension_id': home('general'),
  'vault.key_source': home('general'),

  'proxy.health_interval_min': home('network'),
  'proxy.check_url': home('network'),
  'content.adblock_lists': home('network'),

  'captcha.default_policy': home('captcha'),
  'captcha.daily_usd': home('captcha'),
  'captcha.daily_solves': home('captcha'),
  'captcha.human_wait_s': home('captcha'),
  'captcha.provider_url': home('captcha'),

  'idle.tab_min': home('lifecycle'),
  'idle.instance_min': home('lifecycle'),
  'idle.grace_s': home('lifecycle'),
  'adaptive.min_free_ram_mb': home('resources'),
  'adaptive.max_load_per_core': home('resources'),
  'adaptive.reserve_mb.chromium_headless': home('resources'),
  'adaptive.reserve_mb.chromium_display': home('resources'),
  'adaptive.reserve_mb.camoufox': home('resources'),
  'adaptive.pressure_check_s': home('resources'),
  'instance.auto_restart': home('lifecycle'),
  'instance.start_timeout_s': home('lifecycle'),
  'instance.stop_timeout_s': home('lifecycle'),
  'tab.console_buffer': home('lifecycle'),
  'tab.network_buffer': home('lifecycle'),

  'login_check.interval_min': home('logins'),
  'bitwarden.server_url': home('logins'),
  'bitwarden.sync_interval_min': home('logins'),

  'sandbox.mode': home('sandbox'),
  'sandbox.image': home('sandbox'),
  'sandbox.memory_mb': home('sandbox'),
  'sandbox.cpus': home('sandbox'),
  'sandbox.pids': home('sandbox'),
  'sandbox.shm_mb': home('sandbox'),

  'limits.mode': home('capacity'),
  'limits.max_instances': home('capacity'),
  'limits.max_instances_per_engine.chromium': home('capacity'),
  'limits.max_instances_per_engine.camoufox': home('capacity'),
  'limits.max_instances_per_tag': home('capacity'),
  'limits.max_tabs_per_instance': home('capacity'),
  'limits.max_tabs_total': home('capacity'),
  'admission.default': home('capacity'),
  'admission.queue_timeout_s': home('capacity'),
  'admission.priority': home('capacity'),
  'lease.exclusive_wait_s': home('capacity'),

  'storage.backend': home('storage'),
  'storage.endpoint': home('storage', 's3'),
  'storage.region': home('storage', 's3'),
  'storage.bucket': home('storage', 's3'),
  'storage.access_key_id': home('storage', 's3'),
  'storage.path_style': home('storage', 's3'),
  'storage.public_endpoint': home('storage', 's3'),
  'storage.r2_account_id': home('storage', 'r2'),
  'retention.artifacts_max_age_days': home('storage'),
  'retention.artifacts_max_total_gb': home('storage'),
  'retention.download_max_mb': home('storage'),
  'retention.free_disk_floor_gb': home('storage'),
  'retention.unused_days': home('storage'),
  'retention.events_days': home('storage'),
  'backup.keep': home('storage'),
  'artifacts.url_ttl_s': home('storage'),

  'oneshot.profile': home('web'),
  'oneshot.pool_size': home('web'),
  'oneshot.linger_s': home('web'),
  'results.inline_max_mb': home('web'),
  'client.mcp_http_idle_min': home('agents'),
  'client.rest_idle_min': home('agents'),
  'mcp.default_toolsets': home('/agents/tools'),
  'mcp.disabled_tools': home('/agents/tools'),
  'mcp.log_calls': home('agents'),
  'mcp.log_max_kb': home('agents'),
  'mcp.log_max_rows': home('agents'),
  'retention.mcp_calls_days': home('agents'),

  'fetch.profile': home('web'),
  'fetch.engines': home('web'),
  'fetch.proxy': home('web'),
  'fetch.solve_captcha': home('web'),
  'fetch.timeout_s': home('web'),
  'fetch.attempt_timeout_s': home('web'),
  'fetch.challenge_wait_s': home('web'),
  'fetch.page_kb': home('web'),
  'fetch.max_text_kb': home('web'),
  'fetch.cache_ttl_s': home('web'),
  'search.engine': home('web'),
  'search.limit': home('web'),

  'builds.check_at': home('updates'),
  'builds.github_api': home('updates'),
  'builds.chrome_repo': home('updates'),
  'builds.edge_repo': home('updates'),
  'extensions.cws_update_url': home('updates'),
  'extensions.amo_api': home('updates'),
};

// Nested maps name their leaves (limits.max_instances_per_engine.chromium); arbitrary maps keep the parent key.
function flatten(value: unknown, prefix: string, out: string[]) {
  if (value !== null && typeof value === 'object' && !Array.isArray(value) && Object.keys(value).length > 0 && prefix !== 'limits.max_instances_per_tag') {
    for (const [key, next] of Object.entries(value)) flatten(next, prefix ? `${prefix}.${key}` : key, out);
  } else if (prefix) out.push(prefix);
}

function locate(scope: Locator, key: string): Locator {
  return scope.locator(`[name="${key}"]`);
}

test('every Settings field has exactly one home', async ({ page, request, pageErrors }) => {
  test.setTimeout(COVERAGE_TIMEOUT_MS);
  const { settings } = (await (await request.get('/v1/settings')).json()) as { settings: unknown };
  const keys: string[] = [];
  flatten(settings, '', keys);
  expect(keys.length, 'GET /v1/settings returned keys').toBeGreaterThan(0);
  expect(
    keys.filter((key) => !(key in HOMES)),
    'settings keys with no home in this test: add the field to a section, then map it here',
  ).toEqual([]);

  const homes = new Map<string, Home['section'][]>(keys.map((key) => [key, []]));

  async function scan(id: Home['section'], backend?: Home['backend']) {
    const scope = main(page);
    for (const key of keys) {
      const home = HOMES[key];
      if (!home || (backend ? home.backend !== backend : home.backend !== undefined && id === 'storage')) continue;
      const expected = home.section === id;
      const found = locate(scope, key);
      if (expected) await expect.soft(found, `${key} in ${id}`).toHaveCount(1);
      if ((await found.count()) > 0) homes.get(key)!.push(id);
    }
  }

  for (const { id } of SECTIONS) {
    await page.goto(`/settings/${id}`);
    await ready(page);
    await scan(id);

    if (id === 'storage') {
      for (const [radio, backend] of [['S3-compatible', 's3'], ['Cloudflare R2', 'r2']] as const) {
        await main(page).getByRole('radio', { name: radio }).click();
        await scan(id, backend);
      }
    }
  }

  for (const path of HOME_PAGES) {
    await page.goto(path);
    await ready(page);
    await scan(path);
  }

  const misplaced = keys.filter((key) => {
    const found = [...new Set(homes.get(key))];

    return found.length !== 1 || found[0] !== HOMES[key]!.section;
  });
  expect(
    misplaced.map((key) => `${key}: expected ${HOMES[key]!.section}, found in [${[...new Set(homes.get(key))].join(', ')}]`),
    'a Settings field must appear in exactly one section',
  ).toEqual([]);
  expect(pageErrors).toEqual([]);
});
