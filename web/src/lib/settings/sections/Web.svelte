<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { ApiError, api, unwrap } from '$lib/api/client';
  import { liveQuery } from '$lib/api/live.svelte';
  import { fetchAll } from '$lib/api/paged.svelte';
  import type { components } from '$lib/api/schema';
  import { INSTALLABLE_SOURCES, SOURCE_NAMES, type BuildSource } from '$lib/builds/labels';
  import { canonical } from '$lib/config/form';
  import { revealInvalid } from '$lib/scroll';
  import Badge from '$lib/ui/Badge.svelte';
  import Button from '$lib/ui/Button.svelte';
  import Card from '$lib/ui/Card.svelte';
  import Checkbox from '$lib/ui/Checkbox.svelte';
  import Disclosure from '$lib/ui/Disclosure.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import Input from '$lib/ui/Input.svelte';
  import SaveBar from '$lib/ui/SaveBar.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';
  import { toast } from '$lib/ui/toast.svelte';

  type Settings = components['schemas']['Settings'];
  type FetchProxy = components['schemas']['FetchProxy'];
  type SearchEngine = components['schemas']['SearchEngine'];
  type Num = number | null;
  type ProxyMode = 'auto' | 'off' | 'chosen';

  type Form = {
    engines: BuildSource[];
    proxyMode: ProxyMode;
    proxyChoice: string;
    solveCaptcha: boolean;
    profile: string;
    timeout_s: Num;
    attempt_timeout_s: Num;
    challenge_wait_s: Num;
    page_kb: Num;
    max_text_kb: Num;
    cache_ttl_s: Num;
    engine: SearchEngine;
    limit: Num;
  };

  const SEARCH_ENGINES: { value: SearchEngine; label: string }[] = [
    { value: 'google', label: 'Google' },
    { value: 'duckduckgo', label: 'DuckDuckGo' },
    { value: 'brave', label: 'Brave' },
  ];
  const BOUNDS: Record<string, [number, number]> = {
    'fetch.timeout_s': [5, 600],
    'fetch.attempt_timeout_s': [5, 600],
    'fetch.challenge_wait_s': [0, 60],
    'fetch.page_kb': [16, 4096],
    'fetch.max_text_kb': [16, 16384],
    'fetch.cache_ttl_s': [0, 86400],
    'search.limit': [1, 30],
  };
  const NUM_KEYS = [
    'fetch.timeout_s',
    'fetch.attempt_timeout_s',
    'fetch.challenge_wait_s',
    'fetch.page_kb',
    'fetch.max_text_kb',
    'fetch.cache_ttl_s',
    'search.limit',
  ] as const;

  let { dirty = $bindable(false) }: { dirty?: boolean } = $props();

  const settings = liveQuery(() => unwrap(api.GET('/v1/settings')), { kinds: ['settings.changed'] });
  const builds = liveQuery(async () => (await unwrap(api.GET('/v1/builds'))).builds, {
    kinds: ['build.installed', 'build.removed', 'build.channel_moved'],
  });
  const proxies = liveQuery(
    () =>
      fetchAll(async (cursor) => {
        const page = await unwrap(api.GET('/v1/proxies', { params: { query: { limit: 100, cursor } } }));
        return { items: page.proxies, next: page.next_cursor };
      }),
    { kinds: ['proxy.health'] },
  );
  const pools = liveQuery(
    () =>
      fetchAll(async (cursor) => {
        const page = await unwrap(api.GET('/v1/proxy-pools', { params: { query: { limit: 100, cursor } } }));
        return { items: page.pools, next: page.next_cursor };
      }),
    { kinds: [] },
  );

  let form = $state<Form>();
  let baseline = $state('');
  let loaded = '';
  let changedElsewhere = $state(false);
  let saving = $state(false);
  let serverErrors = $state<Record<string, string>>({});

  const isDirty = $derived(form !== undefined && canonical(form) !== baseline);
  $effect(() => {
    dirty = isDirty;
  });

  const installed = $derived(
    new Set((builds.data ?? []).filter((build) => build.state === 'installed' || build.state === 'registered').map((build) => build.source)),
  );

  function proxyOf(value: FetchProxy): { mode: ProxyMode; choice: string } {
    if (value === 'auto' || value === 'off') return { mode: value, choice: '' };
    if ('proxy_id' in value) return { mode: 'chosen', choice: `proxy:${value.proxy_id}` };
    return { mode: 'chosen', choice: `pool:${value.pool_id}` };
  }

  function proxyValue(f: Form): FetchProxy {
    if (f.proxyMode !== 'chosen') return f.proxyMode;
    const split = f.proxyChoice.indexOf(':');
    const kind = split < 0 ? '' : f.proxyChoice.slice(0, split);
    const id = split < 0 ? '' : f.proxyChoice.slice(split + 1);
    if (kind === 'pool' && id) return { pool_id: id };
    if (kind === 'proxy' && id) return { proxy_id: id };
    return 'auto';
  }

  function fromSettings(s: Settings): Form | null {
    if (!s.fetch || !s.search) return null;
    const proxy = proxyOf(s.fetch.proxy);
    return {
      engines: s.fetch.engines,
      proxyMode: proxy.mode,
      proxyChoice: proxy.choice,
      solveCaptcha: s.fetch.solve_captcha,
      profile: s.fetch.profile,
      timeout_s: s.fetch.timeout_s,
      attempt_timeout_s: s.fetch.attempt_timeout_s,
      challenge_wait_s: s.fetch.challenge_wait_s,
      page_kb: s.fetch.page_kb,
      max_text_kb: s.fetch.max_text_kb,
      cache_ttl_s: s.fetch.cache_ttl_s,
      engine: s.search.engine,
      limit: s.search.limit,
    };
  }

  function apply() {
    const s = settings.data?.settings;
    if (!s) return;
    const next = fromSettings(s);
    if (!next) return;
    form = next;
    baseline = canonical(next);
    loaded = canonical(s);
    changedElsewhere = false;
    serverErrors = {};
  }

  $effect(() => {
    const s = settings.data?.settings;
    if (!s || canonical(s) === loaded) return;
    if (form === undefined || !untrack(() => isDirty)) apply();
    else changedElsewhere = true;
  });

  const sources = $derived(settings.data?.sources ?? {});
  const isEnv = (key: string) => sources[key] === 'env';
  const envName = (key: string) => 'BRR_' + key.replace('.', '__').toUpperCase();
  const badge = (key: string) => (isEnv(key) ? `Set by ${envName(key)}` : undefined);
  const envHint = (key: string, hint?: string) => (isEnv(key) ? 'Remove the environment variable to edit it here.' : hint);

  function whole(key: string, value: Num, min: number, max: number): string | null {
    if (value === null) return 'Enter a whole number.';
    if (!Number.isInteger(value)) return 'Enter a whole number.';
    if (value < min) return `Must be at least ${min.toLocaleString()}.`;
    if (value > max) return `Must be at most ${max.toLocaleString()}.`;
    return null;
  }

  const errors = $derived.by(() => {
    const e: Record<string, string> = {};
    const f = form;
    if (!f) return e;
    if (f.engines.length === 0) e['fetch.engines'] = 'Name at least one browser, for example fingerprint_chromium.';
    if (f.proxyMode === 'chosen' && !f.proxyChoice.includes(':')) e['fetch.proxy'] = 'Pick a proxy or pool.';
    if (f.profile.trim() === '') e['fetch.profile'] = 'Name the profile web fetch uses.';
    for (const key of NUM_KEYS) {
      const [min, max] = BOUNDS[key];
      const field = key === 'search.limit' ? 'limit' : (key.slice('fetch.'.length) as keyof Form);
      const message = whole(key, f[field] as Num, min, max);
      if (message) e[key] = message;
    }
    if (f.max_text_kb !== null && f.page_kb !== null && f.max_text_kb < f.page_kb) {
      e['fetch.max_text_kb'] = `Must be at least ${f.page_kb.toLocaleString()}.`;
    }
    return e;
  });
  const invalid = $derived(Object.keys(errors).length > 0);
  const err = (key: string) => errors[key] ?? serverErrors[key] ?? null;

  $effect(() => {
    void canonical(form);
    untrack(() => (serverErrors = {}));
  });

  const choiceOptions = $derived.by(() => {
    const options = [
      ...(proxies.data ?? []).map((proxy) => ({ value: `proxy:${proxy.id}`, label: `${proxy.host}:${proxy.port}` })),
      ...(pools.data ?? []).map((pool) => ({ value: `pool:${pool.id}`, label: `${pool.name} (pool)` })),
    ];
    const choice = form?.proxyChoice;
    if (choice && !options.some((option) => option.value === choice)) options.unshift({ value: choice, label: choice });
    return options;
  });

  function installHref(source: BuildSource): string {
    return source !== 'system' && INSTALLABLE_SOURCES.includes(source) ? `/versions?tab=available&source=${source}` : '/versions';
  }

  function sourceLabel(source: BuildSource): string {
    return SOURCE_NAMES[source] ?? source;
  }

  function move(index: number, delta: number) {
    if (!form || isEnv('fetch.engines')) return;
    const target = index + delta;
    if (target < 0 || target >= form.engines.length) return;
    const next = form.engines.slice();
    const [item] = next.splice(index, 1);
    next.splice(target, 0, item);
    form.engines = next;
  }

  function setProxyMode(mode: ProxyMode) {
    if (form) form.proxyMode = mode;
  }

  async function save() {
    if (!form || invalid || saving) return;
    const before = JSON.parse(baseline) as Form;
    const f = form;
    const patch: Record<string, unknown> = {};
    const set = (key: string, value: unknown, prev: unknown) => {
      if (!isEnv(key) && canonical(value) !== canonical(prev)) patch[key] = value;
    };
    set('fetch.engines', f.engines, before.engines);
    set('fetch.proxy', proxyValue(f), proxyValue(before));
    set('fetch.solve_captcha', f.solveCaptcha, before.solveCaptcha);
    set('fetch.profile', f.profile.trim(), before.profile.trim());
    set('search.engine', f.engine, before.engine);
    for (const key of NUM_KEYS) {
      const field = key === 'search.limit' ? 'limit' : (key.slice('fetch.'.length) as keyof Form);
      set(key, f[field], before[field]);
    }
    saving = true;
    serverErrors = {};
    try {
      const out = Object.keys(patch).length > 0 ? await unwrap(api.PATCH('/v1/settings', { body: patch })) : null;
      baseline = canonical(f);
      settings.reload();
      const restart = out?.restart_required ?? [];
      toast.success('Settings saved', restart.length ? `Takes effect after the daemon restarts: ${restart.join(', ')}.` : undefined);
    } catch (e) {
      const field = e instanceof ApiError && e.code === 'InvalidArgument' ? (e.details as { field?: string }).field : undefined;
      if (field && (field in BOUNDS || field.startsWith('fetch.') || field.startsWith('search.'))) {
        serverErrors = { [field]: (e as ApiError).message };
        await tick();
        if (document.querySelector('[aria-invalid="true"]')) revealInvalid();
        else toast.apiError(e, "Couldn't save the settings");
      } else toast.apiError(e, "Couldn't save the settings");
    } finally {
      saving = false;
    }
  }
</script>

{#if settings.loading && !settings.data}
  <div class="stack" aria-busy="true">
    <Skeleton width="30%" />
    <Skeleton height="120px" radius="var(--radius-lg)" />
  </div>
{:else if settings.error && !settings.data}
  <EmptyState tone="danger" title="Couldn't load web settings" description={settings.error.message}>
    {#snippet action()}<Button onclick={() => settings.reload()}>Retry</Button>{/snippet}
  </EmptyState>
{:else if settings.data && !form}
  <EmptyState title="Web fetch is not available" description="This daemon has no fetch or search settings yet." />
{:else if form}
  <div class="stack">
    {#if changedElsewhere}
      <p class="notice" role="status">
        These settings changed elsewhere.
        <Button variant="ghost" size="sm" onclick={apply}>Reload</Button>
      </p>
    {/if}

    <Card title="Browsers" description="Tried in this order. One that is not installed is skipped.">
      <fieldset class="engines" name="fetch.engines" disabled={isEnv('fetch.engines')}>
        <legend class="sr-only">Browser order</legend>
        <ol>
          {#each form.engines as source, index (source)}
            <li>
              <span class="ord">{index + 1}</span>
              <span class="name">{sourceLabel(source)}</span>
              <span class="moves">
                <Button size="sm" disabled={index === 0} aria-label="Move {sourceLabel(source)} up" onclick={() => move(index, -1)}>Up</Button>
                <Button size="sm" disabled={index === form.engines.length - 1} aria-label="Move {sourceLabel(source)} down" onclick={() => move(index, 1)}>Down</Button>
              </span>
              {#if builds.data}
                <Badge tone={installed.has(source) ? 'success' : 'neutral'}>{installed.has(source) ? 'Installed' : 'Not installed'}</Badge>
                {#if !installed.has(source)}<a href={installHref(source)}>Install</a>{/if}
              {/if}
            </li>
          {/each}
        </ol>
        {#if isEnv('fetch.engines')}<p class="note">{envHint('fetch.engines')}</p>{/if}
        {#if err('fetch.engines')}<p class="field-error">{err('fetch.engines')}</p>{/if}
        {#if builds.error}<p class="note">Couldn't check which browsers are installed. {builds.error.message}</p>{/if}
      </fieldset>
    </Card>

    <Card title="Proxy">
      <fieldset class="choices" name="fetch.proxy" disabled={isEnv('fetch.proxy')}>
        <legend class="sr-only">Proxy</legend>
        <label class="choice">
          <input type="radio" name="fetch-proxy-mode" value="auto" checked={form.proxyMode === 'auto'} onchange={() => setProxyMode('auto')} />
          Auto: a healthy proxy if any
        </label>
        <label class="choice">
          <input type="radio" name="fetch-proxy-mode" value="off" checked={form.proxyMode === 'off'} onchange={() => setProxyMode('off')} />
          Off
        </label>
        <label class="choice">
          <input type="radio" name="fetch-proxy-mode" value="chosen" checked={form.proxyMode === 'chosen'} onchange={() => setProxyMode('chosen')} />
          A proxy or pool
        </label>
        {#if form.proxyMode === 'chosen'}
          <Select
            label="Proxy or pool"
            bind:value={form.proxyChoice}
            options={choiceOptions}
            disabled={choiceOptions.length === 0}
            error={err('fetch.proxy')}
            hint={choiceOptions.length === 0 ? 'Add a proxy or a pool first.' : undefined}
          />
        {:else if err('fetch.proxy')}
          <p class="field-error">{err('fetch.proxy')}</p>
        {/if}
        {#if proxies.error || pools.error}<p class="note">Couldn't load proxies. {(proxies.error ?? pools.error)?.message}</p>{/if}
        {#if isEnv('fetch.proxy')}<p class="note">{envHint('fetch.proxy')}</p>{/if}
      </fieldset>
    </Card>

    <Card title="Search">
      <Checkbox
        name="fetch.solve_captcha"
        label="Solve captchas"
        hint={envHint('fetch.solve_captcha', 'Use the captcha provider when a page is blocked by one.')}
        bind:checked={form.solveCaptcha}
        disabled={isEnv('fetch.solve_captcha')}
      />
      <div class="pair">
        <Select
          name="search.engine"
          label="Search engine"
          bind:value={form.engine}
          options={SEARCH_ENGINES}
          disabled={isEnv('search.engine')}
          badge={badge('search.engine')}
          hint={envHint('search.engine', 'Default engine for web search.')}
          error={err('search.engine')}
        />
        <Input
          name="search.limit"
          label="Results"
          type="number"
          min={1}
          max={30}
          step={1}
          bind:value={form.limit}
          readonly={isEnv('search.limit')}
          badge={badge('search.limit')}
          hint={envHint('search.limit', 'Organic results to return.')}
          error={err('search.limit')}
        />
      </div>
    </Card>

    <Card title="Limits">
      <div class="pair">
        <Input name="fetch.timeout_s" label="Timeout (s)" type="number" min={5} max={600} step={1} bind:value={form.timeout_s} readonly={isEnv('fetch.timeout_s')} badge={badge('fetch.timeout_s')} hint={envHint('fetch.timeout_s', 'Time for the whole fetch.')} error={err('fetch.timeout_s')} />
        <Input name="fetch.attempt_timeout_s" label="Per attempt (s)" type="number" min={5} max={600} step={1} bind:value={form.attempt_timeout_s} readonly={isEnv('fetch.attempt_timeout_s')} badge={badge('fetch.attempt_timeout_s')} hint={envHint('fetch.attempt_timeout_s', 'Time for one browser.')} error={err('fetch.attempt_timeout_s')} />
        <Input name="fetch.challenge_wait_s" label="Challenge wait (s)" type="number" min={0} max={60} step={1} bind:value={form.challenge_wait_s} readonly={isEnv('fetch.challenge_wait_s')} badge={badge('fetch.challenge_wait_s')} hint={envHint('fetch.challenge_wait_s', 'How long to wait for a challenge page to clear.')} error={err('fetch.challenge_wait_s')} />
        <Input name="fetch.page_kb" label="Page size (KB)" type="number" min={16} max={4096} step={1} bind:value={form.page_kb} readonly={isEnv('fetch.page_kb')} badge={badge('fetch.page_kb')} hint={envHint('fetch.page_kb', 'Size of one page of the result.')} error={err('fetch.page_kb')} />
        <Input name="fetch.max_text_kb" label="Text cap (KB)" type="number" min={16} max={16384} step={1} bind:value={form.max_text_kb} readonly={isEnv('fetch.max_text_kb')} badge={badge('fetch.max_text_kb')} hint={envHint('fetch.max_text_kb', 'Most text kept from a page.')} error={err('fetch.max_text_kb')} />
        <Input name="fetch.cache_ttl_s" label="Cache (s)" type="number" min={0} max={86400} step={1} bind:value={form.cache_ttl_s} readonly={isEnv('fetch.cache_ttl_s')} badge={badge('fetch.cache_ttl_s')} hint={envHint('fetch.cache_ttl_s', 'How long a paged result can be read again. 0 disables it.')} error={err('fetch.cache_ttl_s')} />
      </div>
    </Card>

    <Disclosure summary="Advanced">
      <Input
        name="fetch.profile"
        label="Profile for web fetch"
        bind:value={form.profile}
        readonly={isEnv('fetch.profile')}
        badge={badge('fetch.profile')}
        hint={envHint('fetch.profile', 'Ephemeral profile web fetch runs in. Its captcha policy must stay off.')}
        error={err('fetch.profile')}
      />
    </Disclosure>
  </div>
  <SaveBar dirty={isDirty} {saving} disabled={invalid} onsave={save} ondiscard={apply} />
{/if}

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .pair {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: var(--space-3);
  }

  .engines,
  .choices {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-inline-size: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  .engines ol {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .engines li,
  .choice,
  .moves {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .ord {
    width: 1.5rem;
    color: var(--text-secondary);
    font-variant-numeric: tabular-nums;
  }

  .name {
    min-width: 12rem;
    font-weight: 500;
  }

  .choice input {
    accent-color: var(--accent);
  }

  .note {
    margin: 0;
    color: var(--text-secondary);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  .notice {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    margin: 0;
  }

  .engines a,
  .notice :global(a) {
    text-decoration: underline;
  }
</style>
