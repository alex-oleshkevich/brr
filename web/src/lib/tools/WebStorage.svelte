<script lang="ts">
  import { api, unwrap, type ApiError } from '$lib/api/client';
  import { liveQuery } from '$lib/api/live.svelte';
  import { refOf } from '$lib/events/data';
  import type { components } from '$lib/api/schema';
  import { clip } from '$lib/format';
  import { matchesText } from '$lib/list.svelte';
  import Button from '$lib/ui/Button.svelte';
  import Disclosure from '$lib/ui/Disclosure.svelte';
  import FilterBar from '$lib/ui/FilterBar.svelte';
  import Input from '$lib/ui/Input.svelte';
  import Menu from '$lib/ui/Menu.svelte';
  import SegmentedControl from '$lib/ui/SegmentedControl.svelte';
  import Table from '$lib/ui/Table.svelte';
  import Textarea from '$lib/ui/Textarea.svelte';
  import { confirm } from '$lib/ui/confirm.svelte';
  import { toast } from '$lib/ui/toast.svelte';
  import { MAX_CELL, asApiError, tabPath, type Tab } from './tab';

  type Area = components['schemas']['StorageArea'];
  type Item = { key: string; value: string };

  const AREAS: { value: Area; label: string }[] = [
    { value: 'local', label: 'Local storage' },
    { value: 'session', label: 'Session storage' },
  ];
  const COLUMNS = [
    { key: 'key', label: 'Key', width: '32%' },
    { key: 'value', label: 'Value' },
    { key: 'actions', label: 'Actions', width: '48px', srOnly: true },
  ];

  let { tab, readonly }: { tab: Tab; readonly: boolean } = $props();

  let area = $state<Area>('local');
  let query = $state('');
  let editing = $state(false);
  let item = $state<Item>({ key: '', value: '' });
  let saving = $state(false);
  let saveError = $state<ApiError | null>(null);

  const tabId = $derived(tab.id);
  const store = liveQuery(
    async () => {
      const { items } = await unwrap(api.POST('/v1/tabs/{tab_id}/storage_get', { params: tabPath(tabId), body: { area } }));
      return Object.entries(items).map(([key, value]) => ({ key, value }));
    },
    { kinds: ['tab.navigated'], match: (e) => refOf(e, 'tab_id') === tabId },
  );

  const areaLabel = $derived(AREAS.find((a) => a.value === area)?.label ?? area);
  const rows = $derived((store.data ?? []).filter((i) => matchesText(query, i.key, i.value)));

  async function copy(text: string, what: string) {
    await navigator.clipboard.writeText(text);
    toast.success(`${what} copied`);
  }

  function edit(i: Item) {
    item = { ...i };
    saveError = null;
    editing = true;
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    saving = true;
    saveError = null;
    try {
      await unwrap(api.POST('/v1/tabs/{tab_id}/storage_set', { params: tabPath(tab.id), body: { area, items: { [item.key]: item.value } } }));
      toast.success(`${clip(item.key, 60)} saved`);
      item = { key: '', value: '' };
      store.reload();
    } catch (err) {
      saveError = asApiError(err);
    } finally {
      saving = false;
    }
  }

  async function clearAll() {
    const ok = await confirm({
      title: `Clear ${areaLabel.toLowerCase()}?`,
      description: 'Every item this site keeps there is deleted.',
      confirmLabel: 'Clear',
      tone: 'danger',
    });
    if (!ok) return;

    try {
      await unwrap(api.POST('/v1/tabs/{tab_id}/storage_clear', { params: tabPath(tab.id), body: { area } }));
      toast.success(`${areaLabel} cleared`);
      store.reload();
    } catch (e) {
      toast.apiError(e, `Couldn't clear ${areaLabel.toLowerCase()}`);
    }
  }
</script>

<div class="stack">
  <SegmentedControl label="Storage area" bind:value={area} options={AREAS} />

  <FilterBar bind:query label="Filter items" placeholder="Filter by key or value" shown={rows.length} total={store.data?.length ?? 0} noun="item" filtered={query.trim() !== ''}>
    {#snippet actions()}
      <Button size="sm" variant="ghost" icon="copy" disabled={!store.data?.length} onclick={() => copy(JSON.stringify(Object.fromEntries((store.data ?? []).map((i) => [i.key, i.value])), null, 2), areaLabel)}>
        Copy as JSON
      </Button>
      <Button size="sm" variant="ghost" icon="refresh" onclick={() => store.reload()}>Refresh</Button>
    {/snippet}
  </FilterBar>

  <Table
    caption={areaLabel}
    columns={COLUMNS}
    {rows}
    key={(i: Item) => i.key}
    loading={store.loading}
    error={store.error}
    onretry={() => store.reload()}
    empty={{ title: store.data?.length ? 'No items match' : `Nothing in ${areaLabel.toLowerCase()}`, compact: true }}
  >
    {#snippet row(i: Item)}
      <td class="truncate mono" title={clip(i.key, MAX_CELL)}>{clip(i.key, MAX_CELL)}</td>
      <td class="truncate mono" title={clip(i.value, MAX_CELL)}>{clip(i.value, MAX_CELL)}</td>
      <td>
        <Menu
          label="Actions for {clip(i.key, 60)}"
          items={[
            { label: 'Copy value', onselect: () => copy(i.value, 'Value') },
            { label: 'Edit…', disabled: readonly, onselect: () => edit(i) },
          ]}
        />
      </td>
    {/snippet}
  </Table>

  <Disclosure summary="Set an item" bind:open={editing}>
    <form class="form" onsubmit={save}>
      <Input label="Key" bind:value={item.key} required disabled={readonly} />
      <Textarea label="Value" bind:value={item.value} rows={3} disabled={readonly} />
      {#if saveError}<p class="field-error" role="alert">Couldn't save the item: {saveError.message}</p>{/if}
      <div><Button type="submit" loading={saving} disabled={readonly || item.key.trim() === ''}>Save item</Button></div>
    </form>
  </Disclosure>

  <div><Button variant="ghost" disabled={readonly || !store.data?.length} onclick={clearAll}>Clear {areaLabel.toLowerCase()}…</Button></div>
</div>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
</style>
