<script lang="ts">
  import type { Snippet } from 'svelte';
  import { events } from '$lib/api/events.svelte';
  import type { Tone } from '$lib/state';

  let { tone = 'neutral', dot = false, children }: { tone?: Tone; dot?: boolean; children: Snippet } = $props();

  const stale = $derived(events.status === 'reconnecting' && (tone === 'success' || tone === 'accent'));
</script>

<span class="badge badge-{tone}">
  {#if dot}<span class="dot" class:stale aria-hidden="true"></span>{/if}
  {@render children()}
</span>

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 20px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-full);
    background: var(--tone-soft);
    color: var(--tone);
    font-size: var(--text-xs-size);
    line-height: var(--text-xs-line);
    font-weight: 500;
    white-space: nowrap;
  }

  .dot {
    width: 6px;
    height: 6px;
    border-radius: var(--radius-full);
    background: currentColor;
  }

  .stale {
    opacity: 0.35;
  }

  .badge-neutral {
    --tone: var(--text-muted);
    --tone-soft: var(--surface-sunken);
  }

  .badge-accent {
    --tone: var(--brand);
    --tone-soft: var(--brand-soft);
  }

  .badge-success {
    --tone: var(--success);
    --tone-soft: var(--success-soft);
  }

  .badge-warning {
    --tone: var(--warning);
    --tone-soft: var(--warning-soft);
  }

  .badge-danger {
    --tone: var(--danger);
    --tone-soft: var(--danger-soft);
  }
</style>
