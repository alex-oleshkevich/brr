<script lang="ts">
  import { api, unwrap } from '$lib/api/client';
  import { liveQuery } from '$lib/api/live.svelte';
  import { bytes } from '$lib/format';
  import Button from '$lib/ui/Button.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import SegmentedControl from '$lib/ui/SegmentedControl.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';

  const KB = 1024;
  const SIZES = [
    { value: '16', label: '16 KB' },
    { value: '64', label: '64 KB' },
    { value: '256', label: '256 KB' },
    { value: '1024', label: '1 MB' },
  ];

  // Without an instanceId it shows the daemon's own log.
  let { instanceId, maxKb = $bindable('64') }: { instanceId?: string; maxKb?: string } = $props();

  let pre = $state<HTMLPreElement>();

  const log = liveQuery(
    () => {
      const query = { max_kb: Number(maxKb) };
      return instanceId
        ? unwrap(api.GET('/v1/instances/{instance_id}/log', { params: { path: { instance_id: instanceId }, query } }))
        : unwrap(api.GET('/v1/system/log', { params: { query } }));
    },
    { kinds: [] },
  );

  const rawHref = $derived(instanceId ? `/v1/instances/${instanceId}/log/raw` : '/v1/system/log/raw');
  const name = $derived(instanceId ? 'browser log' : 'daemon log');
  const meta = $derived(
    !log.data ? null : log.data.truncated ? `The last ${bytes(Number(maxKb) * KB)} of ${bytes(log.data.size_bytes)}` : `The whole log, ${bytes(log.data.size_bytes)}`,
  );

  // The newest lines are at the end, and they are what someone opens a log for.
  $effect(() => {
    if (log.data && pre) pre.scrollTop = pre.scrollHeight;
  });
</script>

<div class="viewer">
  <div class="bar">
    <SegmentedControl label="How much to show" bind:value={maxKb} options={SIZES} />
    <div class="end">
      {#if meta}<span class="meta">{meta}</span>{/if}
      <Button size="sm" icon="refresh" loading={log.loading && !!log.data} onclick={() => log.reload()}>Refresh</Button>
      <Button size="sm" icon="download" href={rawHref} download>Download</Button>
    </div>
  </div>

  {#if log.error?.code === 'NotFound' && !log.data}
    <EmptyState
      title="There is no {name}"
      description={instanceId ? 'brr keeps no log for an attached browser, and an old log may have been cleaned up.' : 'This daemon writes no log file. Started with brr daemon start it does; in a container its log is the container output.'}
    />
  {:else if log.error && !log.data}
    <EmptyState tone="danger" title="Couldn't read the {name}" description={log.error.message}>
      {#snippet action()}<Button onclick={() => log.reload()}>Retry</Button>{/snippet}
    </EmptyState>
  {:else if !log.data}
    <div aria-busy="true"><Skeleton height="320px" radius="var(--radius-md)" /></div>
  {:else if log.data.text === ''}
    <EmptyState compact title="The {name} is empty." />
  {:else}
    <!-- Log text comes from browsers and the daemon: it is shown as text, never as markup. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <pre bind:this={pre} tabindex="0" aria-label="The {name}">{log.data.text}</pre>
  {/if}
</div>

<style>
  .viewer {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2) var(--space-3);
  }

  .end {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .meta {
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
    font-variant-numeric: tabular-nums;
  }

  pre {
    height: min(480px, 60vh);
    margin: 0;
    padding: var(--space-3) var(--space-4);
    overflow: auto;
    background: var(--surface-sunken);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    color: var(--text);
    font-family: var(--font-mono);
    font-size: var(--text-mono-size);
    line-height: var(--text-mono-line);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  pre:focus-visible {
    outline: 2px solid var(--ring);
    outline-offset: 2px;
  }
</style>
