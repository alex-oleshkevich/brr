<script lang="ts">
  import { page } from '$app/state';
  import { events } from '$lib/api/events.svelte';
  import { isActive, type NavGroup } from '$lib/nav';
  import Icon from './Icon.svelte';
  import StatusDot from './StatusDot.svelte';

  let { groups, version }: { groups: NavGroup[]; version?: string } = $props();

  // The sidebar renders twice (the column and the mobile drawer), so its ids carry the instance.
  const uid = $props.id();
  const live = $derived(events.status === 'open');
</script>

<aside>
  <div class="top">
    <a class="brand" href="/">
      <span class="logo" aria-hidden="true">b</span>
      <span class="name">brr</span>
      {#if version}<span class="version">{version}</span>{/if}
    </a>
    <StatusDot tone={live ? 'success' : 'warning'} label={live ? 'Live' : 'Reconnecting…'} />
  </div>

  <nav aria-label="Main">
    {#each groups as group, index (group.label ?? index)}
      <div class="group" role={group.label ? 'group' : undefined} aria-labelledby={group.label ? `${uid}-${group.label}` : undefined}>
        {#if group.label}<p class="heading" id="{uid}-{group.label}">{group.label}</p>{/if}
        {#each group.items as item (item.href)}
          <a class="nav-item" href={item.href} aria-current={isActive(item, page.url) ? 'page' : undefined}>
            <Icon name={item.icon} />
            <span class="truncate">{item.label}</span>
          </a>
        {/each}
      </div>
    {/each}
  </nav>
</aside>

<style>
  aside {
    display: flex;
    flex-direction: column;
    width: var(--sidebar-w);
    height: 100%;
    background: var(--bg);
    border-right: 1px solid var(--border);
  }

  .top {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    height: var(--topbar-h);
    padding: 0 var(--space-4) 0 var(--space-5);
    color: var(--text-muted);
    font-size: var(--text-xs-size);
  }

  .brand {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text);
  }

  .logo {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: var(--radius-md);
    background: var(--brand);
    color: var(--brand-fg);
    font-size: var(--text-sm-size);
    font-weight: 700;
    line-height: 1;
  }

  .name {
    font-size: var(--text-lg-size);
    line-height: var(--text-lg-line);
    font-weight: 650;
  }

  .version {
    color: var(--text-muted);
    font-size: var(--text-xs-size);
    line-height: var(--text-xs-line);
    font-variant-numeric: tabular-nums;
  }

  nav {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-1) var(--space-3) var(--space-4);
    overflow-y: auto;
    scrollbar-width: thin;
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .heading {
    padding: var(--space-1) var(--space-2) 2px;
    color: var(--text-muted);
    font-size: var(--text-xs-size);
    line-height: var(--text-xs-line);
    font-weight: 500;
  }

  .nav-item {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    height: var(--nav-item-h);
    padding: 0 var(--space-2);
    border-radius: var(--radius-md);
    color: var(--text-muted);
    font-weight: 500;
    transition:
      background-color var(--duration-fast) var(--ease-standard),
      color var(--duration-fast) var(--ease-standard);
  }

  .nav-item :global(.icon) {
    color: var(--text-muted);
    transition: color var(--duration-fast) var(--ease-standard);
  }

  .nav-item:hover {
    background: var(--surface-hover);
    color: var(--text);
  }

  .nav-item[aria-current='page'] {
    background: var(--brand-soft);
    color: var(--text);
  }

  .nav-item:hover :global(.icon),
  .nav-item[aria-current='page'] :global(.icon) {
    color: var(--brand);
  }
</style>
