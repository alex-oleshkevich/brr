<script lang="ts">
  import { refOf } from '$lib/events/data';
  import { page } from '$app/state';
  import { api, unwrap } from '$lib/api/client';
  import type { BrrEvent } from '$lib/api/events.svelte';
  import { liveQuery } from '$lib/api/live.svelte';
  import { session } from '$lib/api/session';
  import LiveView, { type Status } from '$lib/live/LiveView.svelte';
  import { capped } from '$lib/live/protocol';

  const tabId = $derived(page.url.searchParams.get('tab') ?? '');
  const forThisTab = (e: BrrEvent) =>
    refOf(e, 'tab_id') === tabId || (e.subject.type === 'tab' && e.subject.id === tabId);

  const query = liveQuery(
    async () => (tabId ? await unwrap(api.GET('/v1/tabs/{tab_id}', { params: { path: { tab_id: tabId } } })) : undefined),
    // lease.* covers who holds the Tab, which changes without a tab event.
    { kinds: ['tab.*', 'lease.*'], match: forThisTab },
  );

  let status = $state<Status>('connecting');

  const tab = $derived(query.data);
  const mine = $derived(tab?.lease != null && tab.lease.client_id === session.clientId);
  const interactive = $derived(tab?.state === 'awaiting_human' || mine);
  const title = $derived(tab ? capped(tab.title || tab.url || 'Untitled') : '');

  $effect(() => {
    document.title = title || 'Live view';
  });
</script>

<h1 class="sr-only">Live view{title ? `: ${title}` : ''}</h1>

{#if !tabId}
  <p class="note" role="status">No tab was given.</p>
{:else if query.error}
  <p class="note" role="alert">{query.error.message}</p>
{:else if tab}
  <LiveView tabId={tab.id} {interactive} {title} fill bind:status />
{/if}

<style>
  :global(body) {
    margin: 0;
  }

  .note {
    margin: 0;
    padding: var(--space-2) var(--space-3);
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
    text-align: center;
  }
</style>
