<script lang="ts">
  import type { Snippet } from 'svelte';
  import Skeleton from './Skeleton.svelte';

  let {
    label,
    value,
    sub,
    tone = 'neutral',
    href,
    loading = false,
    children,
  }: {
    label: string;
    value: string | null;
    sub?: string;
    tone?: 'neutral' | 'warning' | 'danger';
    href?: string;
    loading?: boolean;
    // A small action under the value, such as Refresh; only on a stat without href.
    children?: Snippet;
  } = $props();
</script>

<svelte:element this={href ? 'a' : 'div'} class="stat tone-{tone}" class:link={href} {href}>
  <span class="label">{label}</span>
  {#if loading}
    <Skeleton width="64px" height="28px" />
  {:else}
    <span class="value num" class:none={value === null}>{value ?? 'None'}</span>
  {/if}
  {#if sub && !loading}<span class="sub" title={sub}>{sub}</span>{/if}
  {@render children?.()}
</svelte:element>

<style>
  .stat {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
    color: var(--text);
    text-decoration: none;
  }

  .label {
    overflow: hidden;
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .value {
    overflow: hidden;
    font-size: var(--text-stat-size);
    line-height: var(--text-stat-line);
    font-weight: 600;
    letter-spacing: -0.02em;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-underline-offset: 4px;
    text-decoration-thickness: 1px;
  }

  .value.none {
    color: var(--text-muted);
  }

  .link:hover .value,
  .link:focus-visible .value {
    text-decoration-line: underline;
  }

  .sub {
    overflow: hidden;
    color: var(--text-muted);
    font-size: var(--text-xs-size);
    line-height: var(--text-xs-line);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tone-warning .value {
    color: var(--warning);
  }

  .tone-danger .value {
    color: var(--danger);
  }
</style>
