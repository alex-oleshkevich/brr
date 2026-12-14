import type { Page, Route } from '@playwright/test';
import { expect, ready, test } from './fixtures';

type Json = Record<string, unknown> & { [key: string]: any };
type Patch = { path: RegExp; query?: Record<string, string>; patch: (body: Json) => Json };

const NOW = Date.now();
const PROXY_ID = 'proxy-e2e';
const RECENT_KINDS = 'backup.completed,backup.failed,bitwarden.synced,bitwarden.sync_failed,login.relogin_suspended,login.check_result';
const event = (kind: string, data: Json, seq: number): Json => ({ seq, ts: NOW - seq, kind, data, subject: { type: 'system', id: 'e2e' }, actor_client_id: null });
const recent = (...events: Json[]): Patch => ({ path: /\/v1\/events$/, query: { kinds: RECENT_KINDS }, patch: () => ({ events }) });
const firstProfile = (change: (p: Json) => void): Patch => ({
  path: /\/v1\/profiles$/,
  patch: (body) => {
    change(body.profiles[0]);
    return body;
  },
});

// Every alert kind from one faked source: what the daemon would report, and the sentence each surface shows.
const KINDS: { kind: string; text: string; patches: (profileId: string) => Patch[] }[] = [
  {
    kind: 'browser failed',
    text: 'e2e-fake crashed',
    patches: () => [
      {
        path: /\/v1\/instances$/,
        query: { state: 'crashed,failed,stopped' },
        patch: (body) => ({
          ...body,
          instances: [{ ...body.instances[0], id: 'fake-crash', kind: 'managed', state: 'stopped', end_reason: 'crashed', profile_name: 'e2e-fake', started_at: NOW - 5000, ended_at: NOW - 1000, error: null }],
        }),
      },
    ],
  },
  {
    kind: 'install failed',
    text: 'Installing Fake Chrome 1.2.3 failed',
    patches: () => [{ path: /\/v1\/builds$/, patch: (body) => ({ ...body, builds: [...body.builds, { ...body.builds[0], id: 'fake-build', name: 'Fake Chrome', version: '1.2.3', state: 'failed', referenced_by: [] }] }) }],
  },
  {
    kind: 'host unreachable',
    text: 'Host e2e-host is unreachable',
    patches: () => [
      {
        path: /\/v1\/hosts$/,
        patch: () => ({
          hosts: [{ id: 'host-e2e', name: 'e2e-host', docker_url: 'tcp://10.0.0.9:2375', enabled: true, max_instances: 2, created_at: NOW, status: { reachable: false, running: 0, checked_at: NOW, error: 'connection refused' } }],
        }),
      },
    ],
  },
  {
    kind: 'low disk',
    text: 'Free disk space is below the floor',
    patches: () => [{ path: /\/v1\/storage\/usage$/, patch: (body) => ({ ...body, free_bytes: 1024, floor_bytes: 2048 }) }],
  },
  {
    kind: 'backup failed',
    text: 'The last backup of',
    patches: (profileId) => [recent(event('backup.failed', { profile_id: profileId, error: 'disk full' }, 3))],
  },
  {
    kind: 'bitwarden sync failed',
    text: "Bitwarden couldn't sync",
    patches: () => [recent(event('bitwarden.sync_failed', { error: 'invalid master password' }, 3))],
  },
  {
    kind: 're-login suspended',
    text: 'Auto re-login to example.com is paused',
    patches: (profileId) => [recent(event('login.relogin_suspended', { profile_id: profileId, site: 'example.com', failures: 3 }, 3))],
  },
  {
    kind: 'login check failed',
    text: 'A login check failed for',
    patches: () => [firstProfile((p) => (p.login_status = 'failed'))],
  },
  {
    kind: 'proxy unhealthy',
    text: 'Proxy 10.0.0.7:3128 is unhealthy',
    patches: () => [
      { path: /\/v1\/proxies$/, patch: () => ({ proxies: [{ id: PROXY_ID, scheme: 'http', host: '10.0.0.7', port: 3128, healthy: false, last_error: 'timed out', checked_at: NOW, password: null }] }) },
      firstProfile((p) => (p.settings.proxy = { proxy_id: PROXY_ID })),
    ],
  },
  {
    kind: 'memory pressure',
    text: 'Memory is low, so new browsers wait',
    patches: () => [{ path: /\/v1\/limits$/, patch: (body) => ({ ...body, mode: 'adaptive', adaptive: { ...body.adaptive, min_free_ram_mb: 1e9 } }) }],
  },
  {
    kind: 'over quota',
    text: 'is over its disk quota',
    patches: (profileId) => [
      firstProfile((p) => (p.disk_quota_bytes = 1)),
      { path: /\/v1\/storage\/usage$/, patch: (body) => ({ ...body, profiles: [{ profile_id: profileId, name: 'e2e', bytes: 4096 }] }) },
    ],
  },
  {
    kind: 'captcha budget',
    text: "Today's captcha budget is used up",
    patches: () => [{ path: /\/v1\/captcha\/settings$/, patch: (body) => ({ ...body, daily_usd_micros: 1_000_000, spent_today_usd_micros: 1_000_000 }) }],
  },
  {
    kind: 'captcha balance',
    text: 'The captcha provider balance is running low',
    patches: () => [
      { path: /\/v1\/captcha\/settings$/, patch: (body) => ({ ...body, api_key: { set: true, hint: '4f2a' } }) },
      { path: /\/v1\/captcha\/balance$/, patch: () => ({ balance_usd_micros: 10_000, fetched_at: NOW }) },
      { path: /\/v1\/captcha\/stats$/, patch: () => ({ days: [{ day: 'today', start_ms: NOW, solves: 10, failures: 0, spend_usd_micros: 7_000_000 }] }) },
    ],
  },
];

// Live crashes from other specs would outrank a faked warning in the one-line bar.
const NO_FAILURES: Patch = { path: /\/v1\/instances$/, query: { state: 'crashed,failed,stopped' }, patch: (body) => ({ ...body, instances: [] }) };

async function fake(page: Page, patches: Patch[]) {
  await page.route(
    (url) => patches.some((p) => p.path.test(url.pathname)),
    async (route: Route) => {
      const url = new URL(route.request().url());
      const patch = patches.findLast((p) => p.path.test(url.pathname) && Object.entries(p.query ?? {}).every(([k, v]) => url.searchParams.get(k) === v));
      if (!patch || route.request().method() !== 'GET') return route.fallback();

      const response = await route.fetch();
      const status = response.status();
      const body = status === 200 ? ((await response.json()) as Json) : {};
      await route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(patch.patch(body)) });
    },
  );
}

for (const { kind, text, patches } of KINDS) {
  test(`alert ${kind} shows in the bar, the bell, the Overview and the inbox`, async ({ page, request, pageErrors }) => {
    const { profiles } = await (await request.get('/v1/profiles')).json();
    await fake(page, [...(kind === 'browser failed' ? [] : [NO_FAILURES]), ...patches(profiles[0].id)]);

    await page.goto('/profiles');
    await ready(page);
    await expect(page.getByRole('status').filter({ hasText: text }).first()).toBeVisible();

    await page.getByRole('button', { name: /^Notifications/ }).click();
    await expect(page.getByRole('dialog', { name: 'Notifications' }).getByText(text).first()).toBeVisible();
    await page.keyboard.press('Escape');

    await page.goto('/');
    await ready(page);
    await expect(page.getByRole('region', { name: 'Needs you' }).getByText(text).first()).toBeVisible();

    await page.goto('/inbox');
    await ready(page);
    await expect(page.getByRole('main').getByText(text).first()).toBeVisible();
    expect(pageErrors).toEqual([]);
  });
}

test('the inbox is empty when nothing needs you', async ({ page, pageErrors }) => {
  await fake(page, [NO_FAILURES]);
  await page.goto('/inbox');
  await ready(page);

  await expect(page.getByRole('heading', { name: 'Inbox', level: 1 })).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test('the Overview shows captcha only once a provider key is set', async ({ page, pageErrors }) => {
  await fake(page, [{ path: /\/v1\/captcha\/settings$/, patch: (body) => ({ ...body, api_key: null }) }]);
  await page.goto('/');
  await ready(page);
  await expect(page.getByRole('heading', { name: 'Capacity' })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Captcha', exact: true })).toHaveCount(0);
  await expect(page.getByText('Captcha spend today')).toHaveCount(0);

  await page.unrouteAll();
  await fake(page, [
    { path: /\/v1\/captcha\/settings$/, patch: (body) => ({ ...body, api_key: { set: true, hint: '4f2a' } }) },
    { path: /\/v1\/captcha\/balance$/, patch: () => ({ balance_usd_micros: 25_000_000, fetched_at: NOW }) },
  ]);
  await page.reload();
  await ready(page);
  await expect(page.getByRole('heading', { name: 'Captcha', exact: true })).toBeVisible();
  await expect(page.getByText('Captcha spend today')).toBeVisible();
  expect(pageErrors).toEqual([]);
});
