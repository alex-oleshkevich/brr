import AxeBuilder from '@axe-core/playwright';
import type { Page } from '@playwright/test';
import { expect, ready, test } from './fixtures';

const AXE_TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'];

const toolsPage = (page: Page) => page.locator('main');

async function axe(page: Page) {
  const { violations } = await new AxeBuilder({ page }).withTags(AXE_TAGS).analyze();
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join(' | ')}`)).toEqual([]);
}

async function save(page: Page) {
  const bar = page.getByRole('region', { name: 'Unsaved changes' });
  await bar.getByRole('button', { name: 'Save' }).click();
  await expect(bar).toBeHidden();
}

test('turning a tool off persists, and Agent calls renders', async ({ page, request, pageErrors }) => {
  let original: string[] | undefined;
  try {
    const before = (await (await request.get('/v1/settings')).json()) as { settings: { mcp: { disabled_tools: string[] } } };
    original = before.settings.mcp.disabled_tools;

    await page.goto('/agents/tools');
    await ready(page);
    const dialog = toolsPage(page);
    const browser = dialog.getByRole('button', { name: /^browser/ });
    if ((await browser.getAttribute('aria-expanded')) === 'false') await browser.click();
    const tool = dialog.getByRole('checkbox', { name: 'evaluate', exact: true });
    await expect(tool).toBeVisible();
    if (!(await tool.isChecked())) {
      await tool.check();
      await save(page);
    }
    await tool.uncheck();
    await save(page);

    await page.reload();
    await ready(page);
    const again = toolsPage(page);
    if ((await again.getByRole('button', { name: /^browser/ }).getAttribute('aria-expanded')) === 'false') {
      await again.getByRole('button', { name: /^browser/ }).click();
    }
    await expect(again.getByRole('checkbox', { name: 'evaluate', exact: true })).not.toBeChecked();
    const saved = (await (await request.get('/v1/settings')).json()) as { settings: { mcp: { disabled_tools: string[] } } };
    expect(saved.settings.mcp.disabled_tools).toContain('evaluate');
    await axe(page);

    await page.goto('/agent-calls');
    await ready(page);
    await expect(page.getByRole('heading', { level: 1, name: 'Agent calls' })).toBeVisible();
    await expect(page.getByRole('table', { name: 'Agent calls' })).toBeVisible();
    await axe(page);
    expect(pageErrors).toEqual([]);
  } finally {
    if (original) {
      const restored = await request.patch('/v1/settings', { data: { 'mcp.disabled_tools': original } });
      expect(restored.ok()).toBeTruthy();
    }
  }
});
