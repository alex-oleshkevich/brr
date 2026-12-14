<script lang="ts">
  import { api, unwrap, type ApiError } from '$lib/api/client';
  import type { components } from '$lib/api/schema';
  import { SOURCE_NAMES } from '$lib/builds/labels';
  import { clip } from '$lib/format';
  import Button from '$lib/ui/Button.svelte';
  import Disclosure from '$lib/ui/Disclosure.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import Input from '$lib/ui/Input.svelte';
  import KeyValue from '$lib/ui/KeyValue.svelte';
  import Select from '$lib/ui/Select.svelte';
  import { MAX_CELL, asApiError } from '$lib/tools/tab';
  import { attemptsLine } from './web';

  type Result = components['schemas']['SearchResult'];
  type Engine = components['schemas']['SearchEngine'];
  type Recency = components['schemas']['Recency'];

  const ENGINES = [
    { value: '', label: 'Settings default' },
    { value: 'google', label: 'Google' },
    { value: 'duckduckgo', label: 'DuckDuckGo' },
    { value: 'brave', label: 'Brave' },
  ];
  const RECENCY = [
    { value: '', label: 'Any time' },
    { value: 'day', label: 'Past day' },
    { value: 'week', label: 'Past week' },
    { value: 'month', label: 'Past month' },
    { value: 'year', label: 'Past year' },
  ];
  const ENGINE_NAMES: Record<Engine, string> = { google: 'Google', duckduckgo: 'DuckDuckGo', brave: 'Brave' };
  const MAX_LIMIT = 30;

  let query = $state('');
  let engine = $state('');
  let recency = $state('');
  let limit = $state<number | null>(null);
  let region = $state('');
  let locale = $state('');
  let busy = $state(false);
  let error = $state<ApiError | null>(null);
  let result = $state<Result | null>(null);

  // A result link opens only over http(s); anything else is shown, not followed.
  const safeHref = (url: string) => (/^https?:\/\//i.test(url) ? url : undefined);

  async function run(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = null;
    result = null;
    try {
      result = await unwrap(
        api.POST('/v1/web/search', {
          body: {
            query: query.trim(),
            engine: (engine || undefined) as Engine | undefined,
            recency: (recency || undefined) as Recency | undefined,
            limit: limit ?? undefined,
            region: region.trim() || undefined,
            locale: locale.trim() || undefined,
          },
        }),
      );
    } catch (err) {
      error = asApiError(err);
    } finally {
      busy = false;
    }
  }
</script>

<form class="form" onsubmit={run}>
  <div class="row">
    <Input label="Search for" type="search" bind:value={query} required placeholder="Example: brr browser manager" />
    <Select label="Engine" bind:value={engine} options={ENGINES} />
  </div>
  <Disclosure summary="More options">
    <div class="row">
      <Select label="Published" bind:value={recency} options={RECENCY} />
      <Input label="Results" type="number" min={1} max={MAX_LIMIT} bind:value={limit} placeholder="Settings default" />
      <Input label="Region" bind:value={region} placeholder="Example: de" />
      <Input label="Locale" bind:value={locale} placeholder="Example: de-DE" />
    </div>
  </Disclosure>
  <div><Button variant="primary" type="submit" loading={busy} disabled={query.trim() === ''}>Search</Button></div>
</form>

<div class="result" aria-live="polite">
  {#if error}
    <EmptyState tone="danger" title="The search failed" description={error.message} />
  {:else if result}
    <KeyValue
      items={[
        { label: 'Engine', value: ENGINE_NAMES[result.engine] },
        { label: 'Browser', value: SOURCE_NAMES[result.browser] },
        { label: 'Proxy', value: result.proxy ? clip(result.proxy, MAX_CELL) : 'None' },
        { label: 'Attempts', value: attemptsLine(result.attempts) },
      ]}
    />
    {#if result.results.length === 0}
      <EmptyState compact title="No results" />
    {:else}
      <ol class="hits" aria-label="Search results">
        {#each result.results as hit, i (i)}
          <li>
            {#if safeHref(hit.url)}
              <a href={safeHref(hit.url)} target="_blank" rel="noopener noreferrer nofollow">{clip(hit.title, 300) || clip(hit.url, 300)}</a>
            {:else}
              <span class="title">{clip(hit.title, 300) || clip(hit.url, 300)}</span>
            {/if}
            <span class="url mono">{clip(hit.url, MAX_CELL)}</span>
            {#if hit.snippet}<p>{clip(hit.snippet, MAX_CELL)}</p>{/if}
          </li>
        {/each}
      </ol>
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

  .row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: var(--space-3);
  }

  .hits {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
  }

  a,
  .title {
    font-weight: 500;
    overflow-wrap: anywhere;
  }

  .url {
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }

  p {
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }
</style>
