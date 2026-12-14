<script lang="ts">
  import { api, unwrap } from '$lib/api/client';
  import { liveQuery } from '$lib/api/live.svelte';
  import BackendForm from '$lib/storage/BackendForm.svelte';
  import Button from '$lib/ui/Button.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';
  import type { SettingsForm } from '../form.svelte';

  let { form }: { form: SettingsForm } = $props();

  const backend = liveQuery(() => unwrap(api.GET('/v1/storage/backend')), { kinds: [] });
</script>

<div class="backend">
  {#if backend.loading}
    <div aria-busy="true"><Skeleton height="64px" radius="var(--radius-md)" /></div>
  {:else if backend.error && !backend.data}
    <EmptyState tone="danger" title="Couldn't load the storage backend" description={backend.error.message}>
      {#snippet action()}<Button onclick={() => backend.reload()}>Retry</Button>{/snippet}
    </EmptyState>
  {:else if backend.data}
    <BackendForm backend={backend.data} bind:dirty={form.otherDirty} onsaved={() => backend.reload()} />
  {/if}
</div>

<style>
  .backend {
    grid-column: 1 / -1;
  }
</style>
