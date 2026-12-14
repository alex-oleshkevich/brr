import { expect, ready, seed, test } from './fixtures';

const EXTRA = { key: 'ref', value: 'e2e' };

type Landing = { path: string; params?: Record<string, string> };

const target = (path: string, params: Record<string, string> = {}): Landing => ({ path, params });

const SIMPLE: [string, Landing][] = [
  ['/instances', target('/browsers')],
  ['/history', target('/runs')],
  ['/history?tab=runs', target('/runs')],
  ['/history?tab=activity', target('/events')],
  ['/history?tab=agent-calls', target('/agent-calls')],
  ['/history?tab=files', target('/files')],
  ['/builds', target('/versions')],
  ['/credentials', target('/logins')],
  ['/connect', target('/agents/connect')],
  ['/limits', target('/settings/capacity')],
];

const withExtra = (from: string) => `${from}${from.includes('?') ? '&' : '?'}${EXTRA.key}=${EXTRA.value}`;

function lands(landing: Landing, withExtra: boolean) {
  return (url: URL) => {
    if (url.pathname !== landing.path) return false;
    const expected = { ...landing.params, ...(withExtra ? { [EXTRA.key]: EXTRA.value } : {}) };

    return Object.entries(expected).every(([key, value]) => url.searchParams.get(key) === value);
  };
}

for (const [from, landing] of SIMPLE) {
  test(`${from} redirects to ${landing.path}`, async ({ page, pageErrors }) => {
    await page.goto(from);
    await expect(page).toHaveURL(lands(landing, false));
    await ready(page);
    expect(pageErrors).toEqual([]);
  });

  test(`${from} keeps an extra query parameter`, async ({ page, pageErrors }) => {
    await page.goto(withExtra(from));
    await expect(page).toHaveURL(lands(landing, true));
    await ready(page);
    expect(pageErrors).toEqual([]);
  });
}

test('/instances/:id lands on the running browser and keeps ?tab=', async ({ page, pageErrors }) => {
  const { instanceId, tabId } = seed();
  await page.goto(`/instances/${instanceId}?tab=${tabId}`);

  await expect(page).toHaveURL(lands(target(`/browsers/${instanceId}`, { tab: tabId }), false));
  await ready(page);
  expect(pageErrors).toEqual([]);
});

test('/history?tab=files keeps its filters on /files', async ({ page, pageErrors }) => {
  const { instanceId } = seed();
  await page.goto(`/history?tab=files&browser=${instanceId}`);

  await expect(page).toHaveURL(lands(target('/files', { browser: instanceId }), false));
  expect(new URL(page.url()).searchParams.has('tab')).toBe(false);
  await ready(page);
  expect(pageErrors).toEqual([]);
});

test('/instances/:id of a finished run ends in its run page', async ({ page, pageErrors }) => {
  const { runId } = seed();
  await page.goto(`/instances/${runId}`);

  await expect(page).toHaveURL(lands(target(`/history/${runId}`), false));
  await ready(page);
  expect(pageErrors).toEqual([]);
});

test('/browsers/:id of a finished run lands in History, and /history/:id of a running one in Browsers', async ({ page, pageErrors }) => {
  const { runId, instanceId } = seed();

  await page.goto(`/browsers/${runId}`);
  await expect(page).toHaveURL(lands(target(`/history/${runId}`), false));
  await ready(page);

  await page.goto(`/history/${instanceId}`);
  await expect(page).toHaveURL(lands(target(`/browsers/${instanceId}`), false));
  await ready(page);
  expect(pageErrors).toEqual([]);
});

test('/history?tab=activity&instance= still filters the events by that browser', async ({ page, pageErrors }) => {
  const { instanceId } = seed();
  await page.goto(`/history?tab=activity&instance=${instanceId}`);

  await expect(page).toHaveURL((url) => url.pathname === '/events');
  await ready(page);
  await expect(page).toHaveURL(new RegExp(`subject=instance%3A${instanceId}`));
  expect(pageErrors).toEqual([]);
});
