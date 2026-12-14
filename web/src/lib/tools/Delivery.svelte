<script lang="ts">
  import { bytes } from '$lib/format';
  import Button from '$lib/ui/Button.svelte';
  import type { Delivery } from './tab';

  let { delivery, label, filename, filesHref }: { delivery: Delivery; label: string; filename: string; filesHref?: string } = $props();

  const src = $derived(
    delivery.artifact_id ? `/v1/artifacts/${delivery.artifact_id}/content` : delivery.inline_base64 ? `data:${delivery.mime};base64,${delivery.inline_base64}` : null,
  );
  const image = $derived(delivery.mime.startsWith('image/'));
</script>

<div class="delivery">
  {#if image && src}<img {src} alt={label} />{/if}
  <div class="row">
    <span class="what num">{[label, bytes(delivery.size), delivery.artifact_id ? 'saved to Files' : null].filter(Boolean).join(' · ')}</span>
    <span class="actions">
      {#if src}<Button size="sm" icon="download" href={src} download={filename}>Download</Button>{/if}
      {#if delivery.artifact_id && filesHref}<Button size="sm" variant="ghost" href={filesHref}>Open Files</Button>{/if}
    </span>
  </div>
</div>

<style>
  .delivery {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  img {
    display: block;
    max-width: 100%;
    max-height: 480px;
    object-fit: contain;
    object-position: left top;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--surface-sunken);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2) var(--space-4);
  }

  .what {
    color: var(--text-muted);
  }

  .actions {
    display: flex;
    gap: var(--space-2);
  }
</style>
