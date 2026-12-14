<script lang="ts">
  import { ApiError, api, unwrap } from '$lib/api/client';
  import { allProfiles } from '$lib/api/lists';
  import { liveQuery } from '$lib/api/live.svelte';
  import type { components } from '$lib/api/schema';
  import { clock } from '$lib/clock.svelte';
  import { absolute, bytes, count, relative } from '$lib/format';
  import { byNumber, byText, sortRows, urlState } from '$lib/list.svelte';
  import { settingsHref } from '$lib/settings/sections';
  import CleanDialog from '$lib/storage/CleanDialog.svelte';
  import RestoreDialog from '$lib/storage/RestoreDialog.svelte';
  import Badge from '$lib/ui/Badge.svelte';
  import Button from '$lib/ui/Button.svelte';
  import Card from '$lib/ui/Card.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import KeyValue from '$lib/ui/KeyValue.svelte';
  import Menu from '$lib/ui/Menu.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import Progress from '$lib/ui/Progress.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';
  import Stat from '$lib/ui/Stat.svelte';
  import StatRow from '$lib/ui/StatRow.svelte';
  import StatusDot from '$lib/ui/StatusDot.svelte';
  import Table from '$lib/ui/Table.svelte';
  import Tabs from '$lib/ui/Tabs.svelte';
  import { confirm } from '$lib/ui/confirm.svelte';
  import { toast } from '$lib/ui/toast.svelte';

  type Backup = components['schemas']['Backup'];
  type Backend = components['schemas']['BackendOutput'];
  type Row = { key: string; name: string; bytes: number; count?: number };

  const FILE_KINDS = ['artifact.*', 'download.completed', 'download.cancelled', 'retention.sweep_completed'];
  const KIND_LABELS: Record<string, string> = {
    download: 'Downloads',
    screenshot: 'Screenshots',
    pdf: 'PDFs',
    mhtml: 'MHTML',
    har: 'HAR',
    html: 'HTML',
    markdown: 'Markdown',
  };
  const BACKEND_LABELS: Record<Backend['backend'], string> = { local: 'Local disk', s3: 'S3-compatible', r2: 'Cloudflare R2' };
  const STORED_IN: Record<string, string> = { local: 'This computer', s3: 'S3 storage', r2: 'Cloudflare R2' };
  const USAGE_TABS = [
    { id: 'profiles', label: 'Profiles' },
    { id: 'builds', label: 'Browser versions' },
    { id: 'extensions', label: 'Extensions' },
    { id: 'artifacts', label: 'Files' },
  ];
  const USAGE_EMPTY: Record<string, string> = {
    profiles: 'No profile data yet',
    builds: 'No browser versions installed',
    extensions: 'No extensions installed',
    artifacts: 'No files stored',
  };
  const GB = 1024 ** 3;
  const WARN = 1.25;

  const view = urlState({ usage: 'profiles', bsort: '-created' });

  const usage = liveQuery(() => unwrap(api.GET('/v1/storage/usage')), { kinds: [...FILE_KINDS, 'build.*', 'extension.*', 'backup.*'] });
  const backend = liveQuery(() => unwrap(api.GET('/v1/storage/backend')), { kinds: ['settings.changed'] });
  const backups = liveQuery(async () => (await unwrap(api.GET('/v1/backups'))).backups, { kinds: ['backup.*', 'profile.*'] });
  const retention = liveQuery(() => unwrap(api.GET('/v1/retention')), { kinds: ['settings.changed'] });
  const profiles = liveQuery(allProfiles, { kinds: ['profile.*'] });

  let cleaning = $state(false);
  let restoring = $state<Backup | null>(null);
  let testing = $state(false);
  let tested = $state<{ ok: true; ms: number } | { ok: false; message: string } | null>(null);

  const liveNames = $derived(new Set((profiles.data ?? []).map((p) => p.name)));

  const panels = $derived.by<Record<string, Row[]>>(() => {
    const u = usage.data;
    const sorted = (rows: Row[]) => rows.sort((a, b) => b.bytes - a.bytes);
    return {
      profiles: sorted((u?.profiles ?? []).map((r) => ({ key: r.profile_id, name: r.name, bytes: r.bytes }))),
      builds: sorted((u?.builds ?? []).map((r) => ({ key: r.build_id, name: r.label, bytes: r.bytes }))),
      extensions: sorted((u?.extensions ?? []).map((r) => ({ key: r.extension_id, name: r.name, bytes: r.bytes }))),
      artifacts: sorted((u?.artifacts ?? []).map((r) => ({ key: r.kind, name: KIND_LABELS[r.kind] ?? r.kind, bytes: r.bytes, count: r.count }))),
    };
  });
  const total = $derived(usage.data ? Object.values(panels).reduce((sum, rows) => sum + rows.reduce((n, r) => n + r.bytes, 0), 0) : null);
  const usageRows = $derived(usage.data ? panels[view.usage] : undefined);
  const largest = $derived(Math.max(1, ...(usageRows ?? []).map((r) => r.bytes)));
  const usageColumns = $derived(
    view.usage === 'artifacts'
      ? [
          { key: 'name', label: 'Type', width: '30%' },
          { key: 'count', label: 'Count', width: '15%', align: 'right' as const },
          { key: 'size', label: 'Size', width: '15%', align: 'right' as const },
          { key: 'share', label: 'Share', priority: 2 as const },
        ]
      : [
          { key: 'name', label: 'Name', width: '45%' },
          { key: 'size', label: 'Size', width: '15%', align: 'right' as const },
          { key: 'share', label: 'Share', priority: 2 as const },
        ],
  );

  const disk = $derived.by(() => {
    const u = usage.data;
    if (!u) return null;
    const tone = u.free_bytes < u.floor_bytes ? ('danger' as const) : u.free_bytes < u.floor_bytes * WARN ? ('warning' as const) : ('neutral' as const);
    return { value: bytes(u.free_bytes), sub: `brr keeps ${bytes(u.floor_bytes)} free`, tone };
  });
  const backupBytes = $derived((backups.data ?? []).reduce((n, b) => n + b.size_bytes, 0));

  const backupCompares = {
    profile: byText((b: Backup) => b.profile_name),
    created: byNumber((b: Backup) => b.created_at),
    size: byNumber((b: Backup) => b.size_bytes),
  };
  const backupRows = $derived(backups.data && sortRows(backups.data, view.bsort, backupCompares));

  const backendItems = $derived.by(() => {
    const b = backend.data;
    if (!b) return [];
    if (b.backend === 'local') return [{ label: 'Location', value: b.local_root, mono: true, copy: true }];
    return [
      { label: 'Endpoint', value: b.endpoint ?? (b.r2_account_id ? `https://${b.r2_account_id}.r2.cloudflarestorage.com` : null), mono: true },
      { label: 'Bucket', value: b.bucket ?? null },
      ...(b.region ? [{ label: 'Region', value: b.region }] : []),
      { label: 'Access key ID', value: b.access_key_id ?? null, mono: true },
    ];
  });

  const rules = $derived.by(() => {
    const r = retention.data;
    if (!r) return [];
    return [
      { label: 'Saved files', value: `Kept ${count(r.artifacts_max_age_days)} days, ${count(r.artifacts_max_total_gb)} GB at most` },
      { label: 'Downloads', value: `Up to ${count(r.download_max_mb)} MB each` },
      { label: 'Free disk', value: `Saving stops below ${count(r.free_disk_floor_gb)} GB` },
      { label: 'Unused versions and extensions', value: `Removed after ${count(r.unused_days)} days` },
      { label: 'History and activity', value: `Kept ${count(r.events_days)} days` },
    ];
  });

  async function test() {
    const b = backend.data;
    if (!b) return;
    testing = true;
    tested = null;
    try {
      const out = await unwrap(
        api.POST('/v1/storage/backend/test', {
          body: {
            backend: b.backend,
            endpoint: b.endpoint,
            region: b.region,
            bucket: b.bucket,
            access_key_id: b.access_key_id,
            path_style: b.path_style,
            r2_account_id: b.r2_account_id,
            public_endpoint: b.public_endpoint,
          },
        }),
      );
      tested = { ok: true, ms: out.elapsed_ms };
    } catch (e) {
      if (e instanceof ApiError && e.code === 'StorageUnavailable') tested = { ok: false, message: e.message.replace(/^storage backend unavailable: /, '') };
      else toast.apiError(e, "Couldn't test the connection");
    } finally {
      testing = false;
    }
  }

  async function removeBackup(b: Backup) {
    const ok = await confirm({
      title: `Delete the ${b.profile_name} backup?`,
      description: `The ${bytes(b.size_bytes)} backup from ${absolute(b.created_at)} is deleted from storage. This can't be undone.`,
      confirmLabel: 'Delete backup',
      tone: 'danger',
      typeToConfirm: 'delete',
    });
    if (!ok) return;
    try {
      await unwrap(api.DELETE('/v1/backups/{backup_id}', { params: { path: { backup_id: b.id } } }));
      toast.success('Backup deleted');
      backups.reload();
      usage.reload();
    } catch (e) {
      toast.apiError(e, "Couldn't delete the backup");
    }
  }

  function swept() {
    backups.reload();
    usage.reload();
  }

  const backupColumns = [
    { key: 'profile', label: 'Profile', sortable: true },
    { key: 'created', label: 'Backed up', width: '20%', sortable: true, descFirst: true },
    { key: 'size', label: 'Size', width: '13%', align: 'right' as const, sortable: true, descFirst: true },
    { key: 'where', label: 'Stored in', width: '20%', priority: 2 as const },
    { key: 'actions', label: 'Actions', width: '48px', srOnly: true },
  ];
</script>

<PageHeader title="Storage" description="What brr keeps on disk, where files and backups go, and what gets cleaned up.">
  {#snippet actions()}
    <Button href={settingsHref('storage')}>Storage settings</Button>
    <Button variant="primary" onclick={() => (cleaning = true)}>Clean now…</Button>
  {/snippet}
</PageHeader>

<div class="stack">
  {#if usage.error && !usage.data}
    <EmptyState tone="danger" title="Couldn't load disk use" description={usage.error.message}>
      {#snippet action()}<Button onclick={() => usage.reload()}>Retry</Button>{/snippet}
    </EmptyState>
  {:else}
    <StatRow>
      <Stat label="Free disk" value={disk?.value ?? null} sub={disk?.sub} tone={disk?.tone} loading={!usage.data} />
      <Stat label="Used by brr" value={total === null ? null : bytes(total)} sub="Profiles, browsers, extensions and files" loading={!usage.data} />
      <Stat label="Backups" value={backups.data ? count(backups.data.length) : null} sub={backups.data?.length ? `${bytes(backupBytes)} in all` : 'None yet'} loading={!backups.data && !backups.error} />
      <Stat
        label="Backend"
        value={backend.data ? BACKEND_LABELS[backend.data.backend] : null}
        sub={backend.data?.error ? 'Not reachable' : undefined}
        tone={backend.data?.error ? 'danger' : 'neutral'}
        loading={!backend.data && !backend.error}
      />
    </StatRow>
  {/if}

  <Card title="Disk use" flush>
    {#snippet actions()}{#if total !== null}<span class="total num">{bytes(total)}</span>{/if}{/snippet}
    <div class="usage">
      <Tabs items={USAGE_TABS} bind:value={view.usage} label="Disk use by" idPrefix="usage" />
    </div>
    <div role="tabpanel" id="usage-panel-{view.usage}" aria-labelledby="usage-tab-{view.usage}">
      <Table
        caption="Disk use"
        columns={usageColumns}
        rows={usageRows}
        key={(row: Row) => row.key}
        loading={usage.loading && !usage.data}
        error={usage.data ? null : usage.error}
        onretry={() => usage.reload()}
        empty={{ title: USAGE_EMPTY[view.usage], compact: true }}
        flush
      >
        {#snippet row(r: Row)}
          <td class="truncate" title={r.name}>{r.name}</td>
          {#if view.usage === 'artifacts'}<td class="num right">{count(r.count ?? 0)}</td>{/if}
          <td class="num right">{bytes(r.bytes)}</td>
          <td><div class="share"><Progress value={(r.bytes / largest) * 100} label="{r.name} share" /></div></td>
        {/snippet}
      </Table>
    </div>
  </Card>

  <div class="pair">
    <Card title="Backend" description="Where saved files and profile backups go. Profile data always stays on this computer.">
      {#if backend.error && !backend.data}
        <EmptyState tone="danger" title="Couldn't load the storage backend" description={backend.error.message}>
          {#snippet action()}<Button onclick={() => backend.reload()}>Retry</Button>{/snippet}
        </EmptyState>
      {:else if !backend.data}
        <div aria-busy="true" class="lines"><Skeleton width="40%" height="20px" /><Skeleton height="48px" /></div>
      {:else}
        <div class="lines">
          <p class="headline">
            <StatusDot tone={backend.data.error ? 'danger' : 'success'} label={BACKEND_LABELS[backend.data.backend]} />
          </p>
          {#if backend.data.error}<p class="failure" title={backend.data.error}>{backend.data.error}</p>{/if}
          <KeyValue items={backendItems} />
          {#if tested}
            <div class="result" role="status">
              {#if tested.ok}
                <StatusDot tone="success" label="Connected in {tested.ms} ms" />
              {:else}
                <p class="failure">Couldn't connect: {tested.message}</p>
              {/if}
            </div>
          {/if}
          <div class="buttons">
            <Button loading={testing} onclick={test}>Test connection</Button>
            <Button variant="ghost" href={settingsHref('storage')}>Change backend</Button>
          </div>
        </div>
      {/if}
    </Card>

    <Card title="Cleanup rules" description="brr sweeps on a schedule. Clean now shows what is past these rules before it deletes anything.">
      {#if retention.error && !retention.data}
        <EmptyState tone="danger" title="Couldn't load the cleanup rules" description={retention.error.message}>
          {#snippet action()}<Button onclick={() => retention.reload()}>Retry</Button>{/snippet}
        </EmptyState>
      {:else if !retention.data}
        <div aria-busy="true" class="lines"><Skeleton height="20px" /><Skeleton height="20px" /><Skeleton height="20px" /></div>
      {:else}
        <div class="lines">
          <KeyValue items={rules} />
          <div class="buttons">
            <Button onclick={() => (cleaning = true)}>Clean now…</Button>
            <Button variant="ghost" href={settingsHref('storage', 'retention.artifacts_max_age_days')}>Change rules</Button>
          </div>
        </div>
      {/if}
    </Card>
  </div>

  <section class="backups" aria-labelledby="backups-title">
    <h2 id="backups-title">Backups</h2>
    <Table
      caption="Backups"
      columns={backupColumns}
      rows={backupRows}
      bind:sort={view.bsort}
      key={(row: Backup) => row.id}
      loading={backups.loading && !backups.data}
      error={backups.data ? null : backups.error}
      onretry={() => backups.reload()}
      empty={{ title: 'No backups yet', description: 'Back up a profile from its page. Backups of deleted profiles stay here until you delete them.' }}
    >
      {#snippet row(b: Backup)}
        <td class="truncate">
          {#if b.profile_deleted && liveNames.has(b.profile_name)}
            From a deleted profile named {b.profile_name}
          {:else if b.profile_deleted}
            {b.profile_name} <Badge tone="warning">Profile deleted</Badge>
          {:else}
            <a href="/profiles/{b.profile_id}">{b.profile_name}</a>
          {/if}
        </td>
        <td title={absolute(b.created_at)}>{relative(b.created_at, clock.now)}</td>
        <td class="num right">{bytes(b.size_bytes)}</td>
        <td class="truncate">{STORED_IN[b.backend] ?? b.backend}</td>
        <td>
          <Menu
            label="Actions for the {b.profile_name} backup"
            items={[
              { label: 'Restore as new profile…', onselect: () => (restoring = b) },
              'separator',
              { label: 'Delete…', tone: 'danger', onselect: () => removeBackup(b) },
            ]}
          />
        </td>
      {/snippet}
    </Table>
  </section>
</div>

<CleanDialog bind:open={cleaning} onswept={swept} />
<RestoreDialog bind:backup={restoring} onrestored={() => backups.reload()} />

<style>
  .share {
    flex: 1;
    min-width: 96px;
  }

  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  .usage {
    padding: 0 var(--space-6);
  }

  .total {
    font-size: var(--text-lg-size);
    font-weight: 600;
  }

  .pair {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-6);
    align-items: start;
  }

  .lines,
  .backups {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  .headline {
    font-weight: 500;
  }

  .failure {
    color: var(--danger);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
    overflow-wrap: anywhere;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  h2 {
    font-size: var(--text-lg-size);
    line-height: var(--text-lg-line);
  }

  @media (max-width: 1023px) {
    .pair {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  @media (max-width: 639px) {
    .usage {
      padding: 0 var(--space-4);
    }
  }
</style>
