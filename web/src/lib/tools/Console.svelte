<script lang="ts">
  import { api, unwrap, type ApiError } from '$lib/api/client';
  import { liveQuery } from '$lib/api/live.svelte';
  import { refOf } from '$lib/events/data';
  import type { components } from '$lib/api/schema';
  import { clip } from '$lib/format';
  import { matchesText } from '$lib/list.svelte';
  import type { Tone } from '$lib/state';
  import Badge from '$lib/ui/Badge.svelte';
  import Button from '$lib/ui/Button.svelte';
  import CodeBlock from '$lib/ui/CodeBlock.svelte';
  import Disclosure from '$lib/ui/Disclosure.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import FilterBar from '$lib/ui/FilterBar.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';
  import Textarea from '$lib/ui/Textarea.svelte';
  import { MAX_CELL, MAX_TEXT, asApiError, tabPath, type Tab } from './tab';

  type Message = components['schemas']['ConsoleMessage'];

  // The daemon keeps at most tab.console_buffer messages; this asks for all it may have.
  const MAX_MESSAGES = 1000;
  const LEVEL_TONES: Record<string, Tone> = { error: 'danger', warning: 'warning', warn: 'warning' };
  const time = new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit', second: '2-digit' });

  let { tab, readonly }: { tab: Tab; readonly: boolean } = $props();

  const tabId = $derived(tab.id);
  const log = liveQuery(
    async () => (await unwrap(api.POST('/v1/tabs/{tab_id}/console_messages', { params: tabPath(tabId), body: { limit: MAX_MESSAGES } }))).messages,
    { kinds: ['tab.navigated'], match: (e) => refOf(e, 'tab_id') === tabId },
  );

  let query = $state('');
  let level = $state('');
  let script = $state('');
  let running = $state(false);
  let scriptError = $state<ApiError | null>(null);
  let scriptResult = $state<string | null>(null);

  const levels = $derived([...new Set((log.data ?? []).map((m) => m.level))].sort());
  const shown = $derived((log.data ?? []).filter((m) => (!level || m.level === level) && matchesText(query, m.text, m.url)));

  const source = (m: Message) => (m.url ? `${clip(m.url, MAX_CELL)}${m.line != null ? `:${m.line}` : ''}` : '');

  async function run(e: SubmitEvent) {
    e.preventDefault();
    running = true;
    scriptError = null;
    scriptResult = null;
    try {
      const out = await unwrap(api.POST('/v1/tabs/{tab_id}/evaluate', { params: tabPath(tab.id), body: { expression: script } }));
      scriptResult = clip(JSON.stringify(out.result, null, 2) ?? 'undefined', MAX_TEXT);
      log.reload();
    } catch (err) {
      scriptError = asApiError(err);
    } finally {
      running = false;
    }
  }
</script>

<div class="stack">
  <FilterBar bind:query label="Filter console messages" placeholder="Filter by text or source" shown={shown.length} total={log.data?.length ?? 0} noun="message" filtered={query.trim() !== '' || level !== ''} onclear={() => ((query = ''), (level = ''))}>
    <Select label="Level" hideLabel bind:value={level} options={[{ value: '', label: 'All levels' }, ...levels.map((l) => ({ value: l, label: l }))]} />
    {#snippet actions()}<Button size="sm" variant="ghost" icon="refresh" onclick={() => log.reload()}>Refresh</Button>{/snippet}
  </FilterBar>

  {#if log.loading}
    <div class="skeletons" aria-busy="true">{#each { length: 4 } as _, i (i)}<Skeleton />{/each}</div>
  {:else if log.error}
    <EmptyState tone="danger" title="Couldn't read the console" description={log.error.message}>
      {#snippet action()}<Button onclick={() => log.reload()}>Retry</Button>{/snippet}
    </EmptyState>
  {:else if shown.length === 0}
    <EmptyState compact title={log.data?.length ? 'No messages match' : 'The page has logged nothing yet'} />
  {:else}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <ol class="log" aria-label="Console messages" tabindex="0">
      {#each shown as m, i (i)}
        <li>
          <span class="meta">
            <time class="num" datetime={new Date(m.ts).toISOString()}>{time.format(m.ts)}</time>
            <Badge tone={LEVEL_TONES[m.level] ?? 'neutral'}>{clip(m.level, 16)}</Badge>
          </span>
          <span class="text">{clip(m.text, MAX_CELL)}</span>
          {#if m.url}<span class="source mono truncate" title={source(m)}>{source(m)}</span>{/if}
        </li>
      {/each}
    </ol>
  {/if}

  <Disclosure summary="Run a script in the page">
    <form class="script" onsubmit={run}>
      <Textarea label="JavaScript" bind:value={script} rows={4} placeholder="document.title" disabled={readonly} hint="The value of the last expression comes back as JSON." />
      <div><Button type="submit" loading={running} disabled={readonly || script.trim() === ''}>Run</Button></div>
      {#if scriptError}
        <p class="field-error" role="alert">The script failed: {scriptError.message}</p>
      {:else if scriptResult !== null}
        <CodeBlock code={scriptResult} label="Script result" wrap />
      {/if}
    </form>
  </Disclosure>
</div>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .skeletons {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .log {
    max-height: 480px;
    margin: 0;
    padding: 0;
    overflow: auto;
    list-style: none;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
  }

  li {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: var(--space-1) var(--space-3);
    padding: var(--space-2) var(--space-4);
    border-bottom: 1px solid var(--border);
  }

  li:last-child {
    border-bottom: 0;
  }

  .meta {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-sm-size);
  }

  .text {
    font-family: var(--font-mono);
    font-size: var(--text-mono-size);
    line-height: var(--text-mono-line);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    align-self: center;
  }

  .source {
    grid-column: 2;
    color: var(--text-muted);
  }

  .script {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  @media (max-width: 639px) {
    li {
      grid-template-columns: minmax(0, 1fr);
    }

    .source {
      grid-column: 1;
    }
  }
</style>
