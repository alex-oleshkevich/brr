<script lang="ts">
  import { attention } from '$lib/attention/attention.svelte';
  import type { components } from '$lib/api/schema';
  import { SOURCE_ENGINE } from '$lib/builds/labels';
  import { capacity } from '$lib/capacity.svelte';
  import { bytes, count, usd } from '$lib/format';
  import Skeleton from '$lib/ui/Skeleton.svelte';
  import type { OverviewData } from './data.svelte';

  type Instance = components['schemas']['Instance'];
  type Fact = { label: string; value: string; tone?: 'warning' | 'danger' };
  type Block = { title: string; href: string; facts: Fact[] | null; empty?: string };

  const GB = 1_073_741_824;
  const STATS_DAYS = 7;
  const ENGINES = [
    { key: 'chromium', label: 'Chromium' },
    { key: 'camoufox', label: 'Camoufox' },
  ] as const;

  let { data }: { data: OverviewData } = $props();

  const engineOf = (i: Instance) => (i.build ? SOURCE_ENGINE[i.build.source] : null);
  const ofMax = (n: number, max: number) => (max > 0 ? `${n} of ${max}` : String(n));

  const capacityBlock = $derived.by<Block>(() => {
    const { info, limits, usage } = capacity;
    const block = { title: 'Capacity', href: '/browsers' };
    if (!info || !limits || !usage) return { ...block, facts: null };

    const local = usage.instances.filter((i) => i.kind === 'managed' && !i.host_id);
    const facts: Fact[] = ENGINES.filter(({ key }) => limits.max_instances_per_engine[key] > 0 || local.some((i) => engineOf(i) === key)).map(({ key, label }) => ({
      label,
      value: ofMax(local.filter((i) => engineOf(i) === key).length, limits.max_instances_per_engine[key]),
    }));
    if (capacity.hostMax > 0) {
      facts.push({ label: 'This machine', value: ofMax(capacity.browsers, limits.max_instances) });
      for (const host of data.hosts.data ?? []) {
        facts.push({ label: host.name, value: host.status.reachable ? ofMax(host.status.running, host.max_instances) : 'Unreachable', tone: host.status.reachable ? undefined : 'danger' });
      }
    }
    const adaptive = limits.mode === 'adaptive';
    facts.push({
      label: 'Load',
      value: `${info.load_per_core.toFixed(2)} per core`,
      tone: adaptive && info.load_per_core > limits.adaptive.max_load_per_core ? 'warning' : undefined,
    });
    facts.push({ label: 'Limits', value: adaptive ? 'Adaptive to memory and load' : 'Fixed counts' });

    return { ...block, facts };
  });

  const agentsBlock = $derived.by<Block>(() => {
    const block = { title: 'Agents', href: '/agent-calls' };
    const clients = data.clients.data;
    const calls = data.calls.data;
    if (!clients || !calls) return { ...block, facts: null };

    const agents = clients.filter((c) => c.kind !== 'ui' && !c.ended_at);
    const failed = calls.filter((c) => !c.ok).length;
    const slowest = calls.reduce<(typeof calls)[number] | null>((max, c) => (!max || c.duration_ms > max.duration_ms ? c : max), null);
    const facts: Fact[] = [
      { label: 'Connected', value: agents.length ? agents.map((c) => c.label).join(', ') : 'None' },
      { label: 'Calls in the last hour', value: count(calls.length) },
    ];
    if (calls.length) {
      facts.push({ label: 'Failed', value: `${Math.round((failed / calls.length) * 100)}%`, tone: failed / calls.length >= 0.2 ? 'warning' : undefined });
      if (slowest) facts.push({ label: 'Slowest tool', value: `${slowest.tool}, ${(slowest.duration_ms / 1000).toFixed(1)} s` });
    }
    if (data.grants.data?.length) facts.push({ label: 'Signed-in apps', value: String(data.grants.data.length) });

    return { ...block, facts };
  });

  const storageBlock = $derived.by<Block>(() => {
    const block = { title: 'Storage', href: '/storage' };
    const usage = attention.storage?.data;
    if (!usage) return { ...block, facts: null };

    const files = usage.artifacts.reduce((sum, a) => sum + a.bytes, 0);
    const cap = (data.settings.data?.settings.retention.artifacts_max_total_gb ?? 0) * GB;
    const profiles = usage.profiles.reduce((sum, p) => sum + p.bytes, 0);
    const builds = usage.builds.reduce((sum, b) => sum + b.bytes, 0);

    return {
      ...block,
      facts: [
        {
          label: 'Free disk',
          value: usage.floor_bytes > 0 ? `${bytes(usage.free_bytes)}, floor ${bytes(usage.floor_bytes)}` : bytes(usage.free_bytes),
          tone: usage.floor_bytes > 0 && usage.free_bytes < usage.floor_bytes ? 'danger' : undefined,
        },
        { label: 'Files', value: cap > 0 ? `${bytes(files)} of ${bytes(cap)}` : bytes(files), tone: cap > 0 && files > cap ? 'warning' : undefined },
        { label: 'Profiles', value: bytes(profiles) },
        { label: 'Browser versions', value: bytes(builds) },
      ],
    };
  });

  const versionsBlock = $derived.by<Block>(() => {
    const block = { title: 'Browser versions', href: '/versions' };
    const builds = attention.builds?.data;
    if (!builds) return { ...block, facts: null };

    const ready = builds.filter((b) => ['installed', 'registered'].includes(b.state));
    const failed = builds.filter((b) => b.state === 'failed').length;
    const facts: Fact[] = [
      { label: 'Installed', value: String(ready.length) },
      { label: 'In use', value: String(ready.filter((b) => b.referenced_by.length > 0).length) },
    ];
    if (builds.some((b) => b.state === 'installing')) facts.push({ label: 'Installing', value: String(builds.filter((b) => b.state === 'installing').length) });
    if (failed) facts.push({ label: 'Failed installs', value: String(failed), tone: 'danger' });
    const checkAt = data.settings.data?.settings.builds.check_at;
    if (checkAt) facts.push({ label: 'Checks for updates', value: `Daily at ${checkAt}` });

    return { ...block, facts };
  });

  const captchaBlock = $derived.by<Block | null>(() => {
    const view = attention.captcha?.data;
    if (!view?.api_key?.set) return null;

    const block = { title: 'Captcha', href: '/captcha' };
    const days = attention.stats?.data ?? [];
    const solves = days.reduce((sum, d) => sum + d.solves, 0);
    const failures = days.reduce((sum, d) => sum + d.failures, 0);
    const average = days.reduce((sum, d) => sum + d.spend_usd_micros, 0) / STATS_DAYS;
    const balance = attention.balance?.data;
    const facts: Fact[] = [
      { label: 'Spent today', value: `${usd(view.spent_today_usd_micros)} of ${usd(view.daily_usd_micros)}` },
      { label: 'Solves today', value: ofMax(view.solves_today, view.daily_solves) },
      { label: 'Solved, last 7 days', value: solves + failures > 0 ? `${Math.round((solves / (solves + failures)) * 100)}% of ${solves + failures}` : 'None yet' },
    ];
    if (balance) {
      const daysLeft = average > 0 ? Math.floor(balance.balance_usd_micros / average) : null;
      facts.push({ label: 'Balance', value: daysLeft === null ? usd(balance.balance_usd_micros) : `${usd(balance.balance_usd_micros)}, about ${daysLeft} days` });
    } else if (attention.balance?.error) {
      facts.push({ label: 'Balance', value: "Couldn't check", tone: 'warning' });
    }

    return { ...block, facts };
  });

  const blocks = $derived([capacityBlock, agentsBlock, storageBlock, versionsBlock, ...(captchaBlock ? [captchaBlock] : [])]);
</script>

<div class="blocks">
  {#each blocks as block (block.title)}
    <section class="block" aria-labelledby="block-{block.title}">
      <h2 id="block-{block.title}"><a href={block.href}>{block.title}<span class="chevron" aria-hidden="true">›</span></a></h2>
      {#if block.facts === null}
        <div class="loading" aria-busy="true">
          {#each { length: 3 } as _, i (i)}<Skeleton width="{60 + ((i * 13) % 30)}%" />{/each}
        </div>
      {:else}
        <dl>
          {#each block.facts as fact (fact.label)}
            <div class="fact">
              <dt>{fact.label}</dt>
              <dd class="num tone-{fact.tone ?? 'neutral'}" title={fact.value}>{fact.value}</dd>
            </div>
          {/each}
        </dl>
      {/if}
    </section>
  {/each}
</div>

<style>
  .blocks {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: var(--space-8) var(--space-8);
  }

  .block {
    min-width: 0;
  }

  h2 {
    margin-bottom: var(--space-2);
    font-size: var(--text-lg-size);
    line-height: var(--text-lg-line);
    letter-spacing: -0.005em;
  }

  h2 a {
    color: var(--text);
    text-underline-offset: 3px;
  }

  h2 a:hover {
    text-decoration: underline;
  }

  .chevron {
    margin-left: var(--space-1);
    color: var(--text-muted);
  }

  dl {
    margin: 0;
  }

  .fact {
    display: flex;
    justify-content: space-between;
    gap: var(--space-4);
    min-height: 32px;
    align-items: center;
    border-bottom: 1px solid var(--border);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  .fact:last-child {
    border-bottom: 0;
  }

  dt {
    flex: none;
    color: var(--text-muted);
  }

  dd {
    min-width: 0;
    margin: 0;
    overflow: hidden;
    text-align: right;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tone-warning {
    color: var(--warning);
  }

  .tone-danger {
    color: var(--danger);
  }

  .loading {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding-top: var(--space-2);
  }
</style>
