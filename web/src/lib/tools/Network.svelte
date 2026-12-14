<script lang="ts">
  import { api, unwrap, type ApiError } from '$lib/api/client';
  import { liveQuery } from '$lib/api/live.svelte';
  import { refOf } from '$lib/events/data';
  import type { components } from '$lib/api/schema';
  import { bytes, clip } from '$lib/format';
  import { matchesText } from '$lib/list.svelte';
  import Badge from '$lib/ui/Badge.svelte';
  import Button from '$lib/ui/Button.svelte';
  import FilterBar from '$lib/ui/FilterBar.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Table from '$lib/ui/Table.svelte';
  import Delivery from './Delivery.svelte';
  import { MAX_CELL, asApiError, tabPath, type Delivery as Delivered, type Tab } from './tab';

  type Entry = components['schemas']['NetworkEntry'];

  // The daemon keeps at most tab.network_buffer requests; this asks for all it may have.
  const MAX_ENTRIES = 1000;
  const COLUMNS = [
    { key: 'url', label: 'Request' },
    { key: 'status', label: 'Status', width: '96px' },
    { key: 'type', label: 'Type', width: '112px', priority: 2 as const },
    { key: 'size', label: 'Size', width: '88px', align: 'right' as const, priority: 3 as const },
    { key: 'time', label: 'Time', width: '80px', align: 'right' as const, priority: 3 as const },
  ];

  let { tab, readonly, filesHref }: { tab: Tab; readonly: boolean; filesHref: string } = $props();

  const tabId = $derived(tab.id);
  const log = liveQuery(
    async () => (await unwrap(api.POST('/v1/tabs/{tab_id}/network_log', { params: tabPath(tabId), body: { limit: MAX_ENTRIES } }))).entries,
    { kinds: ['tab.navigated'], match: (e) => refOf(e, 'tab_id') === tabId },
  );

  let query = $state('');
  let type = $state('');
  let recording = $state(false);
  let harBusy = $state(false);
  let harError = $state<ApiError | null>(null);
  let har = $state<Delivered | null>(null);

  const types = $derived([...new Set((log.data ?? []).map((e) => e.resource_type))].sort());
  const rows = $derived((log.data ?? []).filter((e) => (!type || e.resource_type === type) && matchesText(query, e.url, e.method, e.mime)));

  const failed = (e: Entry) => Boolean(e.failure) || (e.status ?? 0) >= 400;
  const status = (e: Entry) => (e.failure ? clip(e.failure, 40) : e.status != null ? String(e.status) : 'Pending');

  async function startHar() {
    harBusy = true;
    harError = null;
    har = null;
    try {
      await unwrap(api.POST('/v1/tabs/{tab_id}/har_start', { params: tabPath(tab.id), body: {} }));
      recording = true;
    } catch (e) {
      harError = asApiError(e);
    } finally {
      harBusy = false;
    }
  }

  async function stopHar() {
    harBusy = true;
    harError = null;
    try {
      har = await unwrap(api.POST('/v1/tabs/{tab_id}/har_stop', { params: tabPath(tab.id), body: { return: 'url' } }));
      recording = false;
    } catch (e) {
      harError = asApiError(e);
    } finally {
      harBusy = false;
    }
  }
</script>

<div class="stack">
  <section class="har" aria-labelledby="har-title">
    <div class="har-head">
      <div>
        <h3 id="har-title">HAR recording</h3>
        <p class="hint">{recording ? 'Recording. Use the page, then stop to save the HAR file to Files.' : 'Records every request from now on into a HAR file.'}</p>
      </div>
      {#if recording}
        <Button loading={harBusy} disabled={readonly} onclick={stopHar}>Stop and save</Button>
      {:else}
        <Button icon="play" loading={harBusy} disabled={readonly} onclick={startHar}>Record HAR</Button>
      {/if}
    </div>
    {#if harError}
      <p class="field-error" role="alert">{recording ? "Couldn't save the HAR" : "Couldn't start recording"}: {harError.message}</p>
    {:else if har}
      <Delivery delivery={har} label="HAR" filename="page.har" {filesHref} />
    {/if}
  </section>

  <FilterBar bind:query label="Filter requests" placeholder="Filter by address, method or type" shown={rows.length} total={log.data?.length ?? 0} noun="request" filtered={query.trim() !== '' || type !== ''} onclear={() => ((query = ''), (type = ''))}>
    <Select label="Type" hideLabel bind:value={type} options={[{ value: '', label: 'All types' }, ...types.map((t) => ({ value: t, label: t }))]} />
    {#snippet actions()}<Button size="sm" variant="ghost" icon="refresh" onclick={() => log.reload()}>Refresh</Button>{/snippet}
  </FilterBar>

  <Table
    caption="Network requests"
    columns={COLUMNS}
    {rows}
    key={(e: Entry) => e.request_id}
    loading={log.loading}
    error={log.error}
    onretry={() => log.reload()}
    empty={{ title: log.data?.length ? 'No requests match' : 'No requests yet', compact: true }}
  >
    {#snippet row(e: Entry)}
      <td class="truncate" title={clip(e.url, MAX_CELL)}><span class="method">{clip(e.method, 10)}</span> <span class="mono">{clip(e.url, MAX_CELL)}</span></td>
      <td>{#if failed(e)}<Badge tone="danger">{status(e)}</Badge>{:else}<span class="num">{status(e)}</span>{/if}</td>
      <td class="truncate">{clip(e.resource_type, 24)}</td>
      <td class="right num">{e.size != null ? bytes(e.size) : '—'}</td>
      <td class="right num">{e.duration_ms != null ? `${e.duration_ms} ms` : '—'}</td>
    {/snippet}
  </Table>
</div>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .har {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
  }

  .har-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  h3 {
    font-size: var(--text-base-size);
    font-weight: 500;
  }

  .hint {
    color: var(--text-muted);
    font-size: var(--text-sm-size);
  }

  .method {
    font-weight: 500;
  }
</style>
