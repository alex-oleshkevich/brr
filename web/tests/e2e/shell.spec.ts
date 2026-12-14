import type { Page } from '@playwright/test';
import { expect, ready, seed, test } from './fixtures';

const AGENT_LABEL = 'e2e-shell-agent';
const address = (page: Page) => page.getByRole('textbox', { name: 'Address', exact: true });
const NEEDS_YOU_TITLE = '(1) Needs you · ';

const NAV_GROUPS: [string, string[]][] = [
  ['Operate', ['Browsers', 'Inbox', 'Playground']],
  ['Activity', ['Runs', 'Events', 'Agent calls', 'Files', 'Captcha solves']],
  ['Library', ['Profiles', 'Templates', 'Extensions', 'Logins', 'Proxies', 'Browser versions']],
  ['Agents', ['Connect', 'Clients & access', 'MCP tools']],
  ['System', ['Hosts', 'Storage', 'Health', 'Settings']],
];

test('navigation groups every page, every entry lands on a page, and the active item follows the route', async ({ page, pageErrors }) => {
  await page.goto('/');
  await ready(page);

  const nav = page.getByRole('navigation', { name: 'Main' });
  await expect(nav.getByRole('link')).toHaveText(['Overview', ...NAV_GROUPS.flatMap(([, items]) => items)]);
  for (const [group, items] of NAV_GROUPS) await expect(nav.getByRole('group', { name: group }).getByRole('link')).toHaveText(items);
  await expect(nav.getByRole('link', { name: 'Overview', exact: true })).toHaveAttribute('aria-current', 'page');

  for (const name of NAV_GROUPS.flatMap(([, items]) => items).filter((item) => item !== 'Settings')) {
    await nav.getByRole('link', { name, exact: true }).click();
    await ready(page);
    await expect(nav.getByRole('link', { name, exact: true })).toHaveAttribute('aria-current', 'page');
    await expect(nav.locator('[aria-current="page"]')).toHaveCount(1);
  }

  await nav.getByRole('link', { name: 'Profiles', exact: true }).click();
  await nav.getByRole('link', { name: 'Settings', exact: true }).click();
  await expect(page).toHaveURL(/\/settings$/);
  await expect(nav.getByRole('link', { name: 'Settings', exact: true })).toHaveAttribute('aria-current', 'page');
  await expect(nav.getByRole('link', { name: 'Profiles', exact: true })).not.toHaveAttribute('aria-current', 'page');
  expect(pageErrors).toEqual([]);
});

test('the top bar names the page and its group, and a detail page has a breadcrumb', async ({ page, pageErrors }) => {
  const { profileId } = seed();
  await page.goto('/profiles');
  await ready(page);
  const banner = page.getByRole('banner');
  await expect(banner.getByText('Library', { exact: true })).toBeVisible();
  await expect(banner.getByText('Profiles', { exact: true })).toBeVisible();

  await page.goto(`/profiles/${profileId}`);
  await ready(page);
  const crumbs = page.getByRole('navigation', { name: 'Breadcrumb' });
  await expect(crumbs.getByRole('link', { name: 'Profiles' })).toHaveAttribute('href', '/profiles');
  await expect(crumbs.locator('[aria-current="page"]')).toHaveText('e2e-seed');
  expect(pageErrors).toEqual([]);
});

test('the capacity pill states the limit and opens Settings at Capacity', async ({ page, pageErrors }) => {
  await page.goto('/');
  await ready(page);

  const pill = page.getByRole('link', { name: /^Capacity: / });
  await expect(pill).toContainText(/\d+\/\d+ browsers/);
  await expect(pill).toHaveAttribute('href', '/settings/capacity');
  await expect(page.getByRole('button', { name: /^Theme: / })).toBeVisible();

  await pill.click();
  await expect(page).toHaveURL(/\/settings\/capacity$/);
  await expect(page.getByRole('heading', { level: 1, name: 'Capacity' })).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test('overview answers what is running and what needs you', async ({ page, pageErrors }) => {
  const { instanceId } = seed();
  await page.goto('/');
  await ready(page);

  await expect(page.getByRole('heading', { level: 1, name: 'Overview' })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Running now', exact: true })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Recent runs', exact: true })).toBeVisible();
  await expect(page.locator(`main a[href="/browsers/${instanceId}"]`).first()).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test('a tab that needs a human shows in the bar, title, bell, Overview and inbox, and Done in the inbox clears it', async ({ page, request, baseURL, pageErrors }) => {
  const { instanceId, tabId } = seed();
  const { id: agentId } = await (await request.post('/v1/clients', { data: { kind: 'mcp', label: AGENT_LABEL } })).json();
  const headers = { 'Brr-Client': agentId };
  const lease = await request.post('/v1/leases', { headers, data: { instance_id: instanceId, tab_id: tabId, exclusive: false } });
  expect(lease.ok(), await lease.text()).toBe(true);

  await page.goto('/profiles');
  await ready(page);

  // await_human holds its request open until a person is done, so it is not awaited here.
  const waiting = fetch(`${baseURL}/v1/tabs/${tabId}/await_human`, {
    method: 'POST',
    headers: { ...headers, 'content-type': 'application/json' },
    body: JSON.stringify({ reason: 'login', timeout_ms: 60_000 }),
  });

  const bar = page.getByRole('status').filter({ hasText: 'needs you to log in on' });
  await expect(bar).toContainText(`${AGENT_LABEL} needs you to log in on`);
  await expect(bar).toContainText('left');
  await expect(bar.getByRole('link', { name: 'Take control' })).toHaveAttribute('href', new RegExp(`/browsers/${instanceId}\\?tab=${tabId}`));
  await expect.poll(() => page.title()).toContain(NEEDS_YOU_TITLE);
  await page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Browsers', exact: true }).click();
  await expect.poll(() => page.title()).toBe(`${NEEDS_YOU_TITLE}Browsers · brr`);

  await page.getByRole('button', { name: /^Notifications, \d+ unread/ }).click();
  await expect(page.getByRole('dialog', { name: 'Notifications' }).getByText(`${AGENT_LABEL} needs you to log in on`)).toBeVisible();
  await page.keyboard.press('Escape');

  await page.goto('/');
  await ready(page);
  await expect(page.getByRole('region', { name: 'Needs you' })).toContainText(`${AGENT_LABEL} needs you to log in on`);

  await page.goto('/inbox');
  await ready(page);
  const item = page.getByRole('listitem').filter({ hasText: `${AGENT_LABEL} needs you to log in on` });
  await expect(item).toContainText('left');
  await expect(item.getByRole('link', { name: 'Take control' })).toBeVisible();
  await item.getByRole('button', { name: 'Done' }).click();
  await waiting;
  await expect(item).toHaveCount(0);

  await page.goto('/browsers');
  await ready(page);
  await expect(bar).toBeHidden();
  await expect.poll(() => page.title()).toBe('Browsers · brr');
  await page.getByRole('button', { name: /^Notifications/ }).click();
  await expect(page.getByRole('dialog', { name: 'Notifications' }).getByText(`${AGENT_LABEL} needs you to log in on`)).toHaveCount(0);
  expect(pageErrors).toEqual([]);

  await request.delete(`/v1/clients/${agentId}`);
});

test('while a tab waits for you, the browser bar works and the status says it is your turn', async ({ page, request, baseURL, pageErrors }) => {
  const { instanceId, tabId } = seed();
  const { id: agentId } = await (await request.post('/v1/clients', { data: { kind: 'mcp', label: AGENT_LABEL } })).json();
  const headers = { 'Brr-Client': agentId };
  const lease = await request.post('/v1/leases', { headers, data: { instance_id: instanceId, tab_id: tabId, exclusive: false } });
  expect(lease.ok(), await lease.text()).toBe(true);

  await page.goto(`/browsers/${instanceId}?tab=${tabId}`);
  await ready(page);
  await expect(address(page)).toBeDisabled();

  const waiting = fetch(`${baseURL}/v1/tabs/${tabId}/await_human`, {
    method: 'POST',
    headers: { ...headers, 'content-type': 'application/json' },
    body: JSON.stringify({ reason: 'login', timeout_ms: 60_000 }),
  });

  await expect(address(page)).toBeEnabled();
  await expect(page.getByText(`Your turn · ${AGENT_LABEL} is waiting`)).toBeVisible();
  await expect(page.getByText(`In use by ${AGENT_LABEL}`)).toHaveCount(0);

  const target = `${baseURL}/v1/system/info`;
  await address(page).fill(target);
  await address(page).press('Enter');
  await expect
    .poll(async () => {
      const { tabs } = await (await request.get(`/v1/instances/${instanceId}/tabs`)).json();
      return tabs.find((t: { id: string }) => t.id === tabId)?.url;
    })
    .toBe(target);

  await page.getByRole('button', { name: `Done — hand back to ${AGENT_LABEL}` }).click();
  await waiting;
  await expect(page.getByText(`In use by ${AGENT_LABEL}`)).toBeVisible();
  expect(pageErrors).toEqual([]);

  await request.delete(`/v1/clients/${agentId}`);
});

test('events groups kinds, filters by clicking a subject, and says "by you"', async ({ page, pageErrors }) => {
  const { instanceId } = seed();
  await page.goto('/events');
  await ready(page);

  await expect(page.getByRole('heading', { level: 1, name: 'Events' })).toBeVisible();
  const type = page.getByLabel('Type', { exact: true });
  await expect(type.locator('option')).toHaveCount(8);
  await expect(page.getByLabel('Profile', { exact: true })).toBeVisible();
  // The raw kind lives only in the expanded JSON.
  await expect(page.getByRole('table', { name: 'Activity' }).getByText('instance.state_changed')).toHaveCount(0);

  // Other specs add hundreds of profile events, so narrow to browsers before looking for one.
  await type.selectOption({ label: 'Browsers' });
  await page.getByRole('table', { name: 'Activity' }).getByRole('button', { name: /^Browser · / }).first().click();
  await expect(page).toHaveURL(/subject=instance%3A/);

  await page.getByRole('button', { name: 'Show event details' }).first().click();
  await expect(page.getByLabel('Event data').first()).toContainText('"kind"');

  await page.goto(`/events?instance=${instanceId}`);
  await ready(page);
  await expect(page).toHaveURL(new RegExp(`subject=instance%3A${instanceId}`));
  expect(pageErrors).toEqual([]);
});
