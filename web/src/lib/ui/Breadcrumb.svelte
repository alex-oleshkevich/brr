<script lang="ts">
  import Icon from './Icon.svelte';

  let { trail, current }: { trail: { label: string; href: string }[]; current: string } = $props();
</script>

<nav aria-label="Breadcrumb">
  <ol>
    {#each trail as crumb (crumb.href)}
      <li><a href={crumb.href}>{crumb.label}</a><Icon name="chevron-right" size={14} /></li>
    {/each}
    <li aria-current="page" class="truncate">{current}</li>
  </ol>
</nav>

<style>
  ol {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    min-width: 0;
    margin: 0;
    padding: 0;
    list-style: none;
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  li {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    min-width: 0;
  }

  a {
    color: var(--text-muted);
    transition: color var(--duration-fast) var(--ease-standard);
  }

  a:hover {
    color: var(--text);
    text-decoration: underline;
  }

  [aria-current='page'] {
    display: block;
    color: var(--text-muted);
  }
</style>
