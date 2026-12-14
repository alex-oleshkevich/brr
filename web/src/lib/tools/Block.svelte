<script lang="ts">
  import { api, unwrap, type ApiError } from '$lib/api/client';
  import type { components } from '$lib/api/schema';
  import Button from '$lib/ui/Button.svelte';
  import Checkbox from '$lib/ui/Checkbox.svelte';
  import Textarea from '$lib/ui/Textarea.svelte';
  import { toast } from '$lib/ui/toast.svelte';
  import { asApiError, tabPath, type Tab } from './tab';

  type ResourceType = components['schemas']['ResourceType'];

  const TYPES: { value: ResourceType; label: string }[] = [
    { value: 'image', label: 'Images' },
    { value: 'font', label: 'Fonts' },
    { value: 'media', label: 'Audio and video' },
    { value: 'stylesheet', label: 'Stylesheets' },
    { value: 'script', label: 'Scripts' },
    { value: 'xhr', label: 'XHR and fetch' },
  ];

  let { tab, readonly }: { tab: Tab; readonly: boolean } = $props();

  let patterns = $state('');
  let types = $state<Record<ResourceType, boolean>>({ image: false, font: false, media: false, stylesheet: false, script: false, xhr: false });
  let busy = $state<'apply' | 'lift' | null>(null);
  let error = $state<ApiError | null>(null);
  let applied = $state<string | null>(null);

  const lines = $derived(patterns.split('\n').map((p) => p.trim()).filter(Boolean));
  const chosen = $derived(TYPES.filter((t) => types[t.value]));

  async function send(kind: 'apply' | 'lift') {
    busy = kind;
    error = null;
    const body = kind === 'apply' ? { patterns: lines, types: chosen.map((t) => t.value) } : { patterns: [], types: [] };
    try {
      await unwrap(api.POST('/v1/tabs/{tab_id}/block_requests', { params: tabPath(tab.id), body }));
      applied = kind === 'apply' ? [...lines, ...chosen.map((t) => t.label.toLowerCase())].join(', ') : null;
      toast.success(kind === 'apply' ? 'Blocking applied' : 'Block lifted');
    } catch (e) {
      error = asApiError(e);
    } finally {
      busy = null;
    }
  }
</script>

<form class="form" onsubmit={(e) => (e.preventDefault(), void send('apply'))}>
  <p class="hint">Applying replaces the rules in force. brr does not report the current rules, so this shows only what you applied here.</p>
  {#if applied}<p class="applied">Blocking: <span class="mono">{applied}</span></p>{/if}

  <Textarea label="Address patterns" bind:value={patterns} rows={4} placeholder={'*://*.doubleclick.net/*\n*.mp4'} disabled={readonly} hint="One per line; * matches anything." />

  <fieldset>
    <legend>Resource types</legend>
    <div class="types">
      {#each TYPES as t (t.value)}<Checkbox label={t.label} bind:checked={types[t.value]} disabled={readonly} />{/each}
    </div>
  </fieldset>

  {#if error}<p class="field-error" role="alert">Couldn't change the block: {error.message}</p>{/if}
  <div class="actions">
    <Button variant="primary" type="submit" loading={busy === 'apply'} disabled={readonly || (lines.length === 0 && chosen.length === 0)}>Block</Button>
    <Button loading={busy === 'lift'} disabled={readonly} onclick={() => send('lift')}>Lift the block</Button>
  </div>
</form>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .hint {
    color: var(--text-muted);
  }

  .applied {
    overflow-wrap: anywhere;
  }

  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    margin-bottom: var(--space-2);
    font-weight: 500;
  }

  .types {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
    gap: var(--space-2) var(--space-4);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
