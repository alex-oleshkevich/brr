<script lang="ts">
  import { api, unwrap } from '$lib/api/client';
  import { liveQuery } from '$lib/api/live.svelte';
  import type { components } from '$lib/api/schema';
  import { capacity } from '$lib/capacity.svelte';
  import { clock } from '$lib/clock.svelte';
  import { absolute, count, relative, shortId } from '$lib/format';
  import { urlState } from '$lib/list.svelte';
  import Badge from '$lib/ui/Badge.svelte';
  import Button from '$lib/ui/Button.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Table from '$lib/ui/Table.svelte';
  import { confirm } from '$lib/ui/confirm.svelte';
  import { toast } from '$lib/ui/toast.svelte';

  type Client = components['schemas']['ClientView'];
  type Lease = components['schemas']['Lease'];
  type Grant = components['schemas']['OauthGrant'];
  type ClientKind = components['schemas']['ClientKind'];

  const KIND_LABELS: Record<ClientKind, string> = { mcp: 'MCP', cli: 'CLI', rest: 'REST', ui: 'Web UI', connect: 'Connect' };

  const view = urlState({ client: '' });

  const clients = liveQuery(async () => (await unwrap(api.GET('/v1/clients'))).clients, { kinds: ['client.*', 'lease.*'] });
  const grants = liveQuery(async () => (await unwrap(api.GET('/v1/oauth/grants'))).grants, { kinds: [] });
  const info = liveQuery(() => unwrap(api.GET('/v1/system/info')), { kinds: ['settings.changed'] });

  // The Web UI's own sessions are you, not agents.
  const agents = $derived(clients.data?.filter((c) => c.kind !== 'ui'));
  const leases = $derived(capacity.usage?.leases.filter((l) => !view.client || l.client_id === view.client));
  const clientName = (c: Client) => c.label || shortId(c.id);
  const browserName = (lease: Lease) => capacity.usage?.instances.find((i) => i.id === lease.instance_id)?.profile_name ?? shortId(lease.instance_id);
  const clientOptions = $derived([
    { value: '', label: 'Every client' },
    ...(clients.data ?? []).map((c) => ({ value: c.id, label: c.kind === 'ui' ? 'Web UI' : clientName(c) })),
  ]);

  async function disconnect(client: Client) {
    const ok = await confirm({
      title: `Disconnect ${clientName(client)}?`,
      description: 'Every hold it has on a browser is released, and it must connect again to continue.',
      confirmLabel: 'Disconnect',
      tone: 'danger',
    });
    if (!ok) return;

    try {
      await unwrap(api.DELETE('/v1/clients/{client_id}', { params: { path: { client_id: client.id } } }));
      toast.success(`Disconnected ${clientName(client)}`);
      clients.reload();
    } catch (e) {
      toast.apiError(e, "Couldn't disconnect the client");
    }
  }

  async function revoke(grant?: Grant) {
    const ok = await confirm({
      title: grant ? `Revoke ${grant.client_name}?` : 'Revoke every signed-in agent?',
      description: grant ? 'It must sign in again to keep using brr.' : 'Every agent signed in with OAuth must sign in again.',
      confirmLabel: grant ? 'Revoke' : 'Revoke all',
      tone: 'danger',
    });
    if (!ok) return;

    try {
      await unwrap(api.DELETE('/v1/oauth/grants/{id}', { params: { path: { id: grant?.id ?? 'all' } } }));
      toast.success(grant ? `Revoked ${grant.client_name}` : 'Revoked every signed-in agent');
      grants.reload();
    } catch (e) {
      toast.apiError(e, "Couldn't revoke access");
    }
  }

  const clientColumns = [
    { key: 'name', label: 'Client' },
    { key: 'kind', label: 'Kind', width: '96px', priority: 2 as const },
    { key: 'since', label: 'Connected', width: '140px' },
    { key: 'holds', label: 'Holds', width: '96px', align: 'right' as const },
    { key: 'actions', label: 'Actions', width: '128px', srOnly: true, keepWidth: true },
  ];
  const leaseColumns = [
    { key: 'client', label: 'Client' },
    { key: 'browser', label: 'Browser', width: '28%' },
    { key: 'access', label: 'Access', width: '112px', priority: 2 as const },
    { key: 'since', label: 'Since', width: '140px', priority: 2 as const },
  ];
  const grantColumns = [
    { key: 'name', label: 'Agent' },
    { key: 'host', label: 'Returns to', width: '24%', priority: 2 as const },
    { key: 'signed', label: 'Signed in', width: '18%', priority: 3 as const },
    { key: 'used', label: 'Last used', width: '16%' },
    { key: 'actions', label: 'Actions', width: '104px', srOnly: true, keepWidth: true },
  ];
</script>

<PageHeader title="Clients & access" description="Who is connected, what they hold, and which agents may sign in." />

{#snippet clearClient()}
  <Button onclick={() => (view.client = '')}>Show every client</Button>
{/snippet}

<div class="stack">
  <section aria-labelledby="clients-title">
    <h2 id="clients-title">Connected clients</h2>
    <Table
      caption="Connected clients"
      columns={clientColumns}
      rows={agents}
      key={(c: Client) => c.id}
      loading={clients.loading && !clients.data}
      error={clients.data ? null : clients.error}
      onretry={() => clients.reload()}
      empty={{ title: 'No agents connected', description: 'An agent shows here while it is connected over MCP, REST or the CLI.' }}
    >
      {#snippet row(client: Client)}
        <td class="truncate" title={client.label || client.id}>{clientName(client)}</td>
        <td><Badge>{KIND_LABELS[client.kind]}</Badge></td>
        <td title={absolute(client.created_at)}>{relative(client.created_at, clock.now)}</td>
        <td class="num right">
          {#if client.lease_count > 0}
            <button type="button" class="link" onclick={() => (view.client = client.id)} aria-label="Show the {count(client.lease_count)} holds of {clientName(client)}">{count(client.lease_count)}</button>
          {:else}
            0
          {/if}
        </td>
        <td class="actions"><Button size="sm" variant="secondary" onclick={() => disconnect(client)}>Disconnect</Button></td>
      {/snippet}
    </Table>
  </section>

  <section aria-labelledby="leases-title">
    <div class="head">
      <h2 id="leases-title">Holds on browsers</h2>
      <div class="filter"><Select label="Client" hideLabel bind:value={view.client} options={clientOptions} /></div>
    </div>
    <p class="note">An agent holds a browser or a tab while it works, so others wait. Disconnecting a client releases every hold it has.</p>
    <Table
      caption="Holds on browsers"
      columns={leaseColumns}
      rows={leases}
      key={(l: Lease) => l.id}
      loading={capacity.loading && !capacity.usage}
      error={capacity.usage ? null : capacity.error}
      onretry={() => capacity.reload()}
      empty={view.client ? { title: 'This client holds nothing', action: clearClient } : { title: 'No client holds a browser right now' }}
    >
      {#snippet row(lease: Lease)}
        <td>
          <span class="client">
            <span class="truncate" title={lease.client_label}>{lease.client_label || shortId(lease.client_id)}</span>
            <Badge>{KIND_LABELS[lease.client_kind]}</Badge>
          </span>
        </td>
        <td class="truncate"><a href="/browsers/{lease.instance_id}">{browserName(lease)}</a>{lease.tab_id ? ' · one tab' : ''}</td>
        <td>{lease.exclusive ? 'Exclusive' : 'Shared'}</td>
        <td title={absolute(lease.acquired_at)}>{relative(lease.acquired_at, clock.now)}</td>
      {/snippet}
    </Table>
  </section>

  <section aria-labelledby="grants-title">
    <div class="head">
      <h2 id="grants-title">Signed-in agents</h2>
      {#if grants.data?.length}<Button variant="secondary" size="sm" onclick={() => revoke()}>Revoke all</Button>{/if}
    </div>
    {#if info.data && !info.data.auth.oauth && !grants.data?.length}
      <EmptyState
        compact
        title="OAuth sign-in is off."
        description={info.data.auth.enabled ? 'Set a public URL in Settings to let agents sign in through a consent page.' : 'brr is open: agents connect without signing in.'}
      />
    {:else}
      <Table
        caption="Signed-in agents"
        columns={grantColumns}
        rows={grants.data}
        key={(g: Grant) => g.id}
        loading={grants.loading && !grants.data}
        error={grants.data ? null : grants.error}
        onretry={() => grants.reload()}
        empty={{ title: 'No agent has signed in with OAuth', description: 'Agents that sign in through the consent page appear here until you revoke them.' }}
      >
        {#snippet row(grant: Grant)}
          <td class="truncate" title={grant.client_name}>{grant.client_name}</td>
          <td class="truncate" title={grant.redirect_host}>{grant.redirect_host}</td>
          <td title={absolute(grant.created_at)}>{relative(grant.created_at, clock.now)}</td>
          <td>{grant.last_used_at == null ? 'Never' : relative(grant.last_used_at, clock.now)}</td>
          <td class="actions"><Button size="sm" onclick={() => revoke(grant)}>Revoke</Button></td>
        {/snippet}
      </Table>
    {/if}
  </section>
</div>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  section {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .filter {
    width: min(240px, 100%);
  }

  h2 {
    font-size: var(--text-lg-size);
    line-height: var(--text-lg-line);
  }

  .note {
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  .client {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .actions {
    text-align: right;
  }

  .link {
    padding: 0;
    background: none;
    border: 0;
    color: var(--brand);
    font: inherit;
    text-decoration: underline;
    text-underline-offset: 2px;
    cursor: pointer;
  }
</style>
