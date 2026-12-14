<script lang="ts">
  import { api, unwrap } from '$lib/api/client';
  import { solveCaptcha } from '$lib/instances/actions';
  import { ALERT_KINDS, attention, dismissible, severityOf, type Alert, type NeedsYou } from '$lib/attention/attention.svelte';
  import { clock, everySecond } from '$lib/clock.svelte';
  import { countdown } from '$lib/events/summary';
  import { relative } from '$lib/format';
  import Badge from '$lib/ui/Badge.svelte';
  import Button from '$lib/ui/Button.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';
  import { toast } from '$lib/ui/toast.svelte';

  const waiting = $derived(attention.alerts.filter((a) => a.human));
  const alerts = $derived(attention.alerts.filter((a) => !a.human));
  const captchaKey = $derived(attention.captcha?.data?.api_key?.set === true);
  const total = $derived(attention.alerts.length);

  let busy = $state<string | null>(null);
  let now = $state(Date.now());
  $effect(() => {
    if (!waiting.length) return;

    return everySecond((tick) => (now = tick));
  });

  async function done(n: NeedsYou) {
    busy = `done:${n.tabId}`;
    try {
      await unwrap(api.POST('/v1/tabs/{tab_id}/human-done', { params: { path: { tab_id: n.tabId } }, body: {} }));
      toast.success(`Handed back to ${n.agent}`);
    } catch (e) {
      toast.apiError(e, "Couldn't mark the step as done");
    } finally {
      busy = null;
    }
  }

  async function solve(n: NeedsYou) {
    busy = `solve:${n.tabId}`;
    await solveCaptcha(n.tabId, n.agent);
    busy = null;
  }
</script>

<PageHeader title="Inbox" description={attention.loading ? undefined : total === 0 ? 'Nothing needs you' : `${total} ${total === 1 ? 'item needs' : 'items need'} you`} />

{#snippet when(alert: Alert)}
  {#if alert.at}<time class="num" datetime={new Date(alert.at).toISOString()}>{relative(alert.at, clock.now)}</time>{/if}
{/snippet}

{#if attention.loading}
  <div class="skeletons" aria-busy="true">
    {#each { length: 3 } as _, i (i)}<Skeleton height="64px" radius="var(--radius-lg)" />{/each}
  </div>
{:else if attention.error && total === 0}
  <EmptyState tone="danger" title="Couldn't load the inbox" description={attention.error.message}>
    {#snippet action()}<Button onclick={() => attention.reload()}>Retry</Button>{/snippet}
  </EmptyState>
{:else if total === 0}
  <EmptyState title="Nothing needs you." description="Tabs that wait for a person, failures and alerts show up here." />
{:else}
  {#if waiting.length}
    <section class="group" aria-labelledby="waiting-title">
      <h2 id="waiting-title">Waiting for you <span class="count num">{waiting.length}</span></h2>
      <ul class="list">
        {#each waiting as alert (alert.key)}
          {@const n = alert.human!}
          <li class="item">
            <span class="dot tone-warning" aria-hidden="true"></span>
            <div class="body">
              <p class="title">{alert.title}</p>
              <p class="detail"><span class="truncate" title={n.url}>{n.url}</span></p>
            </div>
            <Badge tone="warning"><span class="num">{countdown(n.deadline, now)}</span></Badge>
            <div class="actions">
              {#if n.reason === 'captcha' && captchaKey}
                <Button size="sm" loading={busy === `solve:${n.tabId}`} onclick={() => solve(n)}>Solve with provider</Button>
              {/if}
              <Button size="sm" loading={busy === `done:${n.tabId}`} onclick={() => done(n)}>Done</Button>
              <Button size="sm" variant="primary" href={alert.action.href}>Take control</Button>
            </div>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  {#if alerts.length}
    <section class="group" aria-labelledby="alerts-title">
      <h2 id="alerts-title">Alerts <span class="count num">{alerts.length}</span></h2>
      <ul class="list">
        {#each alerts as alert (alert.key)}
          {@const kind = ALERT_KINDS[alert.kind]}
          <li class="item">
            <span class="dot tone-{severityOf(alert)}" aria-hidden="true"></span>
            <div class="body">
              <p class="title">{alert.title}</p>
              <p class="detail"><span class="truncate" title={alert.detail}>{alert.detail}</span></p>
              <p class="clears">{kind.clears}</p>
            </div>
            <div class="meta">
              <Badge tone={severityOf(alert)}>{kind.label}</Badge>
              {@render when(alert)}
            </div>
            <div class="actions">
              {#if dismissible(alert)}<Button size="sm" variant="ghost" aria-label="Dismiss: {alert.title}" onclick={() => attention.dismiss(alert)}>Dismiss</Button>{/if}
              <Button size="sm" href={alert.action.href}>{alert.action.label}</Button>
            </div>
          </li>
        {/each}
      </ul>
    </section>
  {/if}
{/if}

<style>
  .skeletons,
  .group + .group {
    margin-top: var(--space-8);
  }

  .skeletons {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    margin-top: 0;
  }

  h2 {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    margin-bottom: var(--space-3);
    font-size: var(--text-lg-size);
    line-height: var(--text-lg-line);
  }

  .count {
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    font-weight: 400;
  }

  .list {
    margin: 0;
    padding: 0;
    list-style: none;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
  }

  .item {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto auto;
    align-items: center;
    gap: var(--space-2) var(--space-4);
    padding: var(--space-4);
  }

  .item + .item {
    border-top: 1px solid var(--border);
  }

  .dot {
    align-self: start;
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

  .body {
    min-width: 0;
  }

  .title {
    font-weight: 500;
  }

  .detail,
  .clears {
    display: flex;
    min-width: 0;
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  .clears {
    color: var(--text-muted);
    font-size: var(--text-xs-size);
    line-height: var(--text-xs-line);
  }

  .meta {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: var(--space-1);
    color: var(--text-muted);
    font-size: var(--text-xs-size);
    line-height: var(--text-xs-line);
  }

  .actions {
    display: flex;
    gap: var(--space-2);
  }

  @media (max-width: 767px) {
    .item {
      grid-template-columns: auto minmax(0, 1fr) auto;
    }

    .actions {
      grid-column: 2 / -1;
      flex-wrap: wrap;
    }
  }
</style>
