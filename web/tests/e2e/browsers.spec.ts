import AxeBuilder from '@axe-core/playwright';
import { expect, ready, seed, test } from './fixtures';

const AXE_TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'];
const PHONE = { width: 390, height: 844 };
const QUEUED_PROFILE = 'e2e-queued';
const AGENT_LABEL = 'e2e-lease-agent';
const QUEUE_TIMEOUT_MS = 20_000;

type Page = import('@playwright/test').Page;

async function noHorizontalScroll(page: Page) {
  const { scrollWidth, clientWidth } = await page.evaluate(() => ({ scrollWidth: document.documentElement.scrollWidth, clientWidth: document.documentElement.clientWidth }));
  expect(scrollWidth, 'horizontal scroll').toBeLessThanOrEqual(clientWidth);
}

async function axe(page: Page) {
  const { violations } = await new AxeBuilder({ page }).withTags(AXE_TAGS).analyze();
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join(' | ')}`)).toEqual([]);
}

for (const colorScheme of ['light', 'dark'] as const) {
  test.describe(`${colorScheme} 390px`, () => {
    test.use({ colorScheme, viewport: PHONE });

    for (const view of ['', '?view=waiting', '?view=attached']) {
      test(`/browsers${view} fits a phone`, async ({ page, pageErrors }) => {
        await page.goto(`/browsers${view}`);
        await ready(page);
        await noHorizontalScroll(page);
        await axe(page);
        expect(pageErrors).toEqual([]);
      });
    }

    test('browser detail fits a phone', async ({ page, pageErrors }) => {
      const { instanceId, tabId } = seed();
      await page.goto(`/browsers/${instanceId}?tab=${tabId}`);
      await ready(page);
      await noHorizontalScroll(page);
      await axe(page);
      expect(pageErrors).toEqual([]);
    });
  });
}

test('browsers: the tabs switch between running, waiting and attached', async ({ page, pageErrors }) => {
  const { instanceId } = seed();
  await page.goto('/browsers');
  await ready(page);

  const views = page.getByRole('navigation', { name: 'Browsers views' });
  await expect(views.getByRole('link', { name: /^Running/ })).toHaveAttribute('aria-current', 'page');
  await expect(page.getByRole('table', { name: 'Running browsers' }).locator(`a[href="/browsers/${instanceId}"]`)).toBeVisible();

  await views.getByRole('link', { name: /^Attached/ }).click();
  await expect(page).toHaveURL(/view=attached/);
  await expect(page.getByRole('table', { name: 'Attached browsers' })).toBeVisible();

  await views.getByRole('link', { name: /^Waiting/ }).click();
  await expect(page).toHaveURL(/view=waiting/);
  await expect(page.getByRole('table', { name: 'Launches waiting to start' })).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test('browsers: a launch queued for capacity shows on Waiting with its reason', async ({ page, request, pageErrors }) => {
  const { settings } = await (await request.get('/v1/settings')).json();
  const limit = settings.limits.max_instances as number;
  const { browsers_running: running } = await (await request.get('/v1/system/info')).json();
  const profile = await (await request.post('/v1/profiles', { data: { name: QUEUED_PROFILE, template: 'chromium-headless' } })).json();

  await request.patch('/v1/settings', { data: { 'limits.max_instances': running } });
  try {
    // The launch call returns only once the browser starts, so it runs on while the test looks at the queue.
    const launch = request.post(`/v1/profiles/${profile.id}/launch`, { data: { display: 'headless', admission: 'queue' } }).catch(() => null);
    const queued = async () =>
      ((await (await request.get('/v1/admission/queue')).json()).queue as { instance_id: string; profile_name: string }[]).find((e) => e.profile_name === QUEUED_PROFILE);
    await expect.poll(queued, { timeout: QUEUE_TIMEOUT_MS }).toBeTruthy();
    const entry = (await queued())!;

    await page.goto('/browsers?view=waiting');
    await ready(page);
    const row = page.getByRole('table', { name: 'Launches waiting to start' }).locator('tbody tr', { hasText: QUEUED_PROFILE });
    await expect(row).toBeVisible();
    await expect(row).toContainText('Browser limit reached');

    await request.post(`/v1/instances/${entry.instance_id}/stop`, { data: {} });
    await launch;
    await expect(row).toBeHidden();
  } finally {
    await request.patch('/v1/settings', { data: { 'limits.max_instances': limit } });
    await request.delete(`/v1/profiles/${profile.id}`);
  }
  expect(pageErrors).toEqual([]);
});

test('browser detail: leases are listed; yours can be released, an agent can be disconnected', async ({ page, request, pageErrors }) => {
  const { instanceId, tabId } = seed();
  const { id: agentId } = await (await request.post('/v1/clients', { data: { kind: 'mcp', label: AGENT_LABEL } })).json();
  const lease = await request.post('/v1/leases', { headers: { 'Brr-Client': agentId }, data: { instance_id: instanceId, tab_id: tabId, exclusive: false } });
  expect(lease.ok(), await lease.text()).toBe(true);

  await page.goto(`/browsers/${instanceId}?tab=${tabId}`);
  await ready(page);
  const leases = page.getByRole('table', { name: 'Leases and clients' });
  const agentRow = leases.getByText(AGENT_LABEL, { exact: true });
  await expect(agentRow).toBeVisible();

  await leases.getByRole('button', { name: `Actions for ${AGENT_LABEL}` }).click();
  await page.getByRole('menuitem', { name: `Disconnect ${AGENT_LABEL}…` }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Disconnect', exact: true }).click();
  await expect(agentRow).toBeHidden();
  const { clients } = await (await request.get('/v1/clients')).json();
  expect(clients.map((c: { id: string }) => c.id)).not.toContain(agentId);

  await page.getByRole('button', { name: 'Take control' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Take control' }).click();
  await expect(leases.getByText('You', { exact: true })).toBeVisible();
  await leases.getByRole('button', { name: 'Actions for You' }).click();
  await page.getByRole('menuitem', { name: 'Release…' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Release', exact: true }).click();
  await expect(leases.getByText('You', { exact: true })).toBeHidden();
  expect(pageErrors).toEqual([]);
});

test('artifact list: a screenshot shows on the browser page and on Files', async ({ page, request, pageErrors }) => {
  const { instanceId, tabId } = seed();
  const shot = await request.post(`/v1/tabs/${tabId}/screenshot`, { data: { return: 'url' } });
  expect(shot.ok(), await shot.text()).toBe(true);

  await page.goto(`/browsers/${instanceId}`);
  await ready(page);
  const files = page.locator('#files').getByRole('table', { name: 'Files' });
  await expect(files.getByText('Screenshot', { exact: true }).first()).toBeVisible();

  await page.goto(`/files?browser=${instanceId}`);
  await ready(page);
  await expect(page.getByRole('table', { name: 'Files' }).getByText('Screenshot', { exact: true }).first()).toBeVisible();
  await page.getByRole('button', { name: 'One browser only · Show all' }).click();
  await expect(page).not.toHaveURL(/browser=/);
  expect(pageErrors).toEqual([]);

  // The Files page's empty state is checked elsewhere, so the screenshot leaves no trace.
  const { artifacts } = await (await request.get(`/v1/artifacts?instance_id=${instanceId}`)).json();
  for (const { id } of artifacts as { id: string }[]) await request.delete(`/v1/artifacts/${id}`);
});
