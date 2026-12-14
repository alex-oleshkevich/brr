<script lang="ts">
  import type { Snippet } from 'svelte';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';

  let {
    onmenu,
    onsearch,
    menuExpanded,
    title,
    context,
    children,
  }: { onmenu: () => void; onsearch: () => void; menuExpanded: boolean; title?: string; context?: string; children?: Snippet } = $props();

  const mac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform);
</script>

<header>
  <div class="menu">
    <Button variant="ghost" iconOnly icon="menu" aria-label="Open navigation" aria-expanded={menuExpanded} onclick={onmenu} />
  </div>
  {#if title}
    <p class="title">
      {#if context}<span class="context">{context}</span><span class="sep" aria-hidden="true">/</span>{/if}
      <span class="page">{title}</span>
    </p>
  {/if}
  <button type="button" class="search" onclick={onsearch} aria-keyshortcuts={mac ? 'Meta+K' : 'Control+K'}>
    <Icon name="search" />
    <span class="search-text">Search</span>
    <kbd aria-hidden="true">{mac ? '⌘' : 'Ctrl'} K</kbd>
  </button>
  <div class="actions">{@render children?.()}</div>
</header>

<style>
  header {
    position: sticky;
    top: 0;
    z-index: 10;
    display: flex;
    align-items: center;
    gap: var(--space-3);
    height: var(--topbar-h);
    padding: 0 var(--space-6);
    background: color-mix(in srgb, var(--bg) 88%, transparent);
    backdrop-filter: blur(8px);
    border-bottom: 1px solid var(--border);
  }

  .title {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
    white-space: nowrap;
  }

  .context {
    color: var(--text-muted);
  }

  .sep {
    color: var(--border-strong);
  }

  .page {
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--text);
    font-weight: 500;
  }

  .search {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: 240px;
    height: var(--control-h-md);
    margin-left: auto;
    padding: 0 var(--space-2) 0 var(--space-3);
    background: var(--surface-sunken);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    color: var(--text-muted);
    font: inherit;
    cursor: pointer;
    transition:
      border-color var(--duration-fast) var(--ease-standard),
      color var(--duration-fast) var(--ease-standard);
  }

  .search:hover {
    border-color: var(--border-strong);
    color: var(--text-muted);
  }

  .search-text {
    flex: 1;
    text-align: left;
  }

  kbd {
    padding: 0 var(--space-1);
    background: var(--surface-hover);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    font: 500 var(--text-xs-size) / 18px var(--font-sans);
  }

  .actions {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }

  @media (min-width: 1024px) {
    .menu {
      display: none;
    }
  }

  @media (max-width: 1023px) {
    header {
      padding: 0 var(--space-3);
      gap: var(--space-2);
    }
  }

  @media (max-width: 767px) {
    .search {
      width: var(--control-h-md);
      padding: 0;
      justify-content: center;
      background: none;
      border-color: transparent;
    }

    kbd {
      display: none;
    }

    .search-text {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }
  }

  @media (max-width: 479px) {
    .context,
    .sep {
      display: none;
    }
  }
</style>
