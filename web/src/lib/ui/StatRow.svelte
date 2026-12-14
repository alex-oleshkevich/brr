<script lang="ts">
  import type { Snippet } from 'svelte';

  let { children }: { children: Snippet } = $props();
</script>

<div class="row">{@render children()}</div>

<style>
  .row {
    display: grid;
    grid-auto-columns: minmax(0, 1fr);
    grid-auto-flow: column;
    padding: var(--space-4) 0;
    border-top: 1px solid var(--border);
    border-bottom: 1px solid var(--border);
  }

  .row > :global(*) {
    padding: 0 var(--space-6);
  }

  .row > :global(* + *) {
    border-left: 1px solid var(--border);
  }

  .row > :global(:first-child) {
    padding-left: 0;
  }

  @media (max-width: 767px) {
    .row {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      grid-auto-flow: row;
      gap: var(--space-4) 0;
    }

    .row > :global(:nth-child(odd)) {
      padding-left: 0;
      border-left: 0;
    }
  }
</style>
