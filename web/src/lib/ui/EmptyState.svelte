<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    title,
    description,
    tone = 'neutral',
    level = 2,
    compact = false,
    action,
  }: {
    title: string;
    description?: string;
    tone?: 'neutral' | 'danger';
    // A page-level state (404, error) is the page's only heading.
    level?: 1 | 2;
    // One quiet line for a card that is only empty, not a page-level state.
    compact?: boolean;
    action?: Snippet;
  } = $props();
</script>

{#if compact}
  <p class="compact">{title}{#if description}{' '}<span>{description}</span>{/if}</p>
{:else}
  <div class="empty" class:danger={tone === 'danger'}>
    <svelte:element this={`h${level}`}>{title}</svelte:element>
    {#if description}<p>{description}</p>{/if}
    {#if action}<div class="action">{@render action()}</div>{/if}
  </div>
{/if}

<style>
  .empty {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-1);
    padding: var(--space-6) var(--space-4);
  }

  h1,
  h2 {
    color: var(--text);
    font-size: var(--text-base-size);
    line-height: var(--text-base-line);
    font-weight: 500;
    letter-spacing: 0;
  }

  .danger h1,
  .danger h2 {
    color: var(--danger);
  }

  p {
    max-width: 60ch;
    color: var(--text-muted);
  }

  p.compact {
    max-width: none;
    margin: 0;
    padding: var(--space-3) var(--space-4);
  }

  .action {
    margin-top: var(--space-3);
  }
</style>
