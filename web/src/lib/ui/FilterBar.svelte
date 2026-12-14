<script lang="ts">
  import type { Snippet } from 'svelte';
  import { count } from '$lib/format';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';

  let {
    query = $bindable(''),
    label,
    placeholder,
    shown,
    total,
    noun,
    plural = `${noun}s`,
    filtered = false,
    onclear,
    children,
    actions,
  }: {
    query?: string;
    label: string;
    placeholder: string;
    shown: number;
    total: number;
    noun: string;
    plural?: string;
    filtered?: boolean;
    onclear?: () => void;
    children?: Snippet;
    // Buttons that act on the whole list (Refresh, Copy), kept beside the count rather than among the filters.
    actions?: Snippet;
  } = $props();

  const uid = $props.id();
  const nouns = (n: number) => (n === 1 ? noun : plural);
  const summary = $derived(filtered ? `${count(shown)} of ${count(total)} ${nouns(total)}` : `${count(total)} ${nouns(total)}`);
</script>

<div class="bar" role="search" aria-label={label}>
  <div class="search">
    <label class="sr-only" for="filter-{uid}">{label}</label>
    <span class="icon"><Icon name="search" /></span>
    <input class="control" id="filter-{uid}" type="search" {placeholder} autocomplete="off" bind:value={query} />
  </div>
  {#if children}<div class="filters">{@render children()}</div>{/if}
  <div class="end">
    {#if filtered && onclear}<Button variant="ghost" size="sm" icon="x" onclick={onclear}>Clear filters</Button>{/if}
    <p class="summary" role="status">{summary}</p>
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  </div>
</div>

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
    margin-bottom: var(--space-3);
  }

  .search {
    position: relative;
    flex: 0 1 280px;
    min-width: 200px;
  }

  .icon {
    position: absolute;
    top: 50%;
    left: var(--space-3);
    display: flex;
    transform: translateY(-50%);
    color: var(--text-muted);
    pointer-events: none;
  }

  .search input {
    padding-left: calc(var(--space-3) + 16px + var(--space-2));
  }

  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .filters > :global(*) {
    min-width: 150px;
  }

  .end {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin-left: auto;
  }

  .actions {
    display: flex;
    gap: var(--space-1);
  }

  .summary {
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }

  @media (max-width: 639px) {
    .search {
      flex: 1 1 100%;
    }

    .filters {
      flex: 1 1 100%;
    }

    .filters > :global(*) {
      flex: 1 1 140px;
      min-width: 0;
    }

    .end {
      width: 100%;
      justify-content: space-between;
      margin-left: 0;
    }
  }
</style>
