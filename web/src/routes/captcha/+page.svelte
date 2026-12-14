<script lang="ts">
  import { api, unwrap } from '$lib/api/client';
  import { liveQuery } from '$lib/api/live.svelte';
  import { pagedQuery } from '$lib/api/paged.svelte';
  import type { components } from '$lib/api/schema';
  import { clock } from '$lib/clock.svelte';
  import { absolute, count, relative, usd } from '$lib/format';
  import { matchesText, urlState } from '$lib/list.svelte';
  import { settingsHref } from '$lib/settings/sections';
  import Badge from '$lib/ui/Badge.svelte';
  import BarChart from '$lib/ui/BarChart.svelte';
  import Button from '$lib/ui/Button.svelte';
  import Card from '$lib/ui/Card.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import FilterBar from '$lib/ui/FilterBar.svelte';
  import OrderLabel from '$lib/ui/OrderLabel.svelte';
  import PagedFooter from '$lib/ui/PagedFooter.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import SegmentedControl from '$lib/ui/SegmentedControl.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';
  import Stat from '$lib/ui/Stat.svelte';
  import StatRow from '$lib/ui/StatRow.svelte';
  import Table from '$lib/ui/Table.svelte';

  type Solve = components['schemas']['CaptchaSolve'];
  type Tone = 'neutral' | 'warning' | 'danger';

  const LIMIT = 50;
  const MICROS = 1_000_000;
  const WARN = 0.8;
  const BALANCE_AVERAGE_DAYS = 7;
  const KEY_URL = 'https://2captcha.com/enterpage';
  const RANGES = [
    { value: '7', label: '7 days' },
    { value: '14', label: '14 days' },
    { value: '30', label: '30 days' },
  ];
  const TYPE_LABELS: Record<Solve['type'], string> = {
    recaptcha_v2: 'reCAPTCHA v2',
    recaptcha_v3: 'reCAPTCHA v3',
    hcaptcha: 'hCaptcha',
    turnstile: 'Turnstile',
    funcaptcha: 'FunCaptcha',
    geetest: 'GeeTest',
    datadome: 'DataDome',
    image: 'Image',
  };
  const RESULT_OPTIONS = [
    { value: '', label: 'Any result' },
    { value: 'solved', label: 'Solved' },
    { value: 'failed', label: 'Failed' },
  ];
  const TYPE_OPTIONS = [{ value: '', label: 'Any type' }, ...Object.entries(TYPE_LABELS).map(([value, label]) => ({ value, label }))];

  const view = urlState({ q: '', result: '', type: '', days: '7' });

  const settings = liveQuery(() => unwrap(api.GET('/v1/captcha/settings')), { kinds: ['captcha.*'] });
  const stats = liveQuery(async () => (await unwrap(api.GET('/v1/captcha/stats', { params: { query: { days: Number(view.days) } } }))).days, {
    kinds: ['captcha.*'],
  });
  const week = liveQuery(async () => (await unwrap(api.GET('/v1/captcha/stats', { params: { query: { days: BALANCE_AVERAGE_DAYS } } }))).days, {
    kinds: ['captcha.*'],
  });
  const solves = pagedQuery(
    async (cursor) => {
      const page = await unwrap(api.GET('/v1/captcha/solves', { params: { query: { limit: LIMIT, cursor } } }));
      return { items: page.solves, next: page.next_cursor };
    },
    { kinds: ['captcha.*'], key: (solve) => solve.id, moreError: "Couldn't load more solves" },
  );

  const keySet = $derived(settings.data?.api_key?.set === true);

  let balance = $state<{ micros: number } | { error: string } | null>(null);
  let balanceLoading = $state(false);

  async function loadBalance() {
    balanceLoading = true;
    try {
      balance = { micros: (await unwrap(api.GET('/v1/captcha/balance'))).balance_usd_micros };
    } catch (e) {
      balance = { error: e instanceof Error ? e.message : 'The provider did not answer.' };
    } finally {
      balanceLoading = false;
    }
  }

  $effect(() => {
    if (keySet) void loadBalance();
    else balance = null;
  });

  const toneFor = (part: number, limit: number): Tone => (limit > 0 && part >= limit ? 'danger' : limit > 0 && part / limit >= WARN ? 'warning' : 'neutral');

  const days = $derived(stats.data ?? []);
  const attempts = $derived(days.reduce((n, d) => n + d.solves + d.failures, 0));
  const solved = $derived(days.reduce((n, d) => n + d.solves, 0));
  const spend = $derived(days.reduce((n, d) => n + d.spend_usd_micros, 0));
  const weeklyAverage = $derived((week.data ?? []).reduce((n, d) => n + d.spend_usd_micros, 0) / BALANCE_AVERAGE_DAYS);

  const balanceStat = $derived.by(() => {
    if (!keySet) return { value: null, sub: 'Add a provider key to see it' };
    if (balance === null) return { value: null, sub: undefined, loading: true };
    if ('error' in balance) return { value: 'Unknown', sub: "Couldn't check it", tone: 'danger' as Tone };
    const left = weeklyAverage > 0 ? Math.floor(balance.micros / weeklyAverage) : null;
    return { value: usd(balance.micros), sub: left === null ? 'Nothing spent in the last 7 days' : `About ${count(left)} ${left === 1 ? 'day' : 'days'} at the 7-day average` };
  });

  const dayLabel = (startMs: number) =>
    new Date(startMs).toLocaleDateString(undefined, Number(view.days) <= 7 ? { weekday: 'short' } : { month: 'short', day: 'numeric' });
  const spendPoints = $derived(days.map((d) => ({ x: dayLabel(d.start_ms), values: { spend: d.spend_usd_micros / MICROS } })));
  const solvePoints = $derived(days.map((d) => ({ x: dayLabel(d.start_ms), values: { solved: d.solves, failed: d.failures } })));

  const filtering = $derived(view.q.trim() !== '' || view.result !== '' || view.type !== '');
  const rows = $derived(
    solves.items?.filter((s) => matchesText(view.q, s.site) && (!view.result || s.result === view.result) && (!view.type || s.type === view.type)),
  );

  const solveDuration = (ms: number) =>
    ms < 1000 ? `${(ms / 1000).toFixed(1)} s` : ms < 60_000 ? `${Math.floor(ms / 1000)} s` : `${Math.floor(ms / 60_000)} min ${Math.floor((ms % 60_000) / 1000)} s`;

  function clear() {
    view.q = '';
    view.result = '';
    view.type = '';
  }

  const columns = [
    { key: 'time', label: 'Time', width: '14%' },
    { key: 'site', label: 'Site' },
    { key: 'type', label: 'Type', width: '16%', priority: 2 as const },
    { key: 'result', label: 'Result', width: '14%' },
    { key: 'cost', label: 'Cost', width: '12%', align: 'right' as const, priority: 2 as const },
    { key: 'duration', label: 'Took', width: '12%', align: 'right' as const, priority: 3 as const },
  ];
</script>

<PageHeader title="Captcha solves" description="What brr spent solving captchas, how often it worked, and every solve.">
  {#snippet actions()}
    <Button href={settingsHref('captcha')}>Captcha settings</Button>
  {/snippet}
</PageHeader>

{#snippet clearAction()}
  <Button onclick={clear}>Clear filters</Button>
{/snippet}

{#snippet more()}
  <PagedFooter list={solves} />
{/snippet}

<div class="stack">
  {#if settings.error && !settings.data}
    <EmptyState tone="danger" title="Couldn't load captcha settings" description={settings.error.message}>
      {#snippet action()}<Button onclick={() => settings.reload()}>Retry</Button>{/snippet}
    </EmptyState>
  {:else}
    {#if settings.data && !keySet}
      <p class="notice" role="status">
        Captcha solving is off until you add a 2captcha key.
        <a href={settingsHref('captcha', 'captcha.api_key')}>Add a key in Settings</a>
        <span aria-hidden="true">·</span>
        <a href={KEY_URL} target="_blank" rel="noreferrer">Get a key</a>
      </p>
    {/if}

    <StatRow>
      {#if !settings.data}
        {#each ['Spent today', 'Solves today', 'Success rate', 'Balance'] as label (label)}<Stat {label} value={null} loading />{/each}
      {:else}
        {@const s = settings.data}
        <Stat label="Spent today" value={usd(s.spent_today_usd_micros)} sub="of {usd(s.daily_usd_micros)} a day" tone={toneFor(s.spent_today_usd_micros, s.daily_usd_micros)} />
        <Stat label="Solves today" value={count(s.solves_today)} sub="of {count(s.daily_solves)} a day" tone={toneFor(s.solves_today, s.daily_solves)} />
        <Stat
          label="Success rate"
          value={attempts ? `${Math.round((solved / attempts) * 100)}%` : null}
          sub={attempts ? `${count(solved)} of ${count(attempts)} in ${view.days} days` : `No solves in ${view.days} days`}
          loading={stats.loading && !stats.data}
        />
        <Stat label="Balance" value={balanceStat.value} sub={balanceStat.sub} tone={balanceStat.tone} loading={balanceStat.loading}>
          {#if keySet && balance !== null}
            <span class="stat-action"><Button variant="ghost" size="sm" icon="refresh" loading={balanceLoading} onclick={loadBalance}>Refresh</Button></span>
          {/if}
        </Stat>
      {/if}
    </StatRow>

    {#if balance && 'error' in balance}
      <p class="notice danger" role="status">Couldn't check the balance: {balance.error}</p>
    {/if}
    {#if settings.data && (settings.data.spent_today_usd_micros >= settings.data.daily_usd_micros || settings.data.solves_today >= settings.data.daily_solves) && keySet}
      <p class="notice danger" role="status">Today's budget is used up. New captchas go to a person until midnight.</p>
    {/if}
  {/if}

  <section class="charts" aria-labelledby="charts-title">
    <div class="charts-head">
      <h2 id="charts-title">History</h2>
      <SegmentedControl label="Range" bind:value={view.days} options={RANGES} />
    </div>
    {#if stats.error && !stats.data}
      <EmptyState tone="danger" title="Couldn't load captcha history" description={stats.error.message}>
        {#snippet action()}<Button onclick={() => stats.reload()}>Retry</Button>{/snippet}
      </EmptyState>
    {:else}
      <div class="pair">
        <Card title="Spend" description={stats.data ? `${usd(spend)} in ${view.days} days` : undefined}>
          {#if !stats.data}
            <div aria-busy="true"><Skeleton height="200px" radius="var(--radius-md)" /></div>
          {:else if spend === 0}
            <EmptyState compact title="Nothing spent in {view.days} days." />
          {:else}
            <BarChart label="Captcha spend per day" series={[{ key: 'spend', label: 'Spend' }]} data={spendPoints} format={(n) => usd(n * MICROS)} />
          {/if}
        </Card>
        <Card title="Solves" description={stats.data ? `${count(attempts)} in ${view.days} days` : undefined}>
          {#if !stats.data}
            <div aria-busy="true"><Skeleton height="200px" radius="var(--radius-md)" /></div>
          {:else if attempts === 0}
            <EmptyState compact title="No captchas in {view.days} days." />
          {:else}
            <BarChart
              label="Captcha solves per day"
              series={[
                { key: 'solved', label: 'Solved' },
                { key: 'failed', label: 'Failed' },
              ]}
              data={solvePoints}
            />
          {/if}
        </Card>
      </div>
    {/if}
  </section>

  <section class="log" aria-labelledby="log-title">
    <h2 id="log-title">Solve log</h2>
    {#if solves.items?.length}
      <FilterBar
        label="Filter solves"
        placeholder="Filter by site"
        bind:query={view.q}
        filtered={filtering}
        onclear={clear}
        shown={rows?.length ?? 0}
        total={solves.items.length}
        noun="solve"
      >
        <Select label="Result" hideLabel bind:value={view.result} options={RESULT_OPTIONS} />
        <Select label="Type" hideLabel bind:value={view.type} options={TYPE_OPTIONS} />
        <OrderLabel />
      </FilterBar>
    {/if}

    <Table
      caption="Captcha solves"
      {columns}
      {rows}
      key={(row: Solve) => row.id}
      loading={solves.loading}
      error={solves.error}
      onretry={() => solves.reload()}
      empty={filtering
        ? { title: 'No matching solves', description: 'Try another site, result or type.', action: clearAction }
        : { title: 'No captchas solved yet', description: 'Solves appear here as brr meets captchas on the pages it opens.' }}
      footer={solves.hasMore || solves.capped ? more : undefined}
    >
      {#snippet row(solve: Solve)}
        <td><time datetime={new Date(solve.ts).toISOString()} title={absolute(solve.ts)}>{relative(solve.ts, clock.now)}</time></td>
        <td class="truncate" title={solve.site}>{solve.site}</td>
        <td class="truncate">{TYPE_LABELS[solve.type] ?? solve.type}</td>
        <td>
          {#if solve.result === 'solved'}
            <Badge tone="success">Solved</Badge>
          {:else}
            <span title={solve.error ?? undefined}><Badge tone="danger">Failed</Badge></span>
          {/if}
        </td>
        <td class="num right">{usd(solve.cost_usd_micros)}</td>
        <td class="num right">{solveDuration(solve.duration_ms)}</td>
      {/snippet}
    </Table>
  </section>
</div>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  .notice {
    margin: 0;
    padding: var(--space-3) var(--space-4);
    background: var(--surface-sunken);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    color: var(--text-muted);
  }

  .notice.danger {
    background: var(--danger-soft);
    border-color: var(--danger-border);
    color: var(--danger);
  }

  .notice a {
    color: var(--text);
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .stat-action {
    margin-left: calc(var(--space-2) * -1);
  }

  .charts,
  .log {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .charts-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  h2 {
    font-size: var(--text-lg-size);
    line-height: var(--text-lg-line);
  }

  .pair {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-6);
    align-items: start;
  }

  @media (max-width: 899px) {
    .pair {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
