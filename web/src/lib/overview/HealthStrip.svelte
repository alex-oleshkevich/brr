<script lang="ts">
  import { attention, severityOf, type Alert } from '$lib/attention/attention.svelte';
  import { everySecond } from '$lib/clock.svelte';
  import { countdown } from '$lib/events/summary';
  import Button from '$lib/ui/Button.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';

  type Row = { key: string; tone: 'warning' | 'danger'; text: string; detail?: string; action: { label: string; href: string }; human?: Alert['human'] };

  const SHOWN = 4;

  let { running, failingChecks }: { running: number; failingChecks: number } = $props();

  let now = $state(Date.now());
  $effect(() => {
    if (!attention.needsYou.length) return;

    return everySecond((tick) => (now = tick));
  });

  const rows = $derived.by<Row[]>(() => {
    const out: Row[] = attention.alerts.map((a) => ({ key: a.key, tone: severityOf(a), text: a.title, detail: a.human ? undefined : a.detail, action: a.action, human: a.human }));
    if (failingChecks > 0) {
      out.push({
        key: 'doctor',
        tone: 'danger',
        text: failingChecks === 1 ? 'One setup check fails.' : `${failingChecks} setup checks fail.`,
        action: { label: 'See checks', href: '/health' },
      });
    }

    return out;
  });
  const worst = $derived(rows.some((r) => r.tone === 'danger') ? 'danger' : 'warning');
  const more = $derived(rows.length - SHOWN);
  const calm = $derived(running === 0 ? 'brr is ready. Nothing needs you.' : `brr is running ${running} ${running === 1 ? 'browser' : 'browsers'}. Nothing needs you.`);
</script>

{#if attention.loading}
  <div class="calm" aria-busy="true"><Skeleton width="320px" height="30px" /></div>
{:else if rows.length === 0}
  <p class="calm"><span class="dot tone-success" aria-hidden="true"></span>{calm}</p>
{:else}
  <section class="strip tone-{worst}" aria-label="Needs you">
    <ul>
      {#each rows.slice(0, SHOWN) as row, index (row.key)}
        <li class:lead={index === 0}>
          <span class="dot tone-{row.tone}" aria-hidden="true"></span>
          <p class="text">
            <span class="sentence">{row.text}</span>
            {#if row.human}<span class="meta num">{countdown(row.human.deadline, now)}</span>{:else if row.detail}<span class="meta">{row.detail}</span>{/if}
          </p>
          <Button size="sm" variant={index === 0 ? 'primary' : 'secondary'} href={row.action.href}>{row.action.label}</Button>
        </li>
      {/each}
    </ul>
    {#if more > 0}<a class="more" href="/inbox">{more} more in your inbox</a>{/if}
  </section>
{/if}

<style>
  .calm {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    font-size: var(--text-health-size);
    line-height: var(--text-health-line);
    font-weight: 500;
    letter-spacing: -0.01em;
  }

  .strip {
    padding: var(--space-2) var(--space-4);
    background: var(--tone-soft);
    border: 1px solid var(--tone-border);
    border-radius: var(--radius-lg);
  }

  .strip.tone-warning {
    --tone-soft: var(--warning-soft);
    --tone-border: var(--warning-border);
  }

  .strip.tone-danger {
    --tone-soft: var(--danger-soft);
    --tone-border: var(--danger-border);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) 0;
  }

  li + li {
    border-top: 1px solid var(--tone-border);
  }

  .text {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 var(--space-3);
    min-width: 0;
  }

  .sentence {
    font-weight: 500;
  }

  .lead .sentence {
    font-size: var(--text-health-size);
    line-height: var(--text-health-line);
    letter-spacing: -0.01em;
  }

  .meta {
    min-width: 0;
    overflow: hidden;
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: var(--radius-full);
  }

  .lead .dot {
    width: 10px;
    height: 10px;
  }

  .tone-success {
    background: var(--success);
  }

  .dot.tone-warning {
    background: var(--warning);
  }

  .dot.tone-danger {
    background: var(--danger);
  }

  .more {
    display: inline-block;
    padding: var(--space-2) 0 var(--space-1) calc(10px + var(--space-3));
    color: var(--text);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  @media (max-width: 639px) {
    .calm,
    .lead .sentence {
      font-size: var(--text-lg-size);
      line-height: var(--text-lg-line);
    }

    li {
      grid-template-columns: auto minmax(0, 1fr);
    }

    li > :global(.btn) {
      grid-column: 2;
      justify-self: start;
    }
  }
</style>
