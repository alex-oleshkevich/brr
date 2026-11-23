import type { Page } from '@playwright/test';
import { expect, test } from './fixtures';

const KEY = 'test-operator-key';

// The daemon under test has no operator key, so /auth/login is stubbed: 204 for KEY, 401 otherwise.
async function stubLogin(page: Page): Promise<{ bodies: unknown[] }> {
  const seen: { bodies: unknown[] } = { bodies: [] };
  await page.route('**/auth/login', async (route) => {
    const body = route.request().postDataJSON() as { key?: string };
    seen.bodies.push(body);
    if (body.key === KEY) await route.fulfill({ status: 204 });
    else await route.fulfill({ status: 401, contentType: 'application/json', body: JSON.stringify({ code: 'Unauthorized', message: 'sign in with the operator key' }) });
  });

  return seen;
}

async function signIn(page: Page, key: string): Promise<void> {
  await page.getByLabel('Operator key').fill(key);
  await page.getByRole('button', { name: 'Sign in' }).click();
}

test('the login page is bare and makes no API calls', async ({ page, pageErrors }) => {
  const calls: string[] = [];
  page.on('request', (request) => {
    const { pathname } = new URL(request.url());
    if (pathname.startsWith('/v1/') || pathname === '/mcp') calls.push(pathname);
  });

  await page.goto('/login');
  await expect(page.getByLabel('Operator key')).toBeVisible();
  await expect(page.getByLabel('Operator key')).toHaveAttribute('type', 'password');
  await expect(page.getByRole('navigation', { name: 'Main' })).toHaveCount(0);
  await page.waitForLoadState('networkidle');

  expect(calls).toEqual([]);
  expect(pageErrors).toEqual([]);
});

test('a wrong key shows "Wrong operator key" and stays on the page', async ({ page, pageErrors }) => {
  await stubLogin(page);
  await page.goto('/login?next=/history');
  await signIn(page, 'nope');

  await expect(page.getByText('Wrong operator key')).toBeVisible();
  await expect(page).toHaveURL(/\/login\?next=/);
  expect(pageErrors).toEqual([]);
});

test('another failure shows a generic error', async ({ page, pageErrors }) => {
  await page.route('**/auth/login', (route) => route.fulfill({ status: 500, contentType: 'application/json', body: '{}' }));
  await page.goto('/login');
  await signIn(page, KEY);

  await expect(page.getByText("Couldn't sign in. Try again.")).toBeVisible();
  await expect(page.getByText('Wrong operator key')).toHaveCount(0);
  expect(pageErrors).toEqual([]);
});

test('the right key posts {key} and lands on next', async ({ page, pageErrors }) => {
  const seen = await stubLogin(page);
  await page.goto('/login?next=%2Fhistory%3Ftab%3Dfiles');
  await signIn(page, KEY);

  await expect(page).toHaveURL((url) => url.pathname === '/history' && url.searchParams.get('tab') === 'files');
  expect(seen.bodies).toEqual([{ key: KEY }]);
  expect(pageErrors).toEqual([]);
});

for (const [name, next] of [
  ['a protocol-relative URL', '//evil.com'],
  ['a tab smuggled into the path', '/%09/evil.com'],
  ['a backslash', '/\\evil.com'],
  ['an absolute foreign URL', 'https://evil.com/x'],
  ['a missing next', null],
] as const) {
  test(`${name} lands on /`, async ({ page, pageErrors }) => {
    await stubLogin(page);
    await page.route('https://evil.com/**', (route) => route.abort());
    await page.goto(next === null ? '/login' : `/login?next=${next}`);
    await signIn(page, KEY);

    await expect(page).toHaveURL((url) => url.pathname === '/' && url.hostname !== 'evil.com');
    expect(pageErrors).toEqual([]);
  });
}
