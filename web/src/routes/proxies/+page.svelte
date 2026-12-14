<script lang="ts">
  import { getSettings } from '$lib/api/settings';
  import { dataOf } from '$lib/events/data';
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import { api, unwrap } from '$lib/api/client';
  import { allPools, allProfiles, allProxies, allTemplates } from '$lib/api/lists';
  import { events } from '$lib/api/events.svelte';
  import { liveQuery } from '$lib/api/live.svelte';
  import type { components } from '$lib/api/schema';
  import { clock } from '$lib/clock.svelte';
  import { bytes, relative } from '$lib/format';
  import { byNumber, byText, matchesText, sortRows, takeParam, then, urlState } from '$lib/list.svelte';
  import HealthDot from '$lib/proxies/HealthDot.svelte';
  import ImportDialog from '$lib/proxies/ImportDialog.svelte';
  import InUseDialog from '$lib/proxies/InUseDialog.svelte';
  import PoolSheet from '$lib/proxies/PoolSheet.svelte';
  import ProxySheet from '$lib/proxies/ProxySheet.svelte';
  import { proxyLabel, proxyUrl, type Proxy } from '$lib/proxies/format';
  import { settingsHref } from '$lib/settings/sections';
  import Badge from '$lib/ui/Badge.svelte';
  import Button from '$lib/ui/Button.svelte';
  import Dialog from '$lib/ui/Dialog.svelte';
  import FilterBar from '$lib/ui/FilterBar.svelte';
  import Menu from '$lib/ui/Menu.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Table from '$lib/ui/Table.svelte';
  import { confirm } from '$lib/ui/confirm.svelte';
  import { toast } from '$lib/ui/toast.svelte';

  type Pool = components['schemas']['Pool'];
  type Profile = components['schemas']['Profile'];
  type Template = components['schemas']['Template'];
  type Health = 'unhealthy' | 'unchecked' | 'healthy';

  const TRAFFIC_DAYS = 30;
  const HEALTH_LABELS: Record<Health, string> = { unhealthy: 'Unhealthy', unchecked: 'Not checked', healthy: 'Healthy' };
  // Problems first: the default order puts what needs a look at the top.
  const HEALTH_RANK: Record<Health, number> = { unhealthy: 0, unchecked: 1, healthy: 2 };
  const MODE_LABELS: Record<Pool['mode'], string> = { sticky: 'Sticky per profile', rotate: 'Rotate per launch' };

  const view = urlState({ q: '', health: '', sort: 'health', pq: '', mode: '', psort: 'name' });
  const current = $derived(page.url.searchParams.get('view') === 'pools' ? 'pools' : 'proxies');

  const proxyList = liveQuery(allProxies, { kinds: [] });
  const poolList = liveQuery(allPools, { kinds: [] });
  const traffic = liveQuery(
    async () => {
      const { items } = await unwrap(api.GET('/v1/usage/traffic', { params: { query: { group: 'proxy', days: TRAFFIC_DAYS } } }));
      return new Map(items.map((item) => [item.id, item.sent_bytes + item.received_bytes]));
    },
    { kinds: ['instance.state_changed'] },
  );
  const settings = liveQuery(() => getSettings(), { kinds: ['settings.changed'] });

  let proxies = $state<Proxy[]>([]);
  let checking = $state(new Map<string, number>());

  $effect(() => {
    proxies = proxyList.data ?? [];
  });

  const mark = (id: string, on: boolean) => {
    const next = new Map(checking);
    if (on) next.set(id, Date.now());
    else next.delete(id);
    checking = next;
  };

  const isChecking = (p: Proxy) => {
    const started = checking.get(p.id);
    return started !== undefined && !(p.checked_at && p.checked_at >= started - 1000);
  };

  $effect(() =>
    events.on(['proxy.health'], (e) => {
      const data = dataOf(e, 'proxy.health');
      if (!data) return;
      // A failed check carries no error text; the list has it.
      if (!data.healthy || !proxies.some((p) => p.id === data.proxy_id)) proxyList.reload();
      proxies = proxies.map((p) =>
        p.id === data.proxy_id
          ? { ...p, healthy: data.healthy, exit_ip: data.exit_ip ?? null, country: data.country ?? null, latency_ms: data.latency_ms ?? null, checked_at: e.ts }
          : p,
      );
      mark(data.proxy_id, false);
    }),
  );

  const health = (p: Proxy): Health => (p.healthy === true ? 'healthy' : p.healthy === false ? 'unhealthy' : 'unchecked');
  const poolsOf = (proxy: Proxy) => (poolList.data ?? []).filter((p) => p.proxy_ids.includes(proxy.id));
  const trafficOf = (proxy: Proxy) => traffic.data?.get(proxy.id) ?? 0;

  const proxyCompares = {
    proxy: byText((p: Proxy) => proxyLabel(p)),
    health: then(
      byNumber((p: Proxy) => HEALTH_RANK[health(p)]),
      byText((p: Proxy) => proxyLabel(p)),
    ),
    exit: byText((p: Proxy) => p.exit_ip),
    country: byText((p: Proxy) => p.country),
    latency: byNumber((p: Proxy) => p.latency_ms),
    traffic: byNumber(trafficOf),
  };
  const proxyFiltering = $derived(view.q.trim() !== '' || view.health !== '');
  const proxyRows = $derived(
    proxyList.data &&
      sortRows(
        proxies.filter((p) => matchesText(view.q, proxyLabel(p), p.exit_ip, p.country, p.last_error) && (!view.health || health(p) === view.health)),
        view.sort,
        proxyCompares,
      ),
  );

  const healthyIn = (pool: Pool) => pool.proxy_ids.filter((id) => proxies.find((p) => p.id === id)?.healthy === true).length;
  const poolCompares = {
    name: byText((p: Pool) => p.name),
    mode: byText((p: Pool) => MODE_LABELS[p.mode]),
    members: then(
      byNumber((p: Pool) => p.proxy_ids.length),
      byNumber(healthyIn),
    ),
  };
  const poolFiltering = $derived(view.pq.trim() !== '' || view.mode !== '');
  const poolRows = $derived(
    poolList.data &&
      sortRows(
        poolList.data.filter((p) => matchesText(view.pq, p.name) && (!view.mode || p.mode === view.mode)),
        view.psort,
        poolCompares,
      ),
  );

  const tabs = $derived(
    (['proxies', 'pools'] as const).map((id) => {
      const url = new URL(page.url);
      if (id === 'proxies') url.searchParams.delete('view');
      else url.searchParams.set('view', id);
      const list = id === 'proxies' ? proxyList.data : poolList.data;
      return { label: id === 'proxies' ? 'Proxies' : 'Pools', href: url.pathname + url.search, current: id === current, count: list?.length };
    }),
  );

  const interval = $derived(settings.data?.settings.proxy.health_interval_min);

  let proxySheet = $state(false);
  let editing = $state<Proxy | undefined>();
  let importing = $state(false);
  let poolSheet = $state(false);
  let editingPool = $state<Pool | undefined>();
  let inUse = $state<{ proxy: Proxy; users: Profile[] } | null>(null);
  let inUseOpen = $state(false);
  let poolInUse = $state<{ pool: Pool; profiles: Profile[]; templates: Template[] } | null>(null);
  let poolInUseOpen = $state(false);

  onMount(() => {
    if (takeParam('add')) openProxy();
  });

  function openProxy(proxy?: Proxy) {
    editing = proxy;
    proxySheet = true;
  }

  function openPool(pool?: Pool) {
    editingPool = pool;
    poolSheet = true;
  }

  function clearProxyFilters() {
    view.q = '';
    view.health = '';
  }

  function clearPoolFilters() {
    view.pq = '';
    view.mode = '';
  }

  async function check(proxy: Proxy) {
    mark(proxy.id, true);
    try {
      const updated = await unwrap(api.POST('/v1/proxies/{proxy_id}/check', { params: { path: { proxy_id: proxy.id } }, body: {} }));
      proxies = proxies.map((p) => (p.id === updated.id ? updated : p));
    } catch (e) {
      toast.apiError(e, "Couldn't check the proxy");
    } finally {
      mark(proxy.id, false);
    }
  }

  async function profilesUsing(proxy: Proxy) {
    const profiles = await allProfiles();
    return profiles.filter((p) => {
      const choice = p.settings.proxy;
      return choice !== null && 'proxy_id' in choice && choice.proxy_id === proxy.id;
    });
  }

  async function remove(proxy: Proxy) {
    proxySheet = false;
    try {
      const users = await profilesUsing(proxy);
      if (users.length) {
        inUse = { proxy, users };
        inUseOpen = true;
        return;
      }
    } catch (e) {
      toast.apiError(e, "Couldn't check where the proxy is used");
      return;
    }
    const pools = poolsOf(proxy);
    const ok = await confirm({
      title: `Delete ${proxyLabel(proxy)}?`,
      description: pools.length
        ? `It leaves ${pools.length === 1 ? 'pool' : 'pools'} ${pools.map((p) => p.name).join(', ')}, and its stored login is gone.`
        : 'Its stored login is gone with it.',
      confirmLabel: 'Delete proxy',
      tone: 'danger',
    });
    if (!ok) return;

    try {
      await unwrap(api.DELETE('/v1/proxies/{proxy_id}', { params: { path: { proxy_id: proxy.id } } }));
      toast.success('Proxy deleted');
      proxyList.reload();
      poolList.reload();
    } catch (e) {
      toast.apiError(e, "Couldn't delete the proxy");
    }
  }

  async function removePool(pool: Pool) {
    poolSheet = false;
    let profiles: Profile[];
    let templates: Template[];
    try {
      const [allProfileItems, allTemplateItems] = await Promise.all([allProfiles(), allTemplates()]);
      const usesPool = (choice: Profile['settings']['proxy']) => choice !== null && 'pool_id' in choice && choice.pool_id === pool.id;
      profiles = allProfileItems.filter((p) => usesPool(p.settings.proxy));
      templates = allTemplateItems.filter((t) => usesPool(t.settings.proxy));
    } catch (e) {
      toast.apiError(e, "Couldn't check where the pool is used");
      return;
    }
    if (profiles.length || templates.length) {
      poolInUse = { pool, profiles, templates };
      poolInUseOpen = true;
      return;
    }
    const ok = await confirm({
      title: `Delete pool ${pool.name}?`,
      description: 'Its proxies stay on the Proxies tab.',
      confirmLabel: 'Delete pool',
      tone: 'danger',
    });
    if (!ok) return;

    try {
      await unwrap(api.DELETE('/v1/proxy-pools/{pool}', { params: { path: { pool: pool.id } } }));
      toast.success('Pool deleted');
      poolList.reload();
    } catch (e) {
      toast.apiError(e, "Couldn't delete the pool");
    }
  }

  function saved(proxy: Proxy) {
    mark(proxy.id, true);
    proxyList.reload();
  }

  const poolTone = (pool: Pool) => {
    const healthy = healthyIn(pool);
    if (pool.proxy_ids.length === 0) return 'neutral';
    return healthy === pool.proxy_ids.length ? 'success' : healthy === 0 ? 'danger' : 'warning';
  };

  const proxyColumns = [
    { key: 'proxy', label: 'Proxy', width: '28%', sortable: true },
    { key: 'health', label: 'Health', width: '24%', sortable: true },
    { key: 'exit', label: 'Exit IP', width: '13%', sortable: true, priority: 2 as const },
    { key: 'country', label: 'Country', width: '9%', sortable: true, priority: 3 as const },
    { key: 'latency', label: 'Latency', width: '9%', align: 'right' as const, sortable: true, priority: 2 as const },
    { key: 'traffic', label: `Traffic (${TRAFFIC_DAYS} d)`, width: '11%', align: 'right' as const, sortable: true, descFirst: true, priority: 3 as const },
    { key: 'actions', label: 'Actions', width: '148px', srOnly: true, keepWidth: true },
  ];
  const poolColumns = [
    { key: 'name', label: 'Name', width: '36%', sortable: true },
    { key: 'mode', label: 'Mode', width: '28%', sortable: true, priority: 2 as const },
    { key: 'members', label: 'Proxies', sortable: true, descFirst: true },
    { key: 'actions', label: 'Actions', width: '48px', srOnly: true },
  ];
</script>

<PageHeader title="Proxies" description="Proxies carry browser traffic. A pool hands its healthy proxies out per profile or per launch." {tabs}>
  {#snippet actions()}
    {#if current === 'proxies'}
      <Button onclick={() => (importing = true)}>Import</Button>
      <Button variant="primary" icon="plus" onclick={() => openProxy()}>Add proxy</Button>
    {:else}
      <Button variant="primary" icon="plus" onclick={() => openPool()}>New pool</Button>
    {/if}
  {/snippet}
</PageHeader>

{#snippet clearProxiesAction()}
  <Button onclick={clearProxyFilters}>Clear filters</Button>
{/snippet}

{#snippet clearPoolsAction()}
  <Button onclick={clearPoolFilters}>Clear filters</Button>
{/snippet}

{#if current === 'proxies'}
  {#if proxyList.data?.length}
    <FilterBar
      label="Filter proxies"
      placeholder="Filter by address, exit IP or error"
      bind:query={view.q}
      filtered={proxyFiltering}
      onclear={clearProxyFilters}
      shown={proxyRows?.length ?? 0}
      total={proxyList.data.length}
      noun="proxy"
      plural="proxies"
    >
      <Select label="Health" hideLabel bind:value={view.health} options={[{ value: '', label: 'Any health' }, ...Object.entries(HEALTH_LABELS).map(([value, label]) => ({ value, label }))]} />
    </FilterBar>
  {/if}

  <Table
    caption="Proxies"
    columns={proxyColumns}
    rows={proxyRows}
    bind:sort={view.sort}
    key={(row: Proxy) => row.id}
    loading={proxyList.loading && !proxyList.data}
    error={proxyList.data ? null : proxyList.error}
    onretry={() => proxyList.reload()}
    empty={proxyFiltering
      ? { title: 'No matching proxies', description: 'Try another address or health.', action: clearProxiesAction }
      : { title: 'No proxies yet', description: 'Add one, or import a list with one proxy per line.' }}
  >
    {#snippet row(proxy: Proxy)}
      <td class="link-cell">
        <span class="lines">
          <button type="button" class="open truncate" title={proxyLabel(proxy)} onclick={() => openProxy(proxy)}>{proxyUrl(proxy)}</button>
          {#if proxy.username}<span class="sub truncate">{proxy.username}</span>{/if}
        </span>
      </td>
      <td class="health">
        <span class="lines">
          <HealthDot {proxy} checking={isChecking(proxy)} />
          {#if !isChecking(proxy) && (proxy.last_error || proxy.checked_at)}
            <span class="sub truncate" title={proxy.healthy === false && proxy.last_error ? proxy.last_error : undefined}>
              {proxy.healthy === false && proxy.last_error ? proxy.last_error : `Checked ${relative(proxy.checked_at ?? 0, clock.now)}`}
            </span>
          {/if}
        </span>
      </td>
      <td class="num truncate">{proxy.exit_ip ?? '—'}</td>
      <td class="truncate">{proxy.country ?? '—'}</td>
      <td class="num right">{proxy.latency_ms == null ? '—' : `${proxy.latency_ms} ms`}</td>
      <td class="num right">{bytes(trafficOf(proxy))}</td>
      <td class="above">
        <span class="actions">
          <Button size="sm" loading={isChecking(proxy)} onclick={() => check(proxy)}>Check now</Button>
          <Menu
            label="Actions for {proxyLabel(proxy)}"
            items={[
              { label: 'Edit…', onselect: () => openProxy(proxy) },
              { label: 'Delete…', tone: 'danger', onselect: () => remove(proxy) },
            ]}
          />
        </span>
      </td>
    {/snippet}
  </Table>

  {#if interval !== undefined}
    <p class="note">
      {interval === 0 ? 'Automatic checks are off.' : `brr checks every proxy every ${interval} min.`}
      <a href={settingsHref('network', 'proxy.health_interval_min')}>Change in Settings</a>
    </p>
  {/if}
{:else}
  {#if poolList.data?.length}
    <FilterBar
      label="Filter pools"
      placeholder="Filter by name"
      bind:query={view.pq}
      filtered={poolFiltering}
      onclear={clearPoolFilters}
      shown={poolRows?.length ?? 0}
      total={poolList.data.length}
      noun="pool"
    >
      <Select label="Mode" hideLabel bind:value={view.mode} options={[{ value: '', label: 'Any mode' }, ...Object.entries(MODE_LABELS).map(([value, label]) => ({ value, label }))]} />
    </FilterBar>
  {/if}

  <Table
    caption="Proxy pools"
    columns={poolColumns}
    rows={poolRows}
    bind:sort={view.psort}
    key={(row: Pool) => row.id}
    loading={poolList.loading && !poolList.data}
    error={poolList.data ? null : poolList.error}
    onretry={() => poolList.reload()}
    empty={poolFiltering
      ? { title: 'No matching pools', description: 'Try another name or mode.', action: clearPoolsAction }
      : { title: 'No pools yet', description: 'Group proxies to hand them out per profile or per launch.' }}
  >
    {#snippet row(pool: Pool)}
      <td class="link-cell"><button type="button" class="open truncate" onclick={() => openPool(pool)}>{pool.name}</button></td>
      <td>{MODE_LABELS[pool.mode]}</td>
      <td>
        {#if pool.proxy_ids.length === 0}
          <span class="muted">Empty</span>
        {:else}
          <Badge tone={poolTone(pool)} dot>{healthyIn(pool)} of {pool.proxy_ids.length} healthy</Badge>
        {/if}
      </td>
      <td class="above">
        <Menu
          label="Actions for {pool.name}"
          items={[
            { label: 'Edit…', onselect: () => openPool(pool) },
            { label: 'Delete…', tone: 'danger', onselect: () => removePool(pool) },
          ]}
        />
      </td>
    {/snippet}
  </Table>
{/if}

<ProxySheet bind:open={proxySheet} proxy={editing && (proxies.find((p) => p.id === editing?.id) ?? editing)} onsaved={saved} ondelete={remove} />
<PoolSheet bind:open={poolSheet} pool={editingPool} {proxies} onsaved={() => poolList.reload()} ondelete={removePool} />
<ImportDialog bind:open={importing} onimported={() => proxyList.reload()} />
<InUseDialog bind:open={inUseOpen} proxy={inUse?.proxy ?? null} users={inUse?.users ?? []} ondeleted={() => (proxyList.reload(), poolList.reload())} />
<Dialog
  bind:open={poolInUseOpen}
  size="sm"
  title="Pool {poolInUse?.pool.name ?? ''} is in use"
  description="A pool can't be deleted while a profile or template sends traffic through it. Change those to another proxy or pool first."
>
  {#if poolInUse}
    <div class="in-use">
      {#if poolInUse.profiles.length}
        <p class="in-use-label">Profiles</p>
        <ul>
          {#each poolInUse.profiles as profile (profile.id)}
            <li><a href="/profiles/{profile.id}">{profile.name}</a></li>
          {/each}
        </ul>
      {/if}
      {#if poolInUse.templates.length}
        <p class="in-use-label">Templates</p>
        <ul>
          {#each poolInUse.templates as template (template.id)}
            <li><a href="/templates/{template.id}">{template.name}</a></li>
          {/each}
        </ul>
      {/if}
    </div>
  {/if}
  {#snippet footer()}
    <Button onclick={() => (poolInUseOpen = false)}>Close</Button>
  {/snippet}
</Dialog>

<style>
  /* The primary cell opens the sheet from anywhere on the row; the actions sit above it. */
  :global(tr:has(> td.link-cell)) {
    position: relative;
    cursor: pointer;
  }

  .open {
    display: block;
    max-width: 100%;
    padding: 0;
    background: none;
    border: 0;
    color: var(--text);
    font: inherit;
    font-weight: 500;
    text-align: left;
    cursor: pointer;
  }

  .open::after {
    content: '';
    position: absolute;
    inset: 0;
  }

  .open:hover {
    color: var(--brand);
  }

  .open:focus-visible {
    outline: none;
  }

  .open:focus-visible::after {
    outline: 2px solid var(--ring);
    outline-offset: -2px;
  }

  .lines {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .sub {
    display: block;
    max-width: 100%;
    color: var(--text-muted);
    font-size: var(--text-xs-size);
    line-height: var(--text-xs-line);
  }

  td:has(.sub) {
    padding-block: var(--space-1);
  }

  /* Stacked rows right-align their values, the two lines included. */
  :global(.stacked) .health .lines {
    flex: 1 1 auto;
    align-items: flex-end;
  }

  .above {
    position: relative;
    z-index: 1;
  }

  .actions {
    display: inline-flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-1);
  }

  .muted {
    color: var(--text-muted);
  }

  .note {
    margin-top: var(--space-3);
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  .note a {
    text-decoration: underline;
  }

  .in-use {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .in-use-label {
    font-weight: 500;
  }

  .in-use ul {
    margin: 0;
    padding-left: var(--space-5);
  }
</style>
