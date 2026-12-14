<script lang="ts">
  import { page } from '$app/state';
  import { everySecond } from '$lib/clock.svelte';
  import { countdown } from '$lib/events/summary';
  import Button from '$lib/ui/Button.svelte';
  import { attention, severityOf } from './attention.svelte';

  // Mounted once the session is ready, so the shared queries start with the Brr-Client header.
  attention.init();

  const DOCUMENT_PREFIX = '(1) Needs you · ';

  const first = $derived(attention.alerts[0]);
  const more = $derived(attention.alerts.length - 1);
  const waiting = $derived(first?.kind === 'human');
  // The Inbox, the Overview's health strip and the waiting browser's own live view already say it; a bar would repeat it.
  const shown = $derived(first && page.route.id !== '/inbox' && page.route.id !== '/' && page.url.pathname !== `/browsers/${first.human?.instanceId}`);

  let now = $state(Date.now());
  $effect(() => {
    if (!waiting) return;

    return everySecond((tick) => (now = tick));
  });

  // Pages set their own title; keep the prefix on whatever they set while a tab waits, and take it off after.
  $effect(() => {
    if (!waiting) return;

    const prefix = () => {
      if (!document.title.startsWith(DOCUMENT_PREFIX)) document.title = DOCUMENT_PREFIX + document.title;
    };
    prefix();
    const observer = new MutationObserver(prefix);
    observer.observe(document.head, { childList: true, characterData: true, subtree: true });

    return () => {
      observer.disconnect();
      document.title = document.title.replace(DOCUMENT_PREFIX, '');
    };
  });
</script>

{#if shown && first}
  <div class="bar tone-{severityOf(first)}" role="status">
    <span class="dot" aria-hidden="true"></span>
    <p>
      <strong>{first.title}</strong>
      {#if first.human}<span class="num"> · {countdown(first.human.deadline, now)}</span>{/if}
      {#if more > 0}<a href="/inbox">and {more} more</a>{/if}
    </p>
    <Button variant={waiting ? 'primary' : 'secondary'} size="sm" href={first.action.href}>{first.action.label}</Button>
  </div>
{/if}

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: 44px;
    padding: var(--space-2) var(--gutter);
    background: var(--tone-soft);
    border-bottom: 1px solid var(--tone-border);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  .tone-warning {
    --tone: var(--warning);
    --tone-soft: var(--warning-soft);
    --tone-border: var(--warning-border);
  }

  .tone-danger {
    --tone: var(--danger);
    --tone-soft: var(--danger-soft);
    --tone-border: var(--danger-border);
  }

  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: var(--radius-full);
    background: var(--tone);
  }

  p {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  strong {
    font-weight: 500;
  }

  a {
    margin-left: var(--space-2);
    color: var(--text);
    text-decoration: underline;
    text-underline-offset: 2px;
  }
</style>
