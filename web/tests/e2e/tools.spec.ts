import AxeBuilder from '@axe-core/playwright';
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import type { APIRequestContext, Page } from '@playwright/test';
import { expect, ready, seed, test } from './fixtures';

const AXE_TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'];
const PHONE = { width: 390, height: 844 };
const FIXTURE_TITLE = 'e2e tools <b>page</b>';
const CONSOLE_LINE = 'hello from the e2e page';
const HOSTILE_LINE = '<img src=x onerror=alert(1)> \u001b[31mred';
const COOKIE = 'e2e_cookie';
const AGENT_LABEL = 'e2e-tools-agent';
const FETCH_TIMEOUT_MS = 90_000;
const FIXTURE_HTML = `<!doctype html><html><head><title>${FIXTURE_TITLE.replaceAll('<', '&lt;').replaceAll('>', '&gt;')}</title></head>
<body><h1>Tools page</h1><p>Some text with <a href="/next">a link</a>.</p>
<script>
document.cookie = "${COOKIE}=yes; path=/";
localStorage.setItem("e2e_key", "e2e_value");
console.log(${JSON.stringify(CONSOLE_LINE)});
console.error(${JSON.stringify(HOSTILE_LINE)});
</script></body></html>`;

let server: Server;
let site: string;

test.describe.configure({ mode: 'serial' });

test.beforeAll(async () => {
  server = createServer((_, response) => response.writeHead(200, { 'content-type': 'text/html' }).end(FIXTURE_HTML));
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  site = `http://127.0.0.1:${(server.address() as AddressInfo).port}/`;
});

test.afterAll(async () => {
  server.closeAllConnections();
  await new Promise((done) => server.close(done));
});

async function openTab(request: APIRequestContext): Promise<string> {
  const { instanceId } = seed();
  const response = await request.post(`/v1/instances/${instanceId}/tabs`, { data: {} });
  expect(response.ok(), await response.text()).toBe(true);
  const { tab } = await response.json();
  // Network tracking starts with the tab, so the page loads after it opens.
  const navigated = await request.post(`/v1/tabs/${tab.id}/navigate`, { data: { url: site } });
  expect(navigated.ok(), await navigated.text()).toBe(true);
  await expect.poll(async () => (await (await request.get(`/v1/tabs/${tab.id}`)).json()).title, { timeout: FETCH_TIMEOUT_MS }).toContain('e2e tools');
  return tab.id as string;
}

async function artifactIds(request: APIRequestContext): Promise<Set<string>> {
  const { artifacts } = (await (await request.get(`/v1/artifacts?instance_id=${seed().instanceId}`)).json()) as { artifacts: { id: string }[] };
  return new Set(artifacts.map((a) => a.id));
}

async function axe(page: Page) {
  const { violations } = await new AxeBuilder({ page }).withTags(AXE_TAGS).analyze();
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join(' | ')}`)).toEqual([]);
}

async function noSidewaysScroll(page: Page) {
  const { scrollWidth, clientWidth } = await page.evaluate(() => ({ scrollWidth: document.documentElement.scrollWidth, clientWidth: document.documentElement.clientWidth }));
  expect(scrollWidth, 'horizontal scroll').toBeLessThanOrEqual(clientWidth);
}

test('tab tools: capture, console, network, cookies, storage, emulation and blocking on a tab', async ({ page, request, pageErrors }) => {
  const { instanceId } = seed();
  const tabId = await openTab(request);
  const before = await artifactIds(request);
  try {
    await page.goto(`/browsers/${instanceId}`);
    await ready(page);
    await page.locator(`#tab-row-${tabId}`).getByRole('button', { name: /^Actions for/ }).click();
    await page.getByRole('menuitem', { name: 'Tools…' }).click();
    const sheet = page.getByRole('dialog', { name: FIXTURE_TITLE });
    await expect(sheet).toBeVisible();
    await expect(page).toHaveURL(new RegExp(`inspect=${tabId}`));

    await sheet.getByRole('button', { name: 'Capture', exact: true }).click();
    await expect(sheet.getByRole('img', { name: 'Screenshot' })).toBeVisible();
    await expect(sheet.getByText(/Screenshot · .* · saved to Files/)).toBeVisible();
    await sheet.getByRole('combobox', { name: 'Capture' }).selectOption('markdown');
    await sheet.getByRole('button', { name: 'Capture', exact: true }).click();
    await expect(sheet.getByLabel('Markdown', { exact: true })).toContainText('# Tools page');

    await sheet.getByRole('tab', { name: 'Console' }).click();
    const log = sheet.getByRole('list', { name: 'Console messages' });
    await expect(log).toContainText(CONSOLE_LINE);
    // Page text renders as text, without its escape sequences.
    await expect(log).toContainText('<img src=x onerror=alert(1)> red');
    await expect(log.locator('img')).toHaveCount(0);
    await sheet.getByRole('combobox', { name: 'Level' }).selectOption('log');
    await expect(log).not.toContainText('onerror');

    await sheet.getByRole('tab', { name: 'Network' }).click();
    await expect(sheet.getByRole('table', { name: 'Network requests' })).toContainText(site);

    await sheet.getByRole('tab', { name: 'Cookies' }).click();
    await expect(sheet.getByRole('table', { name: 'Cookies' }).getByText(COOKIE, { exact: true })).toBeVisible();

    await sheet.getByRole('tab', { name: 'Storage' }).click();
    await expect(sheet.getByRole('table', { name: 'Local storage' }).getByText('e2e_key', { exact: true })).toBeVisible();
    await sheet.getByText('Set an item').click();
    await sheet.getByRole('textbox', { name: 'Key' }).fill('added_key');
    await sheet.getByRole('textbox', { name: 'Value' }).fill('added_value');
    await sheet.getByRole('button', { name: 'Save item' }).click();
    await expect(sheet.getByRole('table', { name: 'Local storage' }).getByText('added_key', { exact: true })).toBeVisible();

    await sheet.getByRole('tab', { name: 'Emulation' }).click();
    await sheet.getByRole('combobox', { name: 'Device' }).fill('No Such Phone');
    await sheet.getByRole('button', { name: 'Apply' }).click();
    await expect(sheet.getByRole('alert')).toContainText('No Such Phone is not a known device name');
    await sheet.getByRole('combobox', { name: 'Device' }).fill('');
    await sheet.getByRole('combobox', { name: 'Timezone' }).fill('Europe/Berlin');
    await sheet.getByRole('button', { name: 'Apply' }).click();
    await expect(page.getByText('Emulation applied')).toBeVisible();
    await sheet.getByRole('tab', { name: 'Console' }).click();
    await sheet.getByText('Run a script in the page').click();
    await sheet.getByRole('textbox', { name: 'JavaScript' }).fill('Intl.DateTimeFormat().resolvedOptions().timeZone');
    await sheet.getByRole('button', { name: 'Run', exact: true }).click();
    await expect(sheet.getByLabel('Script result', { exact: true })).toContainText('"Europe/Berlin"');

    await sheet.getByRole('tab', { name: 'Blocking' }).click();
    await sheet.getByRole('textbox', { name: 'Address patterns' }).fill('*.png');
    await sheet.getByRole('button', { name: 'Block', exact: true }).click();
    await expect(sheet.getByText('Blocking: *.png')).toBeVisible();
    await sheet.getByRole('button', { name: 'Lift the block' }).click();
    await expect(sheet.getByText('Blocking: *.png')).toBeHidden();

    const { leases } = (await (await request.get('/v1/leases')).json()) as { leases: { id: string; client_id: string; tab_id: string }[] };
    for (const lease of leases.filter((l) => l.tab_id === tabId)) await request.delete(`/v1/leases/${lease.id}`, { headers: { 'Brr-Client': lease.client_id } });
    expect((await request.delete(`/v1/tabs/${tabId}`)).ok()).toBe(true);
    await expect(page.getByRole('dialog').getByRole('heading', { name: 'This tab has closed' })).toBeVisible();
  } finally {
    await request.delete(`/v1/tabs/${tabId}`);
    for (const id of await artifactIds(request)) if (!before.has(id)) await request.delete(`/v1/artifacts/${id}`);
  }
  expect(pageErrors).toEqual([]);
});

test('tab tools: a tab an agent holds is look-only', async ({ page, request, pageErrors }) => {
  const { instanceId } = seed();
  const tabId = await openTab(request);
  const { id: agentId } = await (await request.post('/v1/clients', { data: { kind: 'mcp', label: AGENT_LABEL } })).json();
  try {
    const lease = await request.post('/v1/leases', { headers: { 'Brr-Client': agentId }, data: { instance_id: instanceId, tab_id: tabId, exclusive: false } });
    expect(lease.ok(), await lease.text()).toBe(true);

    await page.goto(`/browsers/${instanceId}?inspect=${tabId}&tool=cookies`);
    const sheet = page.getByRole('dialog', { name: FIXTURE_TITLE });
    await expect(sheet.getByRole('note')).toContainText(`In use by ${AGENT_LABEL}`);
    await expect(sheet.getByRole('table', { name: 'Cookies' }).getByText(COOKIE, { exact: true })).toBeVisible();
    await expect(sheet.getByRole('button', { name: 'Clear all cookies…' })).toBeDisabled();
    await sheet.getByRole('tab', { name: 'Emulation' }).click();
    await expect(sheet.getByRole('combobox', { name: 'Device' })).toBeDisabled();
  } finally {
    await request.delete(`/v1/clients/${agentId}`);
    await request.delete(`/v1/tabs/${tabId}`);
  }
  expect(pageErrors).toEqual([]);
});

test('playground: web fetch, fetch many and a one-off job against a local page', async ({ page, pageErrors }) => {
  test.setTimeout(FETCH_TIMEOUT_MS * 3);
  await page.goto('/playground');
  await ready(page);

  await page.getByRole('textbox', { name: 'Address' }).fill(site);
  await page.getByRole('button', { name: 'Fetch', exact: true }).click();
  await expect(page.getByLabel('Page text', { exact: true })).toContainText('Tools page', { timeout: FETCH_TIMEOUT_MS });
  await expect(page.getByText(FIXTURE_TITLE, { exact: true })).toBeVisible();

  await page.getByRole('textbox', { name: 'Address' }).fill('http://127.0.0.1:1/');
  await page.getByRole('button', { name: 'Fetch', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'The fetch failed' })).toBeVisible({ timeout: FETCH_TIMEOUT_MS });

  await page.getByRole('tab', { name: 'Fetch many' }).click();
  await expect(page).toHaveURL(/tool=many/);
  await page.getByRole('textbox', { name: 'Addresses' }).fill(`${site}\nhttp://127.0.0.1:1/`);
  await page.getByRole('button', { name: 'Fetch all' }).click();
  const results = page.getByRole('table', { name: 'Fetch results' });
  await expect(results.locator('tbody tr')).toHaveCount(2, { timeout: FETCH_TIMEOUT_MS });
  await expect(results.getByText('Failed', { exact: true })).toBeVisible();
  await results.getByRole('button', { name: 'Show' }).click();
  await expect(page.getByLabel(/^Text of/)).toContainText('Tools page');

  await page.getByRole('tab', { name: 'One-off jobs' }).click();
  await page.getByRole('combobox', { name: 'Job' }).selectOption('markdown');
  await page.getByRole('radio', { name: 'HTML' }).click();
  await page.getByRole('textbox', { name: 'HTML' }).fill('<h1>Posted <b>page</b></h1>');
  await page.getByRole('button', { name: 'Run', exact: true }).click();
  await expect(page.getByLabel('Markdown', { exact: true })).toContainText('# Posted **page**', { timeout: FETCH_TIMEOUT_MS });
  expect(pageErrors).toEqual([]);
});

test('playground: search results are text and only http links open; a failure says why', async ({ page, pageErrors }) => {
  await page.route('**/v1/web/search', (route) =>
    route.fulfill({
      json: {
        query: 'q',
        engine: 'duckduckgo',
        browser: 'chrome',
        attempts: [{ engine: 'chrome', ms: 1200, result: { outcome: 'ok' } }],
        results: [
          { title: 'Safe <b>result</b>', url: 'https://example.com/a', snippet: 'A snippet <script>x</script>' },
          { title: 'Script link', url: 'javascript:alert(1)', snippet: '' },
        ],
      },
    }),
  );
  await page.goto('/playground?tool=search');
  await ready(page);
  await page.getByRole('searchbox', { name: 'Search for' }).fill('anything');
  await page.getByRole('tabpanel').getByRole('button', { name: 'Search', exact: true }).click();

  const hits = page.getByRole('list', { name: 'Search results' });
  await expect(hits.getByRole('link', { name: 'Safe <b>result</b>' })).toHaveAttribute('href', 'https://example.com/a');
  await expect(hits.getByText('A snippet <script>x</script>')).toBeVisible();
  await expect(hits.getByText('Script link')).toBeVisible();
  await expect(hits.getByRole('link', { name: 'Script link' })).toHaveCount(0);

  await page.unroute('**/v1/web/search');
  await page.route('**/v1/web/search', (route) => route.fulfill({ status: 502, json: { code: 'Internal', message: 'every browser was blocked', details: {} } }));
  await page.getByRole('tabpanel').getByRole('button', { name: 'Search', exact: true }).click();
  await expect(page.getByText('Every browser was blocked')).toBeVisible();
  expect(pageErrors).toEqual([]);
});

for (const colorScheme of ['light', 'dark'] as const) {
  test.describe(`${colorScheme} 390px`, () => {
    test.use({ colorScheme, viewport: PHONE });

    for (const tool of ['fetch', 'many', 'search', 'oneshot']) {
      test(`/playground?tool=${tool} fits a phone`, async ({ page, pageErrors }) => {
        await page.goto(`/playground?tool=${tool}`);
        await ready(page);
        await noSidewaysScroll(page);
        await axe(page);
        expect(pageErrors).toEqual([]);
      });
    }

    for (const tool of ['capture', 'console', 'network', 'cookies', 'storage', 'emulate', 'block']) {
      test(`tab tools ${tool} fit a phone`, async ({ page, pageErrors }) => {
        const { instanceId, tabId } = seed();
        await page.goto(`/browsers/${instanceId}?inspect=${tabId}&tool=${tool}`);
        await expect(page.getByRole('tab', { name: 'Capture' })).toBeVisible();
        await expect(page.locator('[aria-busy="true"]:visible')).toHaveCount(0);
        await noSidewaysScroll(page);
        await axe(page);
        expect(pageErrors).toEqual([]);
      });
    }
  });
}
