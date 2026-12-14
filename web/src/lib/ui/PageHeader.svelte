<script lang="ts">
  import type { Snippet } from 'svelte';
  import Breadcrumb from './Breadcrumb.svelte';

  let {
    title,
    description,
    breadcrumb,
    actions,
    badge,
    tabs,
  }: {
    title: string;
    description?: string;
    breadcrumb?: { label: string; href: string }[];
    actions?: Snippet;
    badge?: Snippet;
    // Views of one page are links, so each has its own address and survives a reload.
    tabs?: { label: string; href: string; current: boolean; count?: number }[];
  } = $props();
</script>

<svelte:head><title>{title} · brr</title></svelte:head>

<header>
  <div class="text">
    {#if breadcrumb?.length}<Breadcrumb trail={breadcrumb} current={title} />{/if}
    <div class="title">
      <h1>{title}</h1>
      {@render badge?.()}
    </div>
    {#if description}<p>{description}</p>{/if}
  </div>
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
</header>

{#if tabs}
  <nav class="tabs" aria-label="{title} views">
    {#each tabs as item (item.href)}
      <a href={item.href} aria-current={item.current ? 'page' : undefined}>
        {item.label}{#if item.count !== undefined}<span class="count num">{item.count}</span>{/if}
      </a>
    {/each}
  </nav>
{/if}

<style>
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: var(--space-3) var(--space-4);
    margin-bottom: var(--space-6);
  }

  .text {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
    max-width: 72ch;
  }

  .title {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  h1 {
    font-size: var(--text-xl-size);
    line-height: var(--text-xl-line);
    letter-spacing: -0.01em;
  }

  p {
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  header:has(+ .tabs) {
    margin-bottom: var(--space-4);
  }

  .tabs {
    display: flex;
    gap: var(--space-6);
    margin-bottom: var(--space-6);
    overflow-x: auto;
    border-bottom: 1px solid var(--border);
    scrollbar-width: none;
  }

  .tabs a {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: var(--space-2);
    height: 40px;
    color: var(--text-muted);
    font-weight: 500;
    transition: color var(--duration-fast) var(--ease-out);
  }

  .tabs a:hover {
    color: var(--text);
  }

  .tabs a[aria-current='page'] {
    color: var(--text);
    box-shadow: inset 0 -2px var(--brand);
  }

  .tabs a:focus-visible {
    outline-offset: -2px;
  }

  .count {
    color: var(--text-muted);
    font-weight: 400;
  }

  .actions {
    align-self: flex-start;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
