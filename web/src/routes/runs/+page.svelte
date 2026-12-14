<script lang="ts">
  import { api, unwrap } from '$lib/api/client';
  import { allProfiles, allTemplates } from '$lib/api/lists';
  import { liveQuery } from '$lib/api/live.svelte';
  import { pagedQuery } from '$lib/api/paged.svelte';
  import type { components } from '$lib/api/schema';
  import { templateNameLabel } from '$lib/config/templates';
  import { endReason } from '$lib/events/summary';
  import { urlState } from '$lib/list.svelte';
  import RetentionNote from '$lib/runs/RetentionNote.svelte';
  import RunTable from '$lib/runs/RunTable.svelte';
  import { FINAL_STATES } from '$lib/runs/runs';
  import Button from '$lib/ui/Button.svelte';
  import OrderLabel from '$lib/ui/OrderLabel.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import PagedFooter from '$lib/ui/PagedFooter.svelte';
  import Select from '$lib/ui/Select.svelte';

  type Instance = components['schemas']['Instance'];
  type EndReason = components['schemas']['EndReason'];

  const LIMIT = 50;
  const DAY_MS = 86_400_000;
  const END_REASONS: EndReason[] = [
    'stop',
    'shutdown',
    'last_tab_closed',
    'cancel',
    'queue_timeout',
    'launch_error',
    'start_timeout',
    'crashed',
    'daemon_restart',
    'evicted',
    'memory_pressure',
    'reaped',
  ];

  const view = urlState({ profile: '', template: '', reason: '', from: '', until: '' });

  const profiles = liveQuery(allProfiles, { kinds: ['profile.*'] });
  const templates = liveQuery(allTemplates, { kinds: ['template.*'] });

  const profileOptions = $derived([{ value: '', label: 'All profiles' }, ...(profiles.data ?? []).filter((p) => !p.builtin).map((p) => ({ value: p.id, label: p.name }))]);
  const templateOptions = $derived([{ value: '', label: 'All templates' }, ...(templates.data ?? []).map((t) => ({ value: t.id, label: templateNameLabel(t.name) }))]);
  const reasonOptions = [{ value: '', label: 'Any end reason' }, ...END_REASONS.map((r) => ({ value: r, label: endReason(r) }))];

  const startOfDay = (day: string) => new Date(`${day}T00:00:00`).getTime();

  const list = pagedQuery<Instance>(
    async (cursor) => {
      const out = await unwrap(
        api.GET('/v1/instances', {
          params: {
            query: {
              state: FINAL_STATES,
              limit: LIMIT,
              cursor,
              profile: view.profile || undefined,
              template: view.template || undefined,
              end_reason: (view.reason || undefined) as EndReason | undefined,
              since: view.from ? startOfDay(view.from) : undefined,
              until: view.until ? startOfDay(view.until) + DAY_MS - 1 : undefined,
            },
          },
        }),
      );
      return { items: out.instances, next: out.next_cursor };
    },
    { kinds: ['instance.state_changed'], key: (row) => row.id, moreError: "Couldn't load more runs" },
  );

  const inverted = $derived(view.from !== '' && view.until !== '' && view.from > view.until);
  const filtered = $derived(Object.values(view).some((value) => value !== ''));

  function clear() {
    view.profile = '';
    view.template = '';
    view.reason = '';
    view.from = '';
    view.until = '';
  }
</script>

<PageHeader title="Runs" description="Every browser that has finished, with the settings, Template and extensions it ran with." />

<RetentionNote />

<div class="stack">
  <div class="filters">
    <Select label="Profile" bind:value={view.profile} options={profileOptions} />
    <Select label="Template" bind:value={view.template} options={templateOptions} />
    <Select label="End reason" bind:value={view.reason} options={reasonOptions} />
    <div class="field">
      <label class="field-label" for="runs-from">From</label>
      <input class="control" id="runs-from" type="date" bind:value={view.from} max={view.until || undefined} />
    </div>
    <div class="field">
      <label class="field-label" for="runs-until">Until</label>
      <input class="control" id="runs-until" type="date" bind:value={view.until} min={view.from || undefined} />
    </div>
    <div class="order"><OrderLabel /></div>
  </div>
  {#if inverted}<p class="field-error" role="alert">"From" is after "Until", so no run can match.</p>{/if}
  <RunTable runs={inverted ? [] : list.items} loading={list.loading} error={list.error} onretry={() => list.reload()}>
    {#snippet empty()}
      {#if filtered}<Button onclick={clear}>Clear filters</Button>{/if}
    {/snippet}
  </RunTable>
  {#if list.hasMore || list.capped}
    <div class="more"><PagedFooter {list} /></div>
  {/if}
</div>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .filters {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
    align-items: end;
    gap: var(--space-3);
  }

  .order {
    display: flex;
    justify-content: flex-end;
    padding-bottom: var(--space-1);
  }

  .more {
    display: flex;
    justify-content: center;
  }
</style>
