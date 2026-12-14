<script lang="ts">
  import { onMount } from 'svelte';
  import { ApiError, api, unwrap } from '$lib/api/client';
  import { liveQuery } from '$lib/api/live.svelte';
  import type { components } from '$lib/api/schema';
  import { capacity } from '$lib/capacity.svelte';
  import { bytes, shortId } from '$lib/format';
  import { urlState } from '$lib/list.svelte';
  import LogViewer from '$lib/logs/LogViewer.svelte';
  import { settingsHref } from '$lib/settings/sections';
  import Button from '$lib/ui/Button.svelte';
  import Card from '$lib/ui/Card.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import KeyValue from '$lib/ui/KeyValue.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';
  import StatusDot from '$lib/ui/StatusDot.svelte';

  type Check = components['schemas']['Check'];
  type Instance = components['schemas']['Instance'];

  const MB = 1024 * 1024;
  const RECENT_BROWSERS = 50;
  const DAEMON = '';
  const CHECK_LABELS: Record<string, string> = {
    data_dir: 'Data folder',
    config_dir: 'Settings folder',
    listen: 'Network port',
    keyring: 'Saved-secrets key',
    xvfb: 'Hidden display support',
    display: 'Desktop display',
    dev_shm: 'Shared memory',
    user_namespaces: 'Browser sandbox',
    chromium_build: 'Browser version',
    disk_floor: 'Free disk space',
    docker: 'Docker',
    xz: 'Archive support',
  };
  const STATUS_TONES = { ok: 'success', warn: 'warning', fail: 'danger' } as const;
  const MODE_LABELS = { fixed: 'Fixed limits', adaptive: 'Adaptive: free memory and load decide' } as Record<string, string>;

  const view = urlState({ log: DAEMON, tail: '64' });

  const browsers = liveQuery(
    async () => (await unwrap(api.GET('/v1/instances', { params: { query: { limit: RECENT_BROWSERS } } }))).instances,
    { kinds: ['instance.state_changed'] },
  );

  let checks = $state<Check[] | null>(null);
  let doctorError = $state<ApiError | null>(null);
  let doctorLoading = $state(false);

  async function runDoctor() {
    doctorLoading = true;
    try {
      checks = (await unwrap(api.GET('/v1/system/doctor'))).checks;
      doctorError = null;
    } catch (e) {
      doctorError = e instanceof ApiError ? e : new ApiError(0, 'Unreachable', String(e), {});
    } finally {
      doctorLoading = false;
    }
  }

  onMount(() => void runDoctor());

  const checkLabel = (name: string) => CHECK_LABELS[name] ?? name.replaceAll('_', ' ').replace(/^./, (c) => c.toUpperCase());
  const failing = $derived(checks?.filter((c) => c.status === 'fail').length ?? 0);
  const warning = $derived(checks?.filter((c) => c.status === 'warn').length ?? 0);
  const verdict = $derived(
    !checks ? null : failing ? `${failing} of ${checks.length} checks fail` : warning ? `${warning} of ${checks.length} checks warn` : `All ${checks.length} checks pass`,
  );

  const system = $derived.by(() => {
    const i = capacity.info;
    if (!i) return [];
    return [
      { label: 'Version', value: i.version },
      { label: 'Free memory', value: `${bytes(i.mem_available_mb * MB)} of ${bytes(i.mem_total_mb * MB)}` },
      { label: 'Load per CPU', value: `${i.load_per_core.toFixed(2)} on ${i.logical_cpus} CPUs` },
      { label: 'Browsers running', value: i.hosts_max ? `${i.browsers_running} here, ${i.hosts_running} on hosts` : String(i.browsers_running) },
      { label: 'Data folder', value: i.data_dir, mono: true, copy: true },
      { label: 'Config file', value: i.config_path, mono: true, copy: true },
    ];
  });

  const inputs = $derived.by(() => {
    const l = capacity.limits;
    if (!l) return [];
    const engines = l.max_instances_per_engine;
    const adaptive = l.mode === 'adaptive';
    return [
      { label: 'Mode', value: MODE_LABELS[l.mode] ?? l.mode },
      { label: 'Browsers', value: `${l.max_instances} at most · Chromium ${engines.chromium}, Camoufox ${engines.camoufox}` },
      { label: 'Tabs', value: `${l.max_tabs_per_instance} per browser, ${l.max_tabs_total} in all` },
      ...(adaptive
        ? [
            { label: 'Keep free', value: `${bytes(l.adaptive.min_free_ram_mb * MB)} of memory` },
            { label: 'Load limit', value: `${l.adaptive.max_load_per_core} per CPU` },
            {
              label: 'Memory per new browser',
              value: `Headless ${bytes(l.adaptive.reserve_mb.chromium_headless * MB)}, with display ${bytes(l.adaptive.reserve_mb.chromium_display * MB)}, Camoufox ${bytes(l.adaptive.reserve_mb.camoufox * MB)}`,
            },
          ]
        : []),
    ];
  });

  const browserLabel = (b: Instance) => `${b.profile_name ?? 'Attached browser'} · ${b.state} · ${shortId(b.id)}`;
  const logOptions = $derived.by(() => {
    const list = browsers.data ?? [];
    const options = list.map((b) => ({ value: b.id, label: browserLabel(b) }));
    if (view.log && !list.some((b) => b.id === view.log)) options.unshift({ value: view.log, label: `Browser ${shortId(view.log)}` });
    return [
      { value: DAEMON, label: 'The brr daemon' },
      ...(options.length ? [{ group: 'Browsers', options }] : []),
    ];
  });
</script>

<PageHeader title="Health" description="Setup checks, what this machine has to give, and the logs to read when something goes wrong.">
  {#snippet actions()}
    <Button href="/metrics" target="_blank" rel="noopener" icon="external">Metrics</Button>
  {/snippet}
</PageHeader>

<div class="stack">
  <Card title="Setup checks" description={verdict ?? undefined}>
    {#snippet actions()}<Button size="sm" loading={doctorLoading && checks !== null} onclick={runDoctor}>Run again</Button>{/snippet}
    {#if doctorError && !checks}
      <EmptyState tone="danger" title="Couldn't run the checks" description={doctorError.message}>
        {#snippet action()}<Button onclick={runDoctor}>Retry</Button>{/snippet}
      </EmptyState>
    {:else if !checks}
      <div aria-busy="true" class="lines"><Skeleton height="20px" /><Skeleton height="20px" /><Skeleton height="20px" /></div>
    {:else}
      <ul class="checks">
        {#each checks.toSorted((a, b) => Number(a.status === 'ok') - Number(b.status === 'ok')) as check (check.name)}
          <li>
            <StatusDot tone={STATUS_TONES[check.status]} label={checkLabel(check.name)} />
            <span class="detail">{check.detail}</span>
          </li>
        {/each}
      </ul>
    {/if}
  </Card>

  <div class="pair">
    <Card title="This machine">
      {#if capacity.error && !capacity.info}
        <EmptyState tone="danger" title="Couldn't load system info" description={capacity.error.message}>
          {#snippet action()}<Button onclick={() => capacity.reload()}>Retry</Button>{/snippet}
        </EmptyState>
      {:else if !capacity.info}
        <div aria-busy="true" class="lines"><Skeleton height="20px" /><Skeleton height="20px" /><Skeleton height="20px" /></div>
      {:else}
        <KeyValue items={system} />
      {/if}
    </Card>

    <Card title="Capacity" description="What brr weighs before it starts another browser.">
      {#snippet actions()}<Button variant="ghost" size="sm" href={settingsHref('capacity')}>Change</Button>{/snippet}
      {#if capacity.error && !capacity.limits}
        <EmptyState tone="danger" title="Couldn't load the limits" description={capacity.error.message}>
          {#snippet action()}<Button onclick={() => capacity.reload()}>Retry</Button>{/snippet}
        </EmptyState>
      {:else if !capacity.limits}
        <div aria-busy="true" class="lines"><Skeleton height="20px" /><Skeleton height="20px" /><Skeleton height="20px" /></div>
      {:else}
        <KeyValue items={inputs} />
      {/if}
    </Card>
  </div>

  <Card title="Logs" id="logs">
    <div class="lines">
      <div class="source"><Select label="Log" bind:value={view.log} options={logOptions} /></div>
      <LogViewer instanceId={view.log || undefined} bind:maxKb={view.tail} />
    </div>
  </Card>
</div>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  .pair {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-6);
    align-items: start;
  }

  .lines {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  .source {
    width: min(420px, 100%);
  }

  .checks {
    display: flex;
    flex-direction: column;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .checks li {
    display: grid;
    grid-template-columns: 200px minmax(0, 1fr);
    gap: var(--space-4);
    align-items: baseline;
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--border);
  }

  .checks li:last-child {
    border-bottom: 0;
  }

  .detail {
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
    overflow-wrap: anywhere;
  }

  @media (max-width: 1023px) {
    .pair {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  @media (max-width: 639px) {
    .checks li {
      grid-template-columns: minmax(0, 1fr);
      gap: var(--space-1);
    }
  }
</style>
