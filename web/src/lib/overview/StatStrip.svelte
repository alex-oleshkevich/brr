<script lang="ts">
  import { attention } from '$lib/attention/attention.svelte';
  import { capacity } from '$lib/capacity.svelte';
  import { clock } from '$lib/clock.svelte';
  import { bytes, duration, usd } from '$lib/format';
  import { settingsHref } from '$lib/settings/sections';
  import Button from '$lib/ui/Button.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import Stat from '$lib/ui/Stat.svelte';
  import StatRow from '$lib/ui/StatRow.svelte';

  type Tone = 'neutral' | 'warning' | 'danger';

  const WARN = 0.8;
  const MB = 1_048_576;

  // A count is neutral until it nears its limit; reaching it only makes new work wait, so it never reads as a failure.
  const toneFor = (ratio: number): Tone => (ratio >= WARN ? 'warning' : 'neutral');

  const stats = $derived.by(() => {
    const { info, limits } = capacity;
    if (!info || !limits) return [];

    const max = limits.max_instances + capacity.hostMax;
    const running = capacity.browsers + capacity.hostBrowsers;
    const queue = capacity.queue ?? [];
    const oldest = queue.length ? Math.min(...queue.map((q) => q.queued_at)) : null;
    const adaptive = limits.mode === 'adaptive';
    const floor = limits.adaptive.min_free_ram_mb;

    return [
      { label: 'Browsers running', value: `${running} of ${max}`, tone: toneFor(running / Math.max(1, max)), href: '/browsers' },
      { label: 'Open tabs', value: String(capacity.tabs), sub: `of ${limits.max_tabs_total} allowed`, tone: toneFor(capacity.tabs / Math.max(1, limits.max_tabs_total)) },
      {
        label: 'Waiting to start',
        value: String(queue.length),
        sub: oldest ? `oldest ${duration(Math.max(0, clock.now - oldest))}` : 'nothing waiting',
        tone: (queue.length ? 'warning' : 'neutral') as Tone,
        href: '/browsers?view=waiting',
      },
      {
        label: 'Free memory',
        value: bytes(info.mem_available_mb * MB),
        sub: adaptive ? `brr keeps ${bytes(floor * MB)} free` : `of ${bytes(info.mem_total_mb * MB)}`,
        tone: (adaptive && info.mem_available_mb < floor ? 'danger' : 'neutral') as Tone,
        href: settingsHref('capacity'),
      },
    ];
  });

  const captcha = $derived(attention.captcha?.data);
  const spend = $derived(
    captcha?.api_key?.set
      ? {
          label: 'Captcha spend today',
          value: usd(captcha.spent_today_usd_micros),
          sub: `of ${usd(captcha.daily_usd_micros)} a day`,
          tone: toneFor(captcha.daily_usd_micros > 0 ? captcha.spent_today_usd_micros / captcha.daily_usd_micros : 0),
          href: '/captcha',
        }
      : null,
  );
</script>

{#if capacity.error && !capacity.info}
  <EmptyState tone="danger" compact title="Couldn't load capacity." description={capacity.error.message}>
    {#snippet action()}<Button size="sm" onclick={() => capacity.reload()}>Retry</Button>{/snippet}
  </EmptyState>
{:else}
  <StatRow>
    {#if capacity.loading}
      {#each ['Browsers running', 'Open tabs', 'Waiting to start', 'Free memory'] as label (label)}<Stat {label} value={null} loading />{/each}
    {:else}
      {#each stats as stat (stat.label)}<Stat {...stat} />{/each}
      {#if spend}<Stat {...spend} />{/if}
    {/if}
  </StatRow>
{/if}
