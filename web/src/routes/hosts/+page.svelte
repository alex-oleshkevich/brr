<script lang="ts">
  import { onMount } from 'svelte';
  import { api, unwrap } from '$lib/api/client';
  import { liveQuery } from '$lib/api/live.svelte';
  import type { components } from '$lib/api/schema';
  import { clock } from '$lib/clock.svelte';
  import { bytes, relative } from '$lib/format';
  import HostSheet from '$lib/hosts/HostSheet.svelte';
  import { byNumber, byText, sortRows, takeParam, then, urlState } from '$lib/list.svelte';
  import { settingsHref } from '$lib/settings/sections';
  import type { Tone } from '$lib/state';
  import Button from '$lib/ui/Button.svelte';
  import Menu from '$lib/ui/Menu.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import StatusDot from '$lib/ui/StatusDot.svelte';
  import Table from '$lib/ui/Table.svelte';
  import { confirm } from '$lib/ui/confirm.svelte';
  import { toast } from '$lib/ui/toast.svelte';

  type Host = components['schemas']['Host'];

  const MB = 1024 * 1024;

  const view = urlState({ sort: 'status' });
  const hostList = liveQuery(async () => (await unwrap(api.GET('/v1/hosts'))).hosts, { kinds: ['instance.state_changed', 'host.*'] });

  let hosts = $state<Host[]>([]);
  let checking = $state(new Set<string>());
  let sheetOpen = $state(false);
  let editing = $state<Host | undefined>();

  $effect(() => {
    hosts = hostList.data ?? [];
  });

  onMount(() => {
    if (takeParam('add')) openSheet();
  });

  const mark = (id: string, on: boolean) => {
    const next = new Set(checking);
    if (on) next.add(id);
    else next.delete(id);
    checking = next;
  };

  const replace = (updated: Host) => {
    hosts = hosts.map((h) => (h.id === updated.id ? updated : h));
  };

  // Problems sort first, so the default order puts what needs a look at the top.
  function status(host: Host): { tone: Tone; label: string; rank: number } {
    if (checking.has(host.id)) return { tone: 'neutral', label: 'Checking…', rank: 3 };
    if (!host.enabled) return { tone: 'neutral', label: 'Disabled', rank: 4 };
    if (!host.status.checked_at) return { tone: 'neutral', label: 'Not checked', rank: 3 };
    if (!host.status.reachable) return { tone: 'danger', label: 'Unreachable', rank: 0 };
    if (host.status.image_present === false) return { tone: 'warning', label: 'Image missing', rank: 1 };
    if (host.status.error) return { tone: 'warning', label: 'Reachable', rank: 2 };
    return { tone: 'success', label: 'Ready', rank: 5 };
  }

  function memory(host: Host) {
    const { mem_total_mb: total, mem_available_mb: available } = host.status;
    if (total == null || available == null) return '—';
    return `${bytes((total - available) * MB)} of ${bytes(total * MB)}`;
  }

  const image = (host: Host) => (host.status.image_present == null ? '—' : host.status.image_present ? 'Present' : 'Missing');

  const compares = {
    name: byText((h: Host) => h.name),
    status: then(
      byNumber((h: Host) => status(h).rank),
      byText((h: Host) => h.name),
    ),
    browsers: byNumber((h: Host) => h.status.running),
  };
  const rows = $derived(hostList.data && sortRows(hosts, view.sort, compares));

  function openSheet(host?: Host) {
    editing = host;
    sheetOpen = true;
  }

  function saved(host: Host) {
    if (hosts.some((h) => h.id === host.id)) replace(host);
    else hostList.reload();
  }

  async function check(host: Host) {
    mark(host.id, true);
    try {
      replace(await unwrap(api.POST('/v1/hosts/{host}/check', { params: { path: { host: host.id } }, body: {} })));
    } catch (e) {
      toast.apiError(e, "Couldn't check the host");
    } finally {
      mark(host.id, false);
    }
  }

  async function remove(host: Host) {
    sheetOpen = false;
    const ok = await confirm({
      title: `Delete host ${host.name}?`,
      description: "brr stops placing browsers on it. Nothing on the machine is changed. This can't be undone.",
      confirmLabel: 'Delete host',
      tone: 'danger',
    });
    if (!ok) return;

    try {
      await unwrap(api.DELETE('/v1/hosts/{host}', { params: { path: { host: host.id } } }));
      toast.success('Host deleted');
      hostList.reload();
    } catch (e) {
      toast.apiError(e, "Couldn't delete the host");
    }
  }

  const columns = [
    { key: 'name', label: 'Name', width: '18%', sortable: true },
    { key: 'status', label: 'Status', sortable: true },
    { key: 'url', label: 'SSH URL', width: '22%', priority: 2 as const },
    { key: 'memory', label: 'Memory used', width: '15%', align: 'right' as const, priority: 3 as const },
    { key: 'browsers', label: 'Browsers', width: '10%', align: 'right' as const, sortable: true, descFirst: true },
    { key: 'image', label: 'Image', width: '9%', priority: 3 as const },
    { key: 'actions', label: 'Actions', width: '148px', srOnly: true, keepWidth: true },
  ];
</script>

<PageHeader title="Hosts" description="Other machines brr reaches over SSH to run more browsers in Docker.">
  {#snippet actions()}
    <Button variant="primary" icon="plus" onclick={() => openSheet()}>Add host</Button>
  {/snippet}
</PageHeader>

{#snippet addAction()}
  <Button variant="primary" icon="plus" onclick={() => openSheet()}>Add host</Button>
{/snippet}

<Table
  caption="Hosts"
  {columns}
  {rows}
  bind:sort={view.sort}
  key={(row: Host) => row.id}
  loading={hostList.loading && !hostList.data}
  error={hostList.data ? null : hostList.error}
  onretry={() => hostList.reload()}
  empty={{ title: 'No hosts yet', description: 'Add a machine brr reaches over SSH to run more browsers than this one can hold.', action: addAction }}
>
  {#snippet row(host: Host)}
    {@const shown = status(host)}
    {@const detail = checking.has(host.id) ? null : (host.status.error ?? (host.status.checked_at ? `Checked ${relative(host.status.checked_at, clock.now)}` : null))}
    <td class="link-cell"><button type="button" class="open truncate" title={host.name} onclick={() => openSheet(host)}>{host.name}</button></td>
    <td>
      <span class="lines">
        <StatusDot tone={shown.tone} label={shown.label} pulse={checking.has(host.id)} />
        {#if detail}<span class="sub truncate" title={detail}>{detail}</span>{/if}
      </span>
    </td>
    <td class="truncate mono" title={host.docker_url}>{host.docker_url}</td>
    <td class="num right">{memory(host)}</td>
    <td class="num right">{host.status.running} of {host.max_instances}</td>
    <td>{image(host)}</td>
    <td class="above">
      <span class="actions">
        <Button size="sm" loading={checking.has(host.id)} onclick={() => check(host)}>Check now</Button>
        <Menu
          label="Actions for {host.name}"
          items={[
            { label: 'Edit…', onselect: () => openSheet(host) },
            { label: 'Delete…', tone: 'danger', onselect: () => remove(host) },
          ]}
        />
      </span>
    </td>
  {/snippet}
</Table>

<p class="note">Browsers go to a host only when the sandbox is Docker. <a href={settingsHref('sandbox', 'sandbox.mode')}>Change in Settings</a></p>

<HostSheet bind:open={sheetOpen} host={editing && (hosts.find((h) => h.id === editing?.id) ?? editing)} onsaved={saved} ondelete={remove} />

<style>
  /* The name opens the sheet from anywhere on the row; the actions sit above it. */
  :global(tr:has(> td.link-cell)) {
    position: relative;
    cursor: pointer;
  }

  .open {
    display: block;
    max-width: 100%;
    padding: 0;
    background: none;
    border: 0;
    color: var(--text);
    font: inherit;
    font-weight: 500;
    text-align: left;
    cursor: pointer;
  }

  .open::after {
    content: '';
    position: absolute;
    inset: 0;
  }

  .open:hover {
    color: var(--brand);
  }

  .open:focus-visible {
    outline: none;
  }

  .open:focus-visible::after {
    outline: 2px solid var(--ring);
    outline-offset: -2px;
  }

  .above {
    position: relative;
    z-index: 1;
  }

  .lines {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .sub {
    display: block;
    max-width: 100%;
    color: var(--text-muted);
    font-size: var(--text-xs-size);
    line-height: var(--text-xs-line);
  }

  .actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-2);
  }

  .note {
    margin-top: var(--space-4);
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  .note a {
    color: var(--text);
    text-decoration: underline;
    text-underline-offset: 2px;
  }
</style>
