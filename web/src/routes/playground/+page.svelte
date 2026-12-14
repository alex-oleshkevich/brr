<script lang="ts">
  import { urlState } from '$lib/list.svelte';
  import Fetch from '$lib/playground/Fetch.svelte';
  import FetchMany from '$lib/playground/FetchMany.svelte';
  import Oneshot from '$lib/playground/Oneshot.svelte';
  import Search from '$lib/playground/Search.svelte';
  import { settingsHref } from '$lib/settings/sections';
  import Button from '$lib/ui/Button.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import Tabs from '$lib/ui/Tabs.svelte';

  const TOOLS = [
    { id: 'fetch', label: 'Web fetch' },
    { id: 'many', label: 'Fetch many' },
    { id: 'search', label: 'Search' },
    { id: 'oneshot', label: 'One-off jobs' },
  ];

  const view = urlState({ tool: 'fetch' });
  const current = $derived(TOOLS.some((t) => t.id === view.tool) ? view.tool : 'fetch');
</script>

<PageHeader title="Playground" description="Run web fetch, search and one-off jobs the way agents do, and see what comes back.">
  {#snippet actions()}<Button variant="ghost" href={settingsHref('web')}>Web tools settings</Button>{/snippet}
</PageHeader>

<div class="stack">
  <Tabs items={TOOLS} bind:value={view.tool} label="Playground tools" idPrefix="playground" />
  <div class="panel" role="tabpanel" id="playground-panel-{current}" aria-labelledby="playground-tab-{current}">
    {#if current === 'fetch'}
      <Fetch />
    {:else if current === 'many'}
      <FetchMany />
    {:else if current === 'search'}
      <Search />
    {:else}
      <Oneshot />
    {/if}
  </div>
</div>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }

  .panel {
    max-width: 960px;
  }
</style>
