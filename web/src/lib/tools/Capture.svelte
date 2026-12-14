<script lang="ts">
  import { api, unwrap, type ApiError } from '$lib/api/client';
  import type { components } from '$lib/api/schema';
  import { clip } from '$lib/format';
  import { matchesText } from '$lib/list.svelte';
  import Button from '$lib/ui/Button.svelte';
  import Checkbox from '$lib/ui/Checkbox.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import FilterBar from '$lib/ui/FilterBar.svelte';
  import KeyValue from '$lib/ui/KeyValue.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Table from '$lib/ui/Table.svelte';
  import Delivery from './Delivery.svelte';
  import TextResult from './TextResult.svelte';
  import { MAX_CELL, asApiError, tabPath, type Delivery as Delivered, type Tab } from './tab';

  type Link = components['schemas']['Link'];
  type Metadata = components['schemas']['Metadata'];
  type Kind = 'screenshot' | 'pdf' | 'mhtml' | 'markdown' | 'text' | 'html' | 'snapshot' | 'links' | 'metadata';
  type Result =
    | { type: 'file'; delivery: Delivered; label: string; filename: string }
    | { type: 'text'; text: string; label: string; filename: string; mime: string }
    | { type: 'links'; links: Link[] }
    | { type: 'metadata'; meta: Metadata };

  const KINDS: { value: Kind; label: string }[] = [
    { value: 'screenshot', label: 'Screenshot' },
    { value: 'pdf', label: 'PDF' },
    { value: 'mhtml', label: 'MHTML archive' },
    { value: 'markdown', label: 'Markdown' },
    { value: 'text', label: 'Visible text' },
    { value: 'html', label: 'HTML' },
    { value: 'snapshot', label: 'Accessibility tree' },
    { value: 'links', label: 'Links' },
    { value: 'metadata', label: 'Metadata' },
  ];
  const FORMATS = [
    { value: 'png', label: 'PNG' },
    { value: 'jpeg', label: 'JPEG' },
    { value: 'webp', label: 'WebP' },
  ];
  const LINK_COLUMNS = [
    { key: 'text', label: 'Text', width: '40%' },
    { key: 'href', label: 'Address' },
  ];
  const MAX_LINKS = 1000;

  let { tab, filesHref }: { tab: Tab; filesHref: string } = $props();

  let kind = $state<Kind>('screenshot');
  let fullPage = $state(false);
  let format = $state<'png' | 'jpeg' | 'webp'>('png');
  let landscape = $state(false);
  let busy = $state(false);
  let error = $state<ApiError | null>(null);
  let result = $state<Result | null>(null);
  let linkQuery = $state('');

  const label = $derived(KINDS.find((k) => k.value === kind)?.label ?? kind);
  const links = $derived(result?.type === 'links' ? result.links.filter((l) => matchesText(linkQuery, l.text, l.href)).slice(0, MAX_LINKS) : []);

  async function capture(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = null;
    result = null;
    const params = tabPath(tab.id);
    const file = (delivery: Delivered, filename: string): Result => ({ type: 'file', delivery, label, filename });
    const text = (content: string, filename: string, mime: string): Result => ({ type: 'text', text: content, label, filename, mime });

    try {
      if (kind === 'screenshot') {
        result = file(await unwrap(api.POST('/v1/tabs/{tab_id}/screenshot', { params, body: { full_page: fullPage, format, return: 'url' } })), `screenshot.${format}`);
      } else if (kind === 'pdf') {
        result = file(await unwrap(api.POST('/v1/tabs/{tab_id}/pdf', { params, body: { landscape, print_background: true, return: 'url' } })), 'page.pdf');
      } else if (kind === 'mhtml') {
        result = file(await unwrap(api.POST('/v1/tabs/{tab_id}/mhtml', { params, body: { return: 'url' } })), 'page.mhtml');
      } else if (kind === 'markdown') {
        result = text((await unwrap(api.POST('/v1/tabs/{tab_id}/get_markdown', { params, body: {} }))).content, 'page.md', 'text/markdown');
      } else if (kind === 'text') {
        result = text((await unwrap(api.POST('/v1/tabs/{tab_id}/get_text', { params, body: {} }))).content, 'page.txt', 'text/plain');
      } else if (kind === 'html') {
        result = text((await unwrap(api.POST('/v1/tabs/{tab_id}/get_html', { params, body: {} }))).content, 'page.html', 'text/html');
      } else if (kind === 'snapshot') {
        result = text((await unwrap(api.POST('/v1/tabs/{tab_id}/snapshot', { params, body: {} }))).snapshot, 'snapshot.yaml', 'text/yaml');
      } else if (kind === 'links') {
        result = { type: 'links', links: (await unwrap(api.POST('/v1/tabs/{tab_id}/get_links', { params, body: {} }))).links };
      } else {
        result = { type: 'metadata', meta: await unwrap(api.POST('/v1/tabs/{tab_id}/get_metadata', { params, body: {} })) };
      }
    } catch (err) {
      error = asApiError(err);
    } finally {
      busy = false;
    }
  }

  const metaItems = (meta: Metadata) => [
    { label: 'Title', value: clip(meta.title, MAX_CELL) || '—' },
    { label: 'Address', value: clip(meta.url, MAX_CELL), mono: true, copy: true },
    { label: 'Description', value: meta.description ? clip(meta.description, MAX_CELL) : '—' },
    { label: 'Canonical', value: meta.canonical ? clip(meta.canonical, MAX_CELL) : '—', mono: Boolean(meta.canonical) },
    { label: 'Language', value: meta.lang ?? '—' },
    ...Object.entries(meta.og).map(([key, value]) => ({ label: clip(key, MAX_CELL), value: clip(value, MAX_CELL) })),
  ];
</script>

<form class="form" onsubmit={capture}>
  <div class="fields">
    <Select label="Capture" bind:value={kind} options={KINDS} />
    {#if kind === 'screenshot'}
      <Select label="Format" bind:value={format} options={FORMATS} />
    {/if}
  </div>
  {#if kind === 'screenshot'}<Checkbox label="Whole page, not only the visible part" bind:checked={fullPage} />{/if}
  {#if kind === 'pdf'}<Checkbox label="Landscape" bind:checked={landscape} />{/if}
  <div><Button variant="primary" type="submit" loading={busy}>Capture</Button></div>
</form>

<div class="result" aria-live="polite">
  {#if error}
    <EmptyState tone="danger" title="Couldn't capture the page" description={error.message} />
  {:else if result?.type === 'file'}
    <Delivery delivery={result.delivery} label={result.label} filename={result.filename} {filesHref} />
  {:else if result?.type === 'text'}
    <TextResult text={result.text} label={result.label} filename={result.filename} mime={result.mime} />
  {:else if result?.type === 'links'}
    <FilterBar bind:query={linkQuery} label="Filter links" placeholder="Filter by text or address" shown={links.length} total={result.links.length} noun="link" filtered={linkQuery.trim() !== ''} />
    <Table caption="Links" columns={LINK_COLUMNS} rows={links} key={(l: Link) => `${l.href}\n${l.text}`} loading={false} error={null} onretry={() => {}} empty={{ title: 'No links on this page', compact: true }} flush>
      {#snippet row(link: Link)}
        <td class="truncate" title={clip(link.text, MAX_CELL)}>{clip(link.text, MAX_CELL) || '—'}</td>
        <td class="truncate mono" title={clip(link.href, MAX_CELL)}>{clip(link.href, MAX_CELL)}</td>
      {/snippet}
    </Table>
  {:else if result?.type === 'metadata'}
    <KeyValue items={metaItems(result.meta)} />
  {/if}
</div>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .fields {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: var(--space-3);
  }

  .result {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    margin-top: var(--space-5);
  }
</style>
