<script lang="ts">
  import { api, unwrap, type ApiError } from '$lib/api/client';
  import { humanize } from '$lib/api/errors';
  import type { components } from '$lib/api/schema';
  import { SOURCE_NAMES } from '$lib/builds/labels';
  import { bytes, clip } from '$lib/format';
  import Badge from '$lib/ui/Badge.svelte';
  import Button from '$lib/ui/Button.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Table from '$lib/ui/Table.svelte';
  import Textarea from '$lib/ui/Textarea.svelte';
  import TextResult from '$lib/tools/TextResult.svelte';
  import { MAX_CELL, asApiError } from '$lib/tools/tab';
  import { MODES } from './web';

  type Item = components['schemas']['FetchManyItem'];
  type Mode = components['schemas']['ContentMode'];
  type Row = { index: number; item: Item };

  // web.fetch_many takes at most this many addresses (brr_core::web::MAX_FETCH_MANY).
  const MAX_URLS = 10;
  const COLUMNS = [
    { key: 'url', label: 'Address' },
    { key: 'result', label: 'Result', width: '30%' },
    { key: 'size', label: 'Size', width: '88px', align: 'right' as const, priority: 2 as const },
    { key: 'actions', label: 'Actions', width: '104px', srOnly: true },
  ];

  let urls = $state('');
  let mode = $state<Mode>('main');
  let busy = $state(false);
  let error = $state<ApiError | null>(null);
  let rows = $state<Row[] | null>(null);
  let selected = $state<number | null>(null);

  const list = $derived(urls.split('\n').map((u) => u.trim()).filter(Boolean));
  const tooMany = $derived(list.length > MAX_URLS);
  const shown = $derived(rows?.find((r) => r.index === selected)?.item);

  const address = (item: Item) => (item.status === 'ok' ? item.result.url : item.url);

  async function run(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = null;
    rows = null;
    selected = null;
    try {
      const { results } = await unwrap(api.POST('/v1/web/fetch-many', { body: { urls: list, mode } }));
      rows = results.map((item, index) => ({ index, item }));
    } catch (err) {
      error = asApiError(err);
    } finally {
      busy = false;
    }
  }
</script>

<form class="form" onsubmit={run}>
  <Textarea label="Addresses" bind:value={urls} rows={5} placeholder={'https://example.com\nhttps://example.org'} hint="One per line, up to {MAX_URLS}." error={tooMany ? `At most ${MAX_URLS} addresses at once.` : null} />
  <div class="narrow"><Select label="Content" bind:value={mode} options={MODES} /></div>
  <div><Button variant="primary" type="submit" loading={busy} disabled={list.length === 0 || tooMany}>Fetch all</Button></div>
</form>

<div class="result" aria-live="polite">
  {#if error}
    <EmptyState tone="danger" title="The fetch failed" description={error.message} />
  {:else if rows}
    <Table caption="Fetch results" columns={COLUMNS} {rows} key={(r: Row) => String(r.index)} loading={false} error={null} onretry={() => {}} empty={{ title: 'No results', compact: true }}>
      {#snippet row({ index, item }: Row)}
        <td class="truncate mono" title={clip(address(item), MAX_CELL)}>{clip(address(item), MAX_CELL)}</td>
        <td class="truncate">
          {#if item.status === 'ok'}
            <span title={clip(item.result.title, MAX_CELL)}>{clip(item.result.title, MAX_CELL) || SOURCE_NAMES[item.result.engine]}</span>
          {:else}
            {@const reason = clip(humanize(item.code, item.message).message, MAX_CELL)}
            <Badge tone="danger">Failed</Badge> <span title={reason}>{reason}</span>
          {/if}
        </td>
        <td class="right num">{item.status === 'ok' ? bytes(item.result.total_bytes) : '—'}</td>
        <td>
          {#if item.status === 'ok'}
            <Button size="sm" variant="ghost" aria-pressed={selected === index} onclick={() => (selected = selected === index ? null : index)}>{selected === index ? 'Hide' : 'Show'}</Button>
          {/if}
        </td>
      {/snippet}
    </Table>
    {#if shown?.status === 'ok'}
      <TextResult text={shown.result.text} label="Text of {clip(shown.result.url, 120)}" filename="page.txt" />
    {/if}
  {/if}
</div>

<style>
  .form,
  .result {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .result {
    margin-top: var(--space-6);
  }

  .narrow {
    max-width: 240px;
  }
</style>
