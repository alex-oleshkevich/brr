<script lang="ts">
  import { api, unwrap } from '$lib/api/client';
  import { liveQuery } from '$lib/api/live.svelte';
  import { session } from '$lib/api/session';
  import type { components } from '$lib/api/schema';
  import { clock } from '$lib/clock.svelte';
  import { absolute, relative } from '$lib/format';
  import Badge from '$lib/ui/Badge.svelte';
  import Menu from '$lib/ui/Menu.svelte';
  import Table from '$lib/ui/Table.svelte';
  import { confirm } from '$lib/ui/confirm.svelte';
  import { toast } from '$lib/ui/toast.svelte';

  type Lease = components['schemas']['Lease'];
  type Tab = components['schemas']['Tab'];
  type ClientKind = components['schemas']['ClientKind'];

  const KIND_LABELS: Record<ClientKind, string> = { mcp: 'MCP', cli: 'CLI', rest: 'REST', ui: 'Web UI', connect: 'Connect' };
  const PAGE = 1000;

  let { instanceId, tabs }: { instanceId: string; tabs: Tab[] | undefined } = $props();

  const leases = liveQuery(
    async () => (await unwrap(api.GET('/v1/leases', { params: { query: { instance_id: instanceId, limit: PAGE } } }))).leases,
    { kinds: ['lease.*', 'client.*'] },
  );

  const columns = [
    { key: 'client', label: 'Client' },
    { key: 'tab', label: 'Tab', width: '32%' },
    { key: 'mode', label: 'Access', width: '112px', priority: 2 as const },
    { key: 'since', label: 'Since', width: '120px' },
    { key: 'actions', label: 'Actions', srOnly: true },
  ];

  const tabTitle = (lease: Lease) => {
    if (!lease.tab_id) return 'Whole browser';
    const tab = tabs?.find((t) => t.id === lease.tab_id);
    return tab ? tab.title || tab.url || 'Untitled' : 'Closed tab';
  };
  const yours = (lease: Lease) => lease.client_id === session.clientId;
  const clientName = (lease: Lease) => (yours(lease) ? 'You' : lease.client_label);

  // The daemon lets only the holder release a lease; another client's hold ends when that client is disconnected.
  async function release(lease: Lease) {
    const ok = await confirm({
      title: 'Release your hold?',
      description: 'Agents can use this browser or tab again.',
      confirmLabel: 'Release',
    });
    if (!ok) return;

    try {
      await unwrap(api.DELETE('/v1/leases/{lease_id}', { params: { path: { lease_id: lease.id } } }));
      toast.success('Released');
      leases.reload();
    } catch (e) {
      toast.apiError(e, "Couldn't release the hold");
    }
  }

  async function end(lease: Lease) {
    const ok = await confirm({
      title: `Disconnect ${lease.client_label}?`,
      description: 'Every hold it has on any browser is released, and it must connect again to continue.',
      confirmLabel: 'Disconnect',
      tone: 'danger',
    });
    if (!ok) return;

    try {
      await unwrap(api.DELETE('/v1/clients/{client_id}', { params: { path: { client_id: lease.client_id } } }));
      toast.success(`Disconnected ${lease.client_label}`);
      leases.reload();
    } catch (e) {
      toast.apiError(e, "Couldn't disconnect the client");
    }
  }
</script>

<Table
  caption="Leases and clients"
  {columns}
  rows={leases.data}
  key={(lease: Lease) => lease.id}
  loading={leases.loading}
  error={leases.error}
  onretry={() => leases.reload()}
  empty={{ title: 'No client holds this browser. Agents take a hold while they work in it.', compact: true }}
>
  {#snippet row(lease: Lease)}
    <td>
      <span class="client">
        <span class="truncate" title={lease.client_label}>{clientName(lease)}</span>
        <Badge>{KIND_LABELS[lease.client_kind]}</Badge>
      </span>
    </td>
    <td class="truncate" title={tabTitle(lease)}>{tabTitle(lease)}</td>
    <td>{lease.exclusive ? 'Exclusive' : 'Shared'}</td>
    <td title={absolute(lease.acquired_at)}>{relative(lease.acquired_at, clock.now)}</td>
    <td>
      <Menu
        label="Actions for {clientName(lease)}"
        items={yours(lease)
          ? [{ label: 'Release…', onselect: () => release(lease) }]
          : [{ label: `Disconnect ${lease.client_label}…`, tone: 'danger' as const, onselect: () => end(lease) }]}
      />
    </td>
  {/snippet}
</Table>

<style>
  .client {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }
</style>
