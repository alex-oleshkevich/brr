<script lang="ts">
  import { attention } from '$lib/attention/attention.svelte';
  import type { components } from '$lib/api/schema';
  import { session } from '$lib/api/session';
  import { capacity } from '$lib/capacity.svelte';
  import { clock } from '$lib/clock.svelte';
  import { bytes, duration } from '$lib/format';
  import { outcome, profileLabel } from '$lib/instances/actions';
  import { isFinal } from '$lib/runs/runs';
  import Badge from '$lib/ui/Badge.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import StateBadge from '$lib/ui/StateBadge.svelte';
  import Table from '$lib/ui/Table.svelte';

  type Instance = components['schemas']['Instance'];

  const SHOWN = 6;
  const IDLE_STATES = ['running', 'idle', 'reaping'];
  const COLUMNS = [
    { key: 'profile', label: 'Profile' },
    { key: 'tabs', label: 'Tabs', align: 'right' as const, width: '64px' },
    { key: 'clients', label: 'Clients', width: '22%', priority: 2 as const },
    { key: 'idle', label: 'Idle for', width: '96px', priority: 2 as const },
    { key: 'memory', label: 'RAM', align: 'right' as const, width: '88px', priority: 2 as const },
    { key: 'state', label: 'State', width: '150px' },
  ];

  const rows = $derived(
    (capacity.usage?.instances ?? [])
      .filter((i) => !isFinal(i))
      .toSorted((a, b) => (b.started_at ?? b.queued_at) - (a.started_at ?? a.queued_at))
      .slice(0, SHOWN),
  );
  const holders = $derived.by(() => {
    const out = new Map<string, Set<string>>();
    for (const lease of capacity.usage?.leases ?? []) {
      if (lease.released_at != null) continue;
      out.set(lease.instance_id, (out.get(lease.instance_id) ?? new Set()).add(lease.client_id === session.clientId ? 'You' : lease.client_label));
    }

    return out;
  });
  const waiting = $derived(new Set(attention.needsYou.map((n) => n.instanceId)));
  const idleFor = (i: Instance) => (IDLE_STATES.includes(i.state) && i.last_activity_at ? duration(Math.max(0, clock.now - i.last_activity_at)) : '—');
</script>

{#if !capacity.loading && !capacity.error && rows.length === 0}
  <EmptyState compact title="Nothing is running." />
{:else}
  <Table
    caption="Running now"
    columns={COLUMNS}
    {rows}
    key={(row: Instance) => row.id}
    loading={capacity.loading}
    error={capacity.error}
    onretry={() => capacity.reload()}
    empty={{ title: 'Nothing is running.', compact: true }}
    rowClass={() => 'clickable'}
  >
    {#snippet row(item: Instance)}
      {@const failed = outcome(item)}
      <td><a class="name truncate" href="/browsers/{item.id}" title={profileLabel(item)}>{profileLabel(item)}</a></td>
      <td class="num right">{item.tab_count}</td>
      <td class="truncate">{[...(holders.get(item.id) ?? [])].join(', ') || '—'}</td>
      <td class="num">{idleFor(item)}</td>
      <td class="num right">{bytes(item.rss_bytes)}</td>
      <td>
        {#if waiting.has(item.id)}
          <Badge dot tone="warning">Needs you</Badge>
        {:else if failed}
          <Badge dot tone={failed.tone}>{failed.label}</Badge>
        {:else}
          <StateBadge kind="instance" state={item.state} label={item.kind === 'live' && item.state === 'attached' ? 'Connected' : undefined} />
        {/if}
      </td>
    {/snippet}
  </Table>
{/if}

<style>
  :global(tr.clickable) {
    position: relative;
    cursor: pointer;
  }

  .name {
    display: block;
    color: var(--text);
    font-weight: 500;
  }

  .name::after {
    content: '';
    position: absolute;
    inset: 0;
  }
</style>
