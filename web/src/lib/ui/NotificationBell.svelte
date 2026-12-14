<script lang="ts">
  import { clock } from '$lib/clock.svelte';
  import { relative } from '$lib/format';
  import { attention, severityOf } from '$lib/attention/attention.svelte';
  import Button from './Button.svelte';
  import EmptyState from './EmptyState.svelte';
  import { placePopover } from './popover';

  const SHOWN = 6;

  let anchor: HTMLSpanElement;
  let panel: HTMLDivElement;
  let expanded = $state(false);
  let wasOpen = false;

  const unseen = $derived(attention.unseen);
  const waiting = $derived(attention.alerts.some((a) => a.kind === 'human' && !attention.seen.has(a.key)));
  const label = $derived(unseen > 0 ? `Notifications, ${unseen} unread` : 'Notifications');

  function show() {
    panel.showPopover();
    placePopover(anchor, panel, 'end');
  }

  function close() {
    panel.hidePopover();
    anchor.querySelector('button')?.focus();
  }
</script>

<span class="anchor" bind:this={anchor}>
  <Button
    variant="ghost"
    iconOnly
    icon="bell"
    aria-label={label}
    aria-haspopup="dialog"
    aria-expanded={expanded}
    onpointerdown={() => (wasOpen = expanded)}
    onclick={() => {
      if (expanded) close();
      else if (!wasOpen) show();
      wasOpen = false;
    }}
  />
  {#if unseen > 0}<span class="pill num" class:needs-you={waiting} aria-hidden="true">{unseen}</span>{/if}
</span>

<div
  class="panel"
  popover="auto"
  role="dialog"
  tabindex="-1"
  aria-label="Notifications"
  bind:this={panel}
  ontoggle={(e) => (expanded = (e as ToggleEvent).newState === 'open')}
  onkeydown={(e) => e.key === 'Escape' && (e.preventDefault(), close())}
>
  <div class="head">
    <h2>Notifications</h2>
    {#if unseen > 0}<Button variant="ghost" size="sm" onclick={() => attention.markSeen()}>Mark all read</Button>{/if}
  </div>

  {#if attention.error && attention.alerts.length === 0}
    <EmptyState tone="danger" title="Couldn't load notifications" description={attention.error.message}>
      {#snippet action()}<Button onclick={() => attention.reload()}>Retry</Button>{/snippet}
    </EmptyState>
  {:else if attention.alerts.length === 0}
    <EmptyState compact title="You're all caught up." />
  {:else}
    <ul>
      {#each attention.alerts.slice(0, SHOWN) as alert (alert.key)}
        <li class:unread={!attention.seen.has(alert.key)}>
          <a class="entry" href={alert.action.href} onclick={() => panel.hidePopover()}>
            <span class="dot tone-{severityOf(alert)}" aria-hidden="true"></span>
            <span class="text">
              <span class="title">{alert.title}</span>
              <span class="summary">{alert.detail}</span>
            </span>
            {#if alert.at}<time class="time" datetime={new Date(alert.at).toISOString()}>{relative(alert.at, clock.now)}</time>{/if}
          </a>
        </li>
      {/each}
    </ul>
  {/if}
  <a class="foot" href="/inbox" onclick={() => panel.hidePopover()}>Open inbox{attention.alerts.length > SHOWN ? ` · ${attention.alerts.length - SHOWN} more` : ''}</a>
</div>

<style>
  .anchor {
    position: relative;
    display: inline-flex;
  }

  .pill {
    position: absolute;
    top: 0;
    right: 0;
    min-width: 16px;
    height: 16px;
    padding: 0 var(--space-1);
    border-radius: var(--radius-full);
    background: var(--brand);
    color: var(--brand-fg);
    font-size: var(--text-xs-size);
    line-height: 16px;
    font-weight: 500;
    text-align: center;
    pointer-events: none;
  }

  .pill.needs-you {
    background: var(--warning);
    color: var(--bg);
  }

  .panel {
    position: fixed;
    inset: auto;
    margin: 0;
    width: var(--toast-w);
    max-width: calc(100vw - var(--space-4));
    padding: 0;
    background: var(--surface-raised);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-1);
    opacity: 0;
    transform: translateY(4px);
    transition:
      opacity var(--duration-base) var(--ease-out),
      transform var(--duration-base) var(--ease-out);
  }

  .panel:popover-open {
    opacity: 1;
    transform: none;
  }

  @starting-style {
    .panel:popover-open {
      opacity: 0;
      transform: translateY(4px);
    }
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid var(--border);
  }

  h2 {
    font-size: var(--text-lg-size);
    line-height: var(--text-lg-line);
    letter-spacing: 0;
  }

  ul {
    max-height: 420px;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }

  li {
    border-bottom: 1px solid var(--border);
  }

  .entry {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    gap: var(--space-3);
    width: 100%;
    padding: var(--space-3) var(--space-4);
    color: var(--text);
    transition: background-color var(--duration-fast) var(--ease-out);
  }

  .entry:hover {
    background: var(--surface-hover);
  }

  .foot {
    display: block;
    padding: var(--space-3) var(--space-4);
    border-top: 1px solid var(--border);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
    font-weight: 500;
  }

  .foot:hover {
    background: var(--surface-hover);
  }

  .foot:focus-visible {
    outline-offset: -2px;
  }

  li:last-child {
    border-bottom: 0;
  }

  li.unread {
    background: var(--surface-sunken);
  }

  .entry:focus-visible {
    outline-offset: -2px;
  }

  .dot {
    width: 8px;
    height: 8px;
    margin-top: 7px;
    border-radius: var(--radius-full);
  }

  .tone-warning {
    background: var(--warning);
  }

  .tone-danger {
    background: var(--danger);
  }

  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .title {
    font-weight: 500;
  }

  .summary,
  .time {
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  .summary {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .time {
    color: var(--text-muted);
    white-space: nowrap;
  }
</style>
