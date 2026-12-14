<script lang="ts">
  import { attention } from '$lib/attention/attention.svelte';
  import { events } from '$lib/api/events.svelte';
  import { capacity } from '$lib/capacity.svelte';
  import LaunchDialog from '$lib/instances/LaunchDialog.svelte';
  import Blocks from '$lib/overview/Blocks.svelte';
  import { overviewData, trafficByDay } from '$lib/overview/data.svelte';
  import GetStarted from '$lib/overview/GetStarted.svelte';
  import HealthStrip from '$lib/overview/HealthStrip.svelte';
  import NoBrowser from '$lib/overview/NoBrowser.svelte';
  import RunningNow from '$lib/overview/RunningNow.svelte';
  import StatStrip from '$lib/overview/StatStrip.svelte';
  import TrafficCard from '$lib/overview/TrafficCard.svelte';
  import UsageCard from '$lib/overview/UsageCard.svelte';
  import RunTable from '$lib/runs/RunTable.svelte';
  import Button from '$lib/ui/Button.svelte';
  import Card from '$lib/ui/Card.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';

  const data = overviewData();

  let launchOpen = $state(false);

  const builds = $derived(attention.builds);
  const hasBrowser = $derived(builds?.data?.some((b) => ['installed', 'registered'].includes(b.state)) ?? false);
  const running = $derived(capacity.browsers + capacity.hostBrowsers);
  const failingChecks = $derived(data.doctor.data?.filter((c) => c.status === 'fail').length ?? 0);
  const proxied = $derived(trafficByDay(data.traffic.data).some((d) => d.bytes > 0));
  const authInfo = $derived(capacity.info?.auth);
  const access = $derived(!authInfo ? null : !authInfo.enabled ? 'Open access, no sign-in' : authInfo.oauth ? 'Signs in with the operator key or OAuth' : 'Signs in with the operator key');
  const checks = $derived(
    data.doctor.data ? (failingChecks ? `${failingChecks} of ${data.doctor.data.length} checks fail` : `All ${data.doctor.data.length} checks pass`) : null,
  );
</script>

<PageHeader title="Overview">
  {#snippet actions()}
    {#if hasBrowser}<Button variant="primary" icon="play" onclick={() => (launchOpen = true)}>Launch</Button>{/if}
  {/snippet}
</PageHeader>

{#if !builds || builds.loading}
  <div class="stack" aria-busy="true">
    <Skeleton width="360px" height="30px" />
    <Skeleton height="72px" radius="var(--radius-lg)" />
  </div>
{:else if builds.error && !builds.data}
  <EmptyState tone="danger" title="Couldn't load browser versions" description={builds.error.message}>
    {#snippet action()}<Button onclick={() => builds.reload()}>Retry</Button>{/snippet}
  </EmptyState>
{:else if !hasBrowser}
  <div class="stack">
    <HealthStrip {running} {failingChecks} />
    <GetStarted {data} onlaunch={() => (launchOpen = true)} />
    <NoBrowser builds={builds.data ?? []} onchange={() => builds.reload()} />
  </div>
{:else}
  <div class="stack">
    <HealthStrip {running} {failingChecks} />
    <GetStarted {data} onlaunch={() => (launchOpen = true)} />
    <StatStrip />

    <Card title="Running now" flush>
      {#snippet actions()}<Button variant="ghost" size="sm" href="/browsers">All browsers</Button>{/snippet}
      <RunningNow />
    </Card>

    <Blocks {data} />

    <!-- Usage and history mean nothing before the first browser ran. -->
    {#if data.firstRun.data}
      <div class="pair" class:single={!proxied}>
        <UsageCard />
        {#if proxied}<TrafficCard {data} />{/if}
      </div>

      <Card title="Recent runs" flush>
        {#snippet actions()}<Button variant="ghost" size="sm" href="/runs">All runs</Button>{/snippet}
        <RunTable compact runs={data.recent.data} loading={data.recent.loading} error={data.recent.error} onretry={() => data.recent.reload()} />
      </Card>
    {/if}
  </div>
{/if}

<footer class="status">
  <span><span class="dot" class:live={events.status === 'open'} aria-hidden="true"></span>{events.status === 'open' ? 'Live updates on' : 'Reconnecting'}</span>
  {#if access}<span>{access}</span>{/if}
  {#if checks}<a href="/health">{checks}</a>{/if}
  {#if capacity.info}<span>brr {capacity.info.version}</span>{/if}
</footer>

<LaunchDialog bind:open={launchOpen} />

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  .pair {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-6);
    align-items: start;
  }

  .pair.single {
    grid-template-columns: minmax(0, 1fr);
  }

  .status {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-6);
    margin-top: var(--space-12);
    padding-top: var(--space-4);
    border-top: 1px solid var(--border);
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  .status > span {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }

  .status a {
    color: var(--text-muted);
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .dot {
    width: 6px;
    height: 6px;
    border-radius: var(--radius-full);
    background: var(--text-faint);
  }

  .dot.live {
    background: var(--success);
  }

  @media (max-width: 899px) {
    .pair {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
