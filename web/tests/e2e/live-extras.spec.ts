import AxeBuilder from '@axe-core/playwright';
import type { Page } from '@playwright/test';
import { expect, ready, seed, test } from './fixtures';

const AXE_TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'];

async function axe(page: Page) {
  const { violations } = await new AxeBuilder({ page }).withTags(AXE_TAGS).analyze();
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join(' | ')}`)).toEqual([]);
}

test('live view: Send login waits for control, then lists the vault logins in an accessible dialog', async ({ page, pageErrors }) => {
  const { instanceId, tabId } = seed();
  await page.goto(`/browsers/${instanceId}?tab=${tabId}`);
  await ready(page);

  const send = page.getByRole('button', { name: 'Send login' });
  await expect(send).toBeDisabled();
  await expect(send).toHaveAttribute('title', /Take control/);

  await page.getByRole('button', { name: 'Take control' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Take control' }).click();
  await expect(send).toBeEnabled();

  await send.click();
  const dialog = page.getByRole('dialog', { name: 'Send login' });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel('Filter logins')).toBeVisible();
  await expect(dialog.getByRole('checkbox', { name: 'Also submit' })).toBeChecked();
  await expect(dialog.locator('[aria-busy="true"]')).toHaveCount(0);
  // Either the vault has logins to pick from or it says it is empty.
  await expect(dialog.getByRole('radio').first().or(dialog.getByText('No logins in the vault yet.'))).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Send', exact: true })).toBeDisabled();
  await axe(page);

  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(dialog).toBeHidden();
  expect(pageErrors).toEqual([]);
});

test('the standalone viewer shows the tab alone, without the app navigation', async ({ page, pageErrors }) => {
  const { instanceId, tabId } = seed();
  await page.goto(`/browsers/${instanceId}/view?tab=${tabId}`);

  await expect(page.getByRole('heading', { level: 1, name: /^Live view/ })).toBeAttached();
  await expect(page.getByRole('navigation')).toHaveCount(0);
  await expect(page.getByRole('banner')).toHaveCount(0);
  await expect(page.getByRole('link', { name: 'Skip to content' })).toHaveCount(0);
  await expect(page.getByRole('img', { name: /^Live view of/ }).or(page.locator('[aria-busy="true"]')).first()).toBeAttached();
  await axe(page);
  expect(pageErrors).toEqual([]);
});

test('the live view uses the available width on a desktop', async ({ page }) => {
  const { instanceId, tabId } = seed();
  await page.setViewportSize({ width: 1920, height: 1080 });
  await page.goto(`/browsers/${instanceId}?tab=${tabId}`);
  await ready(page);

  await expect(page.getByRole('button', { name: 'Run details', exact: true })).toBeVisible();
  const frame = page.locator('#live-view .frame');
  await expect(frame).toBeVisible();
  expect((await frame.boundingBox())?.width).toBeGreaterThan(1400);
});

test.describe('mobile live view', () => {
  test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });

  test('a drag scrolls the page and the text field sends mobile typing', async ({ page }) => {
    const sent: string[] = [];
    page.on('websocket', (ws) => ws.on('framesent', (frame) => {
      if (typeof frame.payload === 'string') sent.push(frame.payload);
    }));

    const { instanceId, tabId } = seed();
    await page.goto(`/browsers/${instanceId}?tab=${tabId}`);
    await ready(page);
    await page.getByRole('button', { name: 'Take control' }).click();
    await page.getByRole('dialog').getByRole('button', { name: 'Take control' }).click();

    const frame = page.getByRole('application', { name: 'Live view' });
    const image = page.getByRole('img', { name: /^Live view of/ });
    await expect(image).toBeVisible();
    await expect.poll(() => image.evaluate((img: HTMLImageElement) => img.naturalWidth)).toBeGreaterThan(0);
    expect((await frame.boundingBox())?.width).toBeGreaterThan(340);

    await page.evaluate(() => {
      HTMLElement.prototype.setPointerCapture = () => {};
      HTMLElement.prototype.hasPointerCapture = () => false;
    });
    const box = await frame.boundingBox();
    if (!box) throw new Error('live view has no bounds');
    const pointer = { pointerType: 'touch', pointerId: 1, clientX: box.x + 100, clientY: box.y + 100 };
    await frame.dispatchEvent('pointerdown', pointer);
    await frame.dispatchEvent('pointermove', { ...pointer, clientY: pointer.clientY - 30 });
    await frame.dispatchEvent('pointerup', { ...pointer, clientY: pointer.clientY - 30 });
    await expect.poll(() => sent.some((message) => message.includes('"event":"wheel"'))).toBe(true);
    expect(sent.some((message) => message.includes('"event":"down"'))).toBe(false);

    await page.getByRole('textbox', { name: 'Type into the page', exact: true }).fill('mobile typing');
    await page.getByRole('button', { name: 'Send', exact: true }).click();
    await expect.poll(() => sent.some((message) => message.includes('"type":"text","text":"mobile typing"'))).toBe(true);
    await expect(page.getByRole('textbox', { name: 'Type into the page', exact: true })).toBeEmpty();

    await page.getByRole('button', { name: 'Zoom 2×' }).click();
    await expect.poll(() => frame.evaluate((view) => view.scrollWidth > view.clientWidth)).toBe(true);
    await frame.dispatchEvent('pointerdown', pointer);
    await frame.dispatchEvent('pointermove', { ...pointer, clientX: pointer.clientX - 30 });
    await frame.dispatchEvent('pointerup', { ...pointer, clientX: pointer.clientX - 30 });
    await expect.poll(() => frame.evaluate((view) => view.scrollLeft)).toBeGreaterThan(0);
  });
});
