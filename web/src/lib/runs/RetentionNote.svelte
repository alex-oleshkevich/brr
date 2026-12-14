<script lang="ts">
  import { api, unwrap } from '$lib/api/client';
  import { liveQuery } from '$lib/api/live.svelte';
  import { settingsHref } from '$lib/settings/sections';

  let { calls = false }: { calls?: boolean } = $props();

  const retention = liveQuery(() => unwrap(api.GET('/v1/retention')), { kinds: ['settings.changed'] });
</script>

{#if retention.data}
  <p class="notice">
    {#if calls && retention.data.mcp_calls_days != null}
      Agent calls are kept for {retention.data.mcp_calls_days} days.
      <a href={settingsHref('agents', 'retention.mcp_calls_days')}>Change</a>
    {:else}
      History and activity are kept for {retention.data.events_days} days.
      <a href={settingsHref('storage', 'retention.events_days')}>Change</a>
    {/if}
  </p>
{/if}

<style>
  .notice {
    margin: calc(var(--space-2) * -1) 0 var(--space-4);
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  .notice a {
    text-decoration: underline;
  }
</style>
