<script lang="ts">
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';

  let { order = 'desc', ontoggle }: { order?: 'asc' | 'desc'; ontoggle?: () => void } = $props();

  const text = $derived(order === 'desc' ? 'Newest first' : 'Oldest first');
</script>

{#if ontoggle}
  <Button icon={order === 'desc' ? 'arrow-down' : 'arrow-up'} onclick={ontoggle} title="Switch to {order === 'desc' ? 'oldest' : 'newest'} first">{text}</Button>
{:else}
  <span class="order"><Icon name="arrow-down" size={14} />{text}</span>
{/if}

<style>
  .order {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    height: var(--control-h-md);
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
    white-space: nowrap;
  }
</style>
