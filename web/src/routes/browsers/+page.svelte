<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import { api, unwrap } from '$lib/api/client';
  import { allInstances, allLeases } from '$lib/api/lists';
  import { session } from '$lib/api/session';
  import { liveQuery } from '$lib/api/live.svelte';
  import type { components } from '$lib/api/schema';
  import { attention } from '$lib/attention/attention.svelte';
  import { buildLabel } from '$lib/builds/labels';
  import { capacity } from '$lib/capacity.svelte';
  import { clock } from '$lib/clock.svelte';
  import { bytes, duration, relative, trafficTotal } from '$lib/format';
  import { canPromote, canStop, outcome, profileLabel } from '$lib/instances/actions';
  import LaunchDialog from '$lib/instances/LaunchDialog.svelte';
  import PromoteDialog from '$lib/instances/PromoteDialog.svelte';
  import StopDialog from '$lib/instances/StopDialog.svelte';
  import { byNumber, byText, matchesText, sortRows, takeParam, then, urlState } from '$lib/list.svelte';
  import AttachDialog from '$lib/runs/AttachDialog.svelte';
  import { atLeastZero, templateLabel } from '$lib/runs/runs';
  import { ACTIVE_STATES, stateLabel } from '$lib/state';
  import Badge from '$lib/ui/Badge.svelte';
  import Button from '$lib/ui/Button.svelte';
  import FilterBar from '$lib/ui/FilterBar.svelte';
  import Menu, { type MenuItem } from '$lib/ui/Menu.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import Select from '$lib/ui/Select.svelte';
  import StateBadge from '$lib/ui/StateBadge.svelte';
  import Table from '$lib/ui/Table.svelte';
  import { confirm } from '$lib/ui/confirm.svelte';
  import { toast } from '$lib/ui/toast.svelte';

  type Instance = components['schemas']['Instance'];
  type QueueEntry = components['schemas']['QueueEntry'];
  type View = 'running' | 'waiting' | 'attached';

  const IDLE_STATES = ['running', 'idle', 'reaping'];
  // The default order: what needs a look first, then what is working, then what is winding down.
  const STATE_RANK = ['crashed', 'killed', 'starting', 'attaching', 'running', 'attached', 'idle', 'reaping', 'stopping'];
  const VIEWS: { id: View; label: string }[] = [
    { id: 'running', label: 'Running' },
    { id: 'waiting', label: 'Waiting' },
    { id: 'attached', label: 'Attached' },
  ];

  const view = urlState({ q: '', state: '', sort: 'state', wsort: 'position' });
  const current = $derived((VIEWS.find((v) => v.id === page.url.searchParams.get('view')) ?? VIEWS[0]).id);

  let launching = $state(false);
  let attaching = $state(false);
  let promoteId = $state<string | null>(null);
  let promoting = $state(false);
  let stopTarget = $state<Instance | null>(null);
  let stopping = $state(false);

  const list = liveQuery(() => allInstances({ state: ACTIVE_STATES.join(',') }), {
    kinds: ['instance.*', 'tab.opened', 'tab.closed', 'lease.*'],
    refreshMs: 15_000,
  });

  const hosts = liveQuery(async () => (await unwrap(api.GET('/v1/hosts'))).hosts, { kinds: ['instance.state_changed'] });
  const hostNames = $derived(new Map((hosts.data ?? []).map((h) => [h.id, h.name] as const)));
  const hostLabel = (item: Instance) => (item.host_id ? (hostNames.get(item.host_id) ?? 'Unknown host') : 'This machine');

  const leases = liveQuery(allLeases, { kinds: ['lease.*'] });
  const holders = $derived.by(() => {
    const byInstance = new Map<string, Set<string>>();
    for (const lease of leases.data ?? []) {
      if (lease.released_at != null) continue;
      const label = lease.client_id === session.clientId ? 'You' : lease.client_label;
      byInstance.set(lease.instance_id, (byInstance.get(lease.instance_id) ?? new Set()).add(label));
    }

    return byInstance;
  });
  const clients = (item: Instance) => [...(holders.get(item.id) ?? [])].join(', ') || 'None';
  const idleFor = (item: Instance) => (IDLE_STATES.includes(item.state) && item.last_activity_at ? atLeastZero(clock.now - item.last_activity_at) : null);
  const needsYou = (item: Instance) => attention.needsYou.some((n) => n.instanceId === item.id);
  const rank = (item: Instance) => {
    const found = STATE_RANK.indexOf(item.state);
    return found === -1 ? STATE_RANK.length : found;
  };
  const endpoint = (item: Instance) => {
    try {
      return item.cdp_url ? new URL(item.cdp_url).host : 'Live browser';
    } catch {
      return item.cdp_url ?? 'Live browser';
    }
  };

  const compares = {
    profile: then(
      byNumber((i: Instance) => (needsYou(i) ? 0 : 1)),
      byText(profileLabel),
    ),
    browser: byText(endpoint),
    template: byText((i: Instance) => templateLabel(i.template_name)),
    build: byText((i: Instance) => (i.build ? buildLabel(i.build) : null)),
    host: byText(hostLabel),
    tabs: byNumber((i: Instance) => i.tab_count),
    clients: byText((i: Instance) => [...(holders.get(i.id) ?? [])].join(', ')),
    idle: byNumber(idleFor),
    memory: byNumber((i: Instance) => i.rss_bytes),
    traffic: byNumber((i: Instance) => (i.traffic ? trafficTotal(i.traffic) : null)),
    connected: byNumber((i: Instance) => i.started_at),
    state: then(
      byNumber((i: Instance) => (needsYou(i) ? 0 : 1)),
      byNumber(rank),
      byNumber((i: Instance) => -(i.started_at ?? i.queued_at)),
    ),
  };

  const running = $derived((list.data ?? []).filter((i) => i.kind !== 'live' && i.state !== 'queued'));
  const attached = $derived((list.data ?? []).filter((i) => i.kind === 'live'));
  const shownSet = $derived(current === 'attached' ? attached : running);

  const stateOptions = $derived([
    { value: '', label: 'Any state' },
    ...[...new Set(shownSet.map((i) => i.state))].toSorted().map((state) => ({ value: state, label: stateLabel(state) })),
  ]);
  const filtering = $derived(view.q.trim() !== '' || view.state !== '');
  const rows = $derived(
    list.data &&
      sortRows(
        shownSet.filter(
          (i) =>
            matchesText(view.q, profileLabel(i), endpoint(i), i.template_name, i.build ? buildLabel(i.build) : null, hostLabel(i), clients(i)) &&
            (!view.state || i.state === view.state),
        ),
        view.sort,
        compares,
      ),
  );

  const instanceById = $derived(new Map((list.data ?? []).map((i) => [i.id, i] as const)));
  const queueCompares = {
    position: byNumber((e: QueueEntry) => e.queue_pos),
    profile: byText((e: QueueEntry) => e.profile_name),
    priority: byNumber((e: QueueEntry) => e.priority),
    waited: byNumber((e: QueueEntry) => -e.queued_at),
  };
  const queue = $derived(capacity.queue && sortRows(capacity.queue, view.wsort, queueCompares));

  const tabs = $derived(
    VIEWS.map((v) => {
      const url = new URL(page.url);
      if (v.id === 'running') url.searchParams.delete('view');
      else url.searchParams.set('view', v.id);
      const count = v.id === 'running' ? running.length : v.id === 'attached' ? attached.length : capacity.queue?.length;
      return { label: v.label, href: url.pathname + url.search, current: v.id === current, count: list.data || v.id === 'waiting' ? count : undefined };
    }),
  );

  const runningColumns = [
    { key: 'profile', label: 'Profile', width: '20%', sortable: true },
    { key: 'template', label: 'Template', width: '13%', sortable: true, priority: 3 as const },
    { key: 'build', label: 'Browser version', width: '16%', sortable: true, priority: 2 as const },
    { key: 'host', label: 'Host', width: '11%', sortable: true, priority: 3 as const },
    { key: 'tabs', label: 'Tabs', align: 'right' as const, width: '64px', sortable: true, descFirst: true },
    { key: 'clients', label: 'Clients', width: '12%', sortable: true, priority: 2 as const },
    { key: 'idle', label: 'Idle for', width: '88px', sortable: true, descFirst: true, priority: 2 as const },
    { key: 'memory', label: 'RAM', align: 'right' as const, width: '84px', sortable: true, descFirst: true, priority: 2 as const },
    { key: 'traffic', label: 'Traffic', align: 'right' as const, width: '88px', sortable: true, descFirst: true, priority: 3 as const },
    { key: 'state', label: 'State', width: '128px', sortable: true },
    { key: 'actions', label: 'Actions', srOnly: true },
  ];
  const attachedColumns = [
    { key: 'browser', label: 'Browser', width: '24%', sortable: true },
    { key: 'build', label: 'Version', width: '18%', sortable: true, priority: 2 as const },
    { key: 'tabs', label: 'Tabs', align: 'right' as const, width: '64px', sortable: true, descFirst: true },
    { key: 'clients', label: 'Clients', width: '18%', sortable: true, priority: 2 as const },
    { key: 'connected', label: 'Connected', width: '120px', sortable: true, descFirst: true, priority: 2 as const },
    { key: 'state', label: 'State', width: '128px', sortable: true },
    { key: 'actions', label: 'Actions', srOnly: true },
  ];
  const queueColumns = [
    { key: 'profile', label: 'Profile', sortable: true },
    { key: 'position', label: 'Position', width: '96px', align: 'right' as const, sortable: true },
    { key: 'priority', label: 'Priority', width: '96px', align: 'right' as const, sortable: true, descFirst: true },
    { key: 'waited', label: 'Waiting for', width: '120px', sortable: true, descFirst: true },
    { key: 'reason', label: 'Reason', width: '28%', priority: 2 as const },
    { key: 'actions', label: 'Actions', srOnly: true },
  ];

  function clearFilters() {
    view.q = '';
    view.state = '';
  }

  onMount(() => {
    if (takeParam('launch')) launching = true;
  });

  async function detach(item: Instance) {
    const ok = await confirm({
      title: 'Detach from this browser?',
      description: 'brr stops watching it. The browser keeps running.',
      confirmLabel: 'Detach',
    });
    if (!ok) return;

    try {
      await unwrap(api.POST('/v1/instances/{instance_id}/detach', { params: { path: { instance_id: item.id } }, body: {} }));
      toast.success('Detached');
      list.reload();
    } catch (e) {
      toast.apiError(e, "Couldn't detach from the browser");
    }
  }

  const actions = (item: Instance): MenuItem[] => [
    { label: 'Open', onselect: () => goto('/browsers/' + item.id) },
    ...(canStop(item) ? [{ label: item.state === 'queued' ? 'Cancel launch…' : 'Stop…', onselect: () => ((stopTarget = item), (stopping = true)) }] : []),
    ...(canPromote(item) ? [{ label: "Keep this run's data…", onselect: () => ((promoteId = item.id), (promoting = true)) }] : []),
    ...(item.kind === 'live' ? [{ label: 'Detach…', onselect: () => detach(item) }] : []),
  ];
</script>

<PageHeader title="Browsers" description="Browsers brr runs, launches waiting for room, and browsers you attached." {tabs}>
  {#snippet actions()}
    <Button icon="link" onclick={() => (attaching = true)}>Attach</Button>
    <Button variant="primary" icon="play" onclick={() => (launching = true)}>Launch</Button>
  {/snippet}
</PageHeader>

<LaunchDialog bind:open={launching} />
<AttachDialog bind:open={attaching} />
{#if promoteId}<PromoteDialog bind:open={promoting} instanceId={promoteId} onpromoted={() => list.reload()} />{/if}
{#if stopTarget}<StopDialog bind:open={stopping} instance={stopTarget} onpromoted={() => list.reload()} />{/if}

{#snippet clearAction()}
  <Button onclick={clearFilters}>Clear filters</Button>
{/snippet}

{#snippet stateCell(item: Instance)}
  {@const failed = outcome(item)}
  {#if failed}<Badge dot tone={failed.tone}>{failed.label}</Badge>{:else}<StateBadge kind="instance" state={item.state} label={item.kind === 'live' && item.state === 'attached' ? 'Connected' : undefined} />{/if}
{/snippet}

{#if current === 'waiting'}
  <Table
    caption="Launches waiting to start"
    columns={queueColumns}
    rows={queue}
    bind:sort={view.wsort}
    key={(e: QueueEntry) => e.instance_id}
    loading={capacity.loading}
    error={capacity.error}
    onretry={() => capacity.reload()}
    empty={{ title: 'Nothing is waiting. Launches wait here when brr is at its limits.', compact: true }}
  >
    {#snippet row(entry: QueueEntry)}
      {@const item = instanceById.get(entry.instance_id)}
      <td class="link-cell"><a class="truncate" href="/browsers/{entry.instance_id}" title={entry.profile_name}>{entry.profile_name}</a></td>
      <td class="num right">{entry.queue_pos}</td>
      <td class="num right">{entry.priority}</td>
      <td class="num">{duration(atLeastZero(clock.now - entry.queued_at))}</td>
      <td class="truncate" title={entry.reason}>{entry.reason}</td>
      <td class="menu">{#if item}<Menu label="Actions for {entry.profile_name}" items={actions(item)} />{/if}</td>
    {/snippet}
  </Table>
{:else}
  {#if shownSet.length}
    <FilterBar
      label="Filter browsers"
      placeholder={current === 'attached' ? 'Filter by address, version or client' : 'Filter by profile, version or client'}
      bind:query={view.q}
      filtered={filtering}
      onclear={clearFilters}
      shown={rows?.length ?? 0}
      total={shownSet.length}
      noun="browser"
    >
      <Select label="State" hideLabel bind:value={view.state} options={stateOptions} />
    </FilterBar>
  {/if}

  {#if current === 'attached'}
    <Table
      caption="Attached browsers"
      columns={attachedColumns}
      {rows}
      bind:sort={view.sort}
      key={(row: Instance) => row.id}
      loading={list.loading}
      error={list.error}
      onretry={() => list.reload()}
      empty={filtering
        ? { title: 'No attached browsers match these filters.', action: clearAction }
        : { title: 'No attached browsers. Use Attach to connect a browser you already run.', compact: true }}
    >
      {#snippet row(item: Instance)}
        <td class="link-cell"><a class="truncate" href="/browsers/{item.id}" title={item.cdp_url ?? undefined}>{endpoint(item)}</a></td>
        <td class="truncate">{item.build ? buildLabel(item.build) : 'Unknown'}</td>
        <td class="num right">{item.tab_count}</td>
        <td class="truncate" title={clients(item)}>{clients(item)}</td>
        <td>{item.started_at ? relative(item.started_at, clock.now) : 'Not yet'}</td>
        <td>{@render stateCell(item)}</td>
        <td class="menu"><Menu label="Actions for {endpoint(item)}" items={actions(item)} /></td>
      {/snippet}
    </Table>
  {:else}
    <Table
      caption="Running browsers"
      columns={runningColumns}
      {rows}
      bind:sort={view.sort}
      key={(row: Instance) => row.id}
      loading={list.loading}
      error={list.error}
      onretry={() => list.reload()}
      empty={filtering
        ? { title: 'No browsers match these filters.', action: clearAction }
        : { title: 'No browsers are running. Use Launch to start one.', compact: true }}
    >
      {#snippet row(item: Instance)}
        {@const idle = idleFor(item)}
        <td class="link-cell">
          <span class="profile">
            <a class="truncate" href="/browsers/{item.id}" title={profileLabel(item)}>{profileLabel(item)}</a>
            {#if needsYou(item)}<Badge tone="warning">Needs you</Badge>{/if}
            {#if item.promote_to_name}<Badge tone="accent">Kept as {item.promote_to_name}</Badge>{/if}
          </span>
        </td>
        <td class="truncate" title={templateLabel(item.template_name)}>{templateLabel(item.template_name)}</td>
        <td class="truncate" title={item.build ? buildLabel(item.build) : undefined}>{item.build ? buildLabel(item.build) : 'Unknown'}</td>
        <td class="truncate" title={hostLabel(item)}>{hostLabel(item)}</td>
        <td class="num right">{item.tab_count}</td>
        <td class="truncate" title={clients(item)}>{clients(item)}</td>
        <td class="num">{idle === null ? 'None' : duration(idle)}</td>
        <td class="num right">{bytes(item.rss_bytes)}</td>
        <td class="num right" title={item.traffic ? undefined : 'Not measured'}>{item.traffic ? bytes(trafficTotal(item.traffic)) : 'None'}</td>
        <td>{@render stateCell(item)}</td>
        <td class="menu"><Menu label="Actions for {profileLabel(item)}" items={actions(item)} /></td>
      {/snippet}
    </Table>
  {/if}
{/if}

<style>
  .profile {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .profile :global(.badge) {
    flex-shrink: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .profile a {
    flex-shrink: 0;
    max-width: 70%;
  }

  /* The whole row opens the browser: the primary link stretches over the row, and the menu stays above it. */
  :global(tr:has(> td.link-cell)) {
    position: relative;
    cursor: pointer;
  }

  .link-cell a {
    display: block;
    color: var(--text);
    font-weight: 500;
  }

  .profile a {
    display: inline;
  }

  .link-cell a::after {
    content: '';
    position: absolute;
    inset: 0;
  }

  .link-cell a:hover {
    color: var(--brand);
  }

  .menu {
    position: relative;
    z-index: 1;
  }
</style>
