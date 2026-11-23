<script lang="ts">
  import { page } from '$app/state';
  import { api, unwrap } from '$lib/api/client';
  import { liveQuery } from '$lib/api/live.svelte';
  import { auth } from '$lib/auth.svelte';
  import { clock } from '$lib/clock.svelte';
  import { absolute, relative } from '$lib/format';
  import Badge from '$lib/ui/Badge.svelte';
  import Button from '$lib/ui/Button.svelte';
  import CodeBlock from '$lib/ui/CodeBlock.svelte';
  import Disclosure from '$lib/ui/Disclosure.svelte';
  import Checkbox from '$lib/ui/Checkbox.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import Icon from '$lib/ui/Icon.svelte';
  import Input from '$lib/ui/Input.svelte';
  import SaveBar from '$lib/ui/SaveBar.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';
  import { confirm } from '$lib/ui/confirm.svelte';
  import { toast } from '$lib/ui/toast.svelte';
  import { SettingsForm, type FieldValue } from '../form.svelte';

  let { dirty = $bindable(false) }: { dirty?: boolean } = $props();

  // Names the daemon expects; they come from crates/brr-daemon/src/wire.rs.
  const CLIENT_HEADER = 'Brr-Client';
  const CLIENT_KIND_HEADER = 'Brr-Client-Kind';
  const TOOLSET_HINTS = {
    browser: 'Tab tools, one-shot captures, artifacts and batch.',
    instances: 'Clients, instances, leases and admission.',
    profiles: 'Profiles and the backup list.',
    builds: 'Available browser versions.',
    credentials: 'Saved login names (no secrets).',
    captcha: 'The captcha solve log.',
    storage: 'Storage usage.',
    system: 'The doctor check.',
    web: 'Fetch pages and search the web.',
  } as const;
  const TOOLSETS = Object.keys(TOOLSET_HINTS) as (keyof typeof TOOLSET_HINTS)[];
  const IDLE_HINT = 'Its leases are released when it ends. 0 ends it as soon as it has no call or connection open.';
  const LOG_BOUNDS: Record<string, [number, number]> = {
    'mcp.log_max_kb': [1, 1024],
    'mcp.log_max_rows': [1000, 10_000_000],
    'retention.mcp_calls_days': [1, 365],
  };

  function validateSetting(key: string, value: FieldValue): string | null {
    const bounds = LOG_BOUNDS[key];
    if (!bounds) return null;
    if (typeof value !== 'number' || !Number.isInteger(value)) return 'Enter a whole number.';
    if (value < bounds[0]) return `Must be at least ${bounds[0].toLocaleString()}.`;
    if (value > bounds[1]) return `Must be at most ${bounds[1].toLocaleString()}.`;
    return null;
  }

  function indeterminate(node: HTMLInputElement, value: boolean) {
    node.indeterminate = value;
    return {
      update(next: boolean) {
        node.indeterminate = next;
      },
    };
  }

  const origin = page.url.origin;
  // Playwright needs a WebSocket address; /cdp speaks only WebSocket.
  const cdpUrl = `${origin.replace(/^http/, 'ws')}/cdp`;

  const mcpEntry = { command: 'brr', args: ['mcp'] };
  const mcpJson = JSON.stringify({ mcpServers: { brr: mcpEntry } }, null, 2);
  const mcpToml = `[mcp_servers.brr]\ncommand = "brr"\nargs = ["mcp"]`;
  const httpJson = JSON.stringify({ mcpServers: { brr: { url: `${origin}/mcp` } } }, null, 2);
  const restExample = `curl -s -X POST ${origin}/v1/clients -H 'Content-Type: application/json' -d '{"label":"my-agent"}'\n# then send the returned id on every call:\ncurl -s ${origin}/v1/profiles -H '${CLIENT_HEADER}: <client id>'`;
  const playwright = `import { chromium } from 'playwright';\n\nconst browser = await chromium.connectOverCDP('${cdpUrl}?profile=work');`;
  const skillInstall = 'brr skill install';

  // Remote access: shown only when the daemon asks for the operator key. brr never displays the key itself.
  const remoteUrl = $derived((auth.publicUrl ?? origin).replace(/\/$/, ''));
  const remoteCdp = $derived(`${remoteUrl.replace(/^http/, 'ws')}/cdp`);
  const claudeOauth = $derived(`claude mcp add --transport http brr ${remoteUrl}/mcp`);
  const claudeKey = $derived(`claude mcp add --transport http brr ${remoteUrl}/mcp --header "Authorization: Bearer <operator key>"`);
  const codexToml = $derived(`[mcp_servers.brr]\nurl = "${remoteUrl}/mcp"\nbearer_token_env_var = "BRR_OPERATOR_KEY"`);
  const remotePlaywright = $derived(
    `import { chromium } from 'playwright';\n\nconst browser = await chromium.connectOverCDP('${remoteCdp}?profile=work', {\n  headers: { Authorization: 'Bearer <operator key>' },\n});`,
  );

  const form = new SettingsForm(
    [
      'oneshot.profile',
      'oneshot.pool_size',
      'oneshot.linger_s',
      'client.mcp_http_idle_min',
      'client.rest_idle_min',
      'mcp.default_toolsets',
      'mcp.disabled_tools',
      'mcp.log_calls',
      'mcp.log_max_kb',
      'mcp.log_max_rows',
      'retention.mcp_calls_days',
    ],
    ['mcp.default_toolsets', 'mcp.disabled_tools'],
    validateSetting,
  );
  const grants = liveQuery(async () => (await unwrap(api.GET('/v1/oauth/grants'))).grants, { kinds: [] });
  const tools = liveQuery(async () => (await unwrap(api.GET('/v1/mcp/tools'))).tools, { kinds: ['settings.changed'] });
  const clients = liveQuery(async () => (await unwrap(api.GET('/v1/clients'))).clients, { kinds: ['client.created', 'client.ended'] });

  const visibleClients = $derived((clients.data ?? []).filter((client) => client.kind !== 'ui'));

  function offeredNames(): string[] {
    return String(form.values['mcp.default_toolsets'] ?? '')
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean);
  }

  const selectedToolsets = $derived(offeredNames());

  let toolFilter = $state('');
  let collapsed = $state<Record<string, boolean>>({});

  // SettingsForm types every value as string | number | null, but a boolean setting is stored as a boolean.
  const logCalls = $derived((form.values['mcp.log_calls'] as FieldValue | boolean) === true);

  function disabledNames(): string[] {
    return String(form.values['mcp.disabled_tools'] ?? '')
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean);
  }

  function writeToolsets(next: Set<string>) {
    const known = TOOLSETS.filter((toolset) => next.has(toolset));
    const extra = [...next].filter((toolset) => !(TOOLSETS as readonly string[]).includes(toolset));
    form.values['mcp.default_toolsets'] = [...known, ...extra].join('\n');
  }

  function writeDisabled(next: Set<string>) {
    const present = new Set((tools.data ?? []).map((tool) => tool.name));
    const wanted = [...next].filter((name) => present.has(name));
    const current = disabledNames();
    const currentSet = new Set(current);
    if (currentSet.size === wanted.length && wanted.every((name) => currentSet.has(name))) return;
    const wantedSet = new Set(wanted);
    form.values['mcp.disabled_tools'] = [...current.filter((name) => wantedSet.has(name)), ...wanted.filter((name) => !currentSet.has(name))].join('\n');
  }

  function toggleGroup(toolset: string, names: string[], on: boolean) {
    const offered = new Set(offeredNames());
    const disabled = new Set(disabledNames());
    if (on) {
      offered.delete(toolset);
    } else {
      offered.add(toolset);
      for (const name of names) disabled.delete(name);
    }
    writeToolsets(offered);
    writeDisabled(disabled);
  }

  function toggleTool(toolset: string, names: string[], name: string, checked: boolean) {
    const offered = new Set(offeredNames());
    const disabled = new Set(disabledNames());
    if (!checked) {
      disabled.add(name);
    } else if (offered.has(toolset)) {
      disabled.delete(name);
    } else {
      offered.add(toolset);
      for (const other of names) disabled.add(other);
      disabled.delete(name);
    }
    writeToolsets(offered);
    writeDisabled(disabled);
  }

  const toolGroups = $derived.by(() => {
    const list = tools.data ?? [];
    const query = toolFilter.trim().toLowerCase();
    const disabled = new Set(disabledNames());
    const offered = new Set(selectedToolsets);
    const byToolset = new Map<string, typeof list>();
    for (const tool of list) byToolset.set(tool.toolset, [...(byToolset.get(tool.toolset) ?? []), tool]);
    const order = [...TOOLSETS.filter((toolset) => byToolset.has(toolset)), ...[...byToolset.keys()].filter((toolset) => !(TOOLSETS as readonly string[]).includes(toolset))];
    return order.map((toolset) => {
      const all = byToolset.get(toolset) ?? [];
      const on = offered.has(toolset);
      const off = all.filter((tool) => disabled.has(tool.name)).length;
      const rows = all
        .filter((tool) => !query || `${tool.name} ${tool.summary}`.toLowerCase().includes(query))
        .map((tool) => ({ name: tool.name, summary: tool.summary, enabled: on && !disabled.has(tool.name) }));
      return {
        toolset,
        hint: (TOOLSET_HINTS as Record<string, string>)[toolset],
        names: all.map((tool) => tool.name),
        tools: rows,
        offered: on,
        enabled: on ? all.length - off : 0,
        total: all.length,
        mixed: on && off > 0,
        open: query !== '' || !collapsed[toolset],
      };
    });
  });

  const visibleGroups = $derived(toolGroups.filter((group) => group.tools.length > 0));
  const effectiveTools = $derived(toolGroups.reduce((sum, group) => sum + group.enabled, 0));

  async function revoke(id: string, name?: string) {
    const all = id === 'all';
    const ok = await confirm({
      title: all ? 'Revoke all agent access?' : `Revoke ${name}?`,
      description: all ? 'Every agent signed in with OAuth must connect again.' : 'It must connect again to keep using brr.',
      confirmLabel: all ? 'Revoke all' : 'Revoke',
      tone: 'danger',
    });
    if (!ok) return;

    try {
      await unwrap(api.DELETE('/v1/oauth/grants/{id}', { params: { path: { id } } }));
      grants.reload();
    } catch (e) {
      toast.apiError(e, "Couldn't revoke access");
    }
  }

  let testing = $state(false);
  let result = $state<{ ok: boolean; text: string } | null>(null);

  $effect(() => {
    dirty = form.dirty;
  });

  async function test() {
    testing = true;
    try {
      const { profiles } = await unwrap(api.GET('/v1/profiles'));
      const names = profiles.filter((p) => !p.builtin).map((p) => p.name);
      result = { ok: true, text: `The REST API answered at ${origin}. ${names.length ? `Profiles agents can use: ${names.join(', ')}.` : 'You have no profiles yet; create one first.'}` };
    } catch (e) {
      result = { ok: false, text: e instanceof Error ? e.message : "Couldn't reach brr." };
    } finally {
      testing = false;
    }
  }
</script>

<div class="section">
  <p class="lead">Give an AI agent real browsers it can drive while you watch. Pick how it connects.</p>

  <section>
    <h3>Claude Code, Cursor and Codex</h3>
    <p class="note">Add brr as an MCP server. The agent starts it on demand, so brr must be on its PATH. To reach a daemon that is not at the default address, set <code>BRR_SERVER__BIND</code> (for example <code>127.0.0.1:9899</code>) in the server entry's environment.</p>
    <h4>Claude Code (.mcp.json) and Cursor (.cursor/mcp.json)</h4>
    <CodeBlock code={mcpJson} label="MCP config for Claude Code and Cursor" maxHeight="none" />
    <h4>Codex (~/.codex/config.toml)</h4>
    <CodeBlock code={mcpToml} label="MCP config for Codex" maxHeight="none" />
    <h4>The server entry on its own</h4>
    <CodeBlock code={JSON.stringify(mcpEntry)} label="MCP server entry" maxHeight="none" />
  </section>

  <section>
    <h3>Teach your agent brr</h3>
    <p class="note">Installs a skill so Claude Code, Codex and similar agents know when and how to use brr. The skill tells them to run brr prime, which prints the guide and what is running now.</p>
    <CodeBlock code={skillInstall} label="Install the brr skill" maxHeight="none" />
  </section>

  <section>
    <h3>MCP over HTTP</h3>
    <p class="note">For agents that connect to a running server instead of starting one.</p>
    <h4>Server URL</h4>
    <CodeBlock code="{origin}/mcp" label="HTTP MCP URL" maxHeight="none" />
    <h4>Example config</h4>
    <CodeBlock code={httpJson} label="HTTP MCP config" maxHeight="none" />
  </section>

  {#if auth.enabled}
    <section>
      <h3>Connect over the network</h3>
      <p class="note">This brr asks for the operator key. Agents that connect with a static header send it; replace <code>&lt;operator key&gt;</code> with yours. brr never shows it.</p>
      {#if auth.oauth}
        <h4>Claude Code, signing in with OAuth</h4>
        <CodeBlock code={claudeOauth} label="Claude Code OAuth command" maxHeight="none" />
      {/if}
      <h4>Claude Code, with the operator key</h4>
      <CodeBlock code={claudeKey} label="Claude Code header command" maxHeight="none" />
      <h4>Codex (~/.codex/config.toml)</h4>
      <CodeBlock code={codexToml} label="Codex config" maxHeight="none" />
      <p class="note">Export the key as <code>BRR_OPERATOR_KEY</code> before starting Codex.</p>
      <h4>Playwright</h4>
      <CodeBlock code={remotePlaywright} label="Playwright with the operator key" maxHeight="none" />
    </section>

    <section>
      <div class="tools-head">
        <h3>Signed-in agents</h3>
        {#if grants.data?.length}<Button variant="danger" size="sm" onclick={() => revoke('all')}>Revoke all</Button>{/if}
      </div>
      {#if grants.loading && !grants.data}
        <div aria-busy="true" class="stack"><Skeleton height="20px" /><Skeleton height="20px" /></div>
      {:else if grants.error && !grants.data}
        <EmptyState tone="danger" title="Couldn't load signed-in agents" description={grants.error.message}>
          {#snippet action()}<Button onclick={() => grants.reload()}>Retry</Button>{/snippet}
        </EmptyState>
      {:else if !grants.data?.length}
        <p class="note">No agent has signed in with OAuth.</p>
      {:else}
        <ul class="clients">
          {#each grants.data as grant (grant.id)}
            <li>
              <span class="client-label">{grant.client_name}</span>
              <Badge>{grant.redirect_host}</Badge>
              <span class="note">Signed in {absolute(grant.created_at)}</span>
              <span class="note">{grant.last_used_at == null ? 'Never used' : `Used ${relative(grant.last_used_at, clock.now)}`}</span>
              <Button size="sm" onclick={() => revoke(grant.id, grant.client_name)}>Revoke</Button>
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}

  <section>
    <h3>REST API</h3>
    <p class="note">For your own code. Each caller registers once, then identifies itself on every request.</p>
    <h4>Base URL</h4>
    <CodeBlock code="{origin}/v1" label="REST base URL" maxHeight="none" />
    <h4>Client header</h4>
    <CodeBlock code={CLIENT_HEADER} label="Client header name" maxHeight="none" />
    <p class="note">Optional <code>{CLIENT_KIND_HEADER}</code> says what kind of caller it is, such as <code>cli</code>.</p>
    <h4>Example</h4>
    <CodeBlock code={restExample} label="REST example" maxHeight="none" />
  </section>

  <section>
    <h3>Playwright and Puppeteer</h3>
    <p class="note">Drive a brr browser over the Chrome DevTools Protocol. Add ?profile=NAME to pick a profile.</p>
    <h4>WebSocket URL</h4>
    <CodeBlock code={cdpUrl} label="CDP URL" maxHeight="none" />
    <h4>Example</h4>
    <CodeBlock code={playwright} label="Playwright example" maxHeight="none" />
  </section>

  <section>
    <h3>Test the REST API</h3>
    <p class="note">Asks the REST API for your profiles. This does not check MCP or the CDP connection.</p>
    <div class="test">
      <Button variant="primary" loading={testing} onclick={test}>Test</Button>
      {#if result}
        <p role="status" class="result">
          <Badge tone={result.ok ? 'success' : 'danger'}>{result.ok ? 'Works' : 'Failed'}</Badge>
          {result.text}
        </p>
      {/if}
    </div>
  </section>

  <section>
    <h3>Connected clients</h3>
    {#if clients.loading && !clients.data}
      <div aria-busy="true" class="stack"><Skeleton height="20px" /><Skeleton height="20px" /></div>
    {:else if clients.error && !clients.data}
      <EmptyState tone="danger" title="Couldn't load connected clients" description={clients.error.message}>
        {#snippet action()}<Button onclick={() => clients.reload()}>Retry</Button>{/snippet}
      </EmptyState>
    {:else if !visibleClients.length}
      <p class="note">No agents connected</p>
    {:else}
      <ul class="clients">
        {#each visibleClients as client (client.id)}
          <li>
            <span class="client-label">{client.label || client.id}</span>
            <Badge>{client.kind}</Badge>
            <span class="note">Connected {relative(client.created_at, clock.now)}</span>
            <span class="note">{client.lease_count} {client.lease_count === 1 ? 'lease' : 'leases'}</span>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <section>
    <div class="tools-head">
      <h3>MCP tools</h3>
      <div class="filter"><Input label="Filter tools" type="search" bind:value={toolFilter} /></div>
    </div>
    {#if form.loadError}
      <EmptyState tone="danger" title="Couldn't load settings" description={form.loadError.message}>
        {#snippet action()}<Button onclick={form.load}>Retry</Button>{/snippet}
      </EmptyState>
    {:else if form.loading && form.settings === undefined}
      <div aria-busy="true" class="stack"><Skeleton height="56px" /></div>
    {:else}
      {#if tools.data}
        <p class="summary">Agents see {effectiveTools} of {tools.data.length} tools.</p>
      {/if}
      <p class="note">Agents connected now get the change when they reconnect. REST and the CLI can call every tool. A client can pass ?toolsets= to pick its own.</p>
      <fieldset class="tool-groups" name="mcp.default_toolsets">
        <legend class="sr-only">Toolsets offered to agents</legend>
      <fieldset class="tool-groups" name="mcp.disabled_tools">
        <legend class="sr-only">MCP tools</legend>
        {#if tools.loading && !tools.data}
          <div aria-busy="true" class="stack"><Skeleton height="28px" /><Skeleton height="28px" /></div>
        {:else if tools.error && !tools.data}
          <EmptyState tone="danger" title="Couldn't load MCP tools" description={tools.error.message}>
            {#snippet action()}<Button onclick={() => tools.reload()}>Retry</Button>{/snippet}
          </EmptyState>
        {:else if visibleGroups.length === 0}
          <p class="note">{toolFilter.trim() ? 'No tools match.' : 'No MCP tools.'}</p>
        {:else}
          {#each visibleGroups as group (group.toolset)}
            <div class="group" class:dimmed={!group.offered}>
              <div class="group-head">
                <input
                  type="checkbox"
                  aria-label="Offer {group.toolset} tools"
                  aria-describedby={group.hint ? `mcp-hint-${group.toolset}` : undefined}
                  checked={group.offered && !group.mixed}
                  disabled={form.isEnv('mcp.default_toolsets') || form.isEnv('mcp.disabled_tools')}
                  use:indeterminate={group.mixed}
                  onchange={() => toggleGroup(group.toolset, group.names, group.offered && !group.mixed)}
                />
                <button type="button" class="expander" aria-expanded={group.open} aria-controls="mcp-tools-{group.toolset}" onclick={() => (collapsed[group.toolset] = group.open)}>
                  <Icon name={group.open ? 'chevron-down' : 'chevron-right'} />
                  <span>{group.toolset}</span>
                  <span class="count">{group.enabled}/{group.total}</span>
                </button>
                {#if group.hint}<p class="field-hint" id="mcp-hint-{group.toolset}">{group.hint}</p>{/if}
              </div>
              {#if group.open}
                <ul id="mcp-tools-{group.toolset}">
                  {#each group.tools as tool (tool.name)}
                    <li>
                      <Checkbox
                        label={tool.name}
                        hint={tool.summary}
                        checked={tool.enabled}
                        disabled={form.isEnv('mcp.disabled_tools') || (!group.offered && form.isEnv('mcp.default_toolsets'))}
                        onchange={(checked) => toggleTool(group.toolset, group.names, tool.name, checked)}
                      />
                    </li>
                  {/each}
                </ul>
              {/if}
            </div>
          {/each}
        {/if}
      </fieldset>
      </fieldset>
      {#if form.isEnv('mcp.default_toolsets')}<p class="note">Set by BRR_MCP__DEFAULT_TOOLSETS. Remove the environment variable to edit it here.</p>{/if}
      {#if form.isEnv('mcp.disabled_tools')}<p class="note">Set by BRR_MCP__DISABLED_TOOLS. Remove the environment variable to edit it here.</p>{/if}
      {#if selectedToolsets.length === 0}<p class="field-error">Pick at least one toolset.</p>{/if}
      {#if form.error('mcp.default_toolsets')}<p class="field-error">{form.error('mcp.default_toolsets')}</p>{/if}
      {#if form.error('mcp.disabled_tools')}<p class="field-error">{form.error('mcp.disabled_tools')}</p>{/if}
    {/if}
  </section>

  <section>
    <h3>Call log</h3>
    {#if form.loadError}
      <EmptyState tone="danger" title="Couldn't load settings" description={form.loadError.message}>
        {#snippet action()}<Button onclick={form.load}>Retry</Button>{/snippet}
      </EmptyState>
    {:else if form.loading && form.settings === undefined}
      <div aria-busy="true" class="stack"><Skeleton height="56px" /></div>
    {:else}
      <Checkbox name="mcp.log_calls" label="Log MCP calls" hint={form.hint('mcp.log_calls', 'Record each MCP call with its arguments and result.')} checked={logCalls} disabled={form.isEnv('mcp.log_calls')} onchange={(checked) => (form.values['mcp.log_calls'] = checked as unknown as FieldValue)} />
      <div class="pair">
        <Input name="retention.mcp_calls_days" label="Keep agent calls for (days)" type="number" min={1} max={365} step={1} bind:value={form.values['retention.mcp_calls_days']} readonly={form.isEnv('retention.mcp_calls_days')} badge={form.badge('retention.mcp_calls_days')} hint={form.hint('retention.mcp_calls_days', 'Older calls are deleted.')} error={form.error('retention.mcp_calls_days')} />
        <Input name="mcp.log_max_rows" label="At most this many calls" type="number" min={1000} max={10000000} step={1} bind:value={form.values['mcp.log_max_rows']} readonly={form.isEnv('mcp.log_max_rows')} badge={form.badge('mcp.log_max_rows')} hint={form.hint('mcp.log_max_rows', 'The oldest calls are deleted past this.')} error={form.error('mcp.log_max_rows')} />
      </div>
      <Input name="mcp.log_max_kb" label="Largest stored value (KB)" type="number" min={1} max={1024} step={1} bind:value={form.values['mcp.log_max_kb']} readonly={form.isEnv('mcp.log_max_kb')} badge={form.badge('mcp.log_max_kb')} hint={form.hint('mcp.log_max_kb', 'Arguments, results and error messages over this are truncated.')} error={form.error('mcp.log_max_kb')} />
    {/if}
  </section>

  <section>
    <h3>One-off jobs</h3>
    {#if form.loadError}
      <EmptyState tone="danger" title="Couldn't load settings" description={form.loadError.message}>
        {#snippet action()}<Button onclick={form.load}>Retry</Button>{/snippet}
      </EmptyState>
    {:else if form.loading && form.settings === undefined}
      <div aria-busy="true" class="stack"><Skeleton height="56px" /><Skeleton height="56px" /></div>
    {:else}
      <Input name="oneshot.profile" label="Profile for one-off jobs" bind:value={form.values['oneshot.profile']} readonly={form.isEnv('oneshot.profile')} badge={form.badge('oneshot.profile')} hint={form.hint('oneshot.profile', 'The profile one-off jobs run in.')} error={form.error('oneshot.profile')} />
      <div class="pair">
        <Input name="oneshot.pool_size" label="Pre-started browsers for one-off jobs" type="number" min={0} bind:value={form.values['oneshot.pool_size']} readonly={form.isEnv('oneshot.pool_size')} badge={form.badge('oneshot.pool_size')} hint={form.hint('oneshot.pool_size', 'Kept ready so one-off jobs start instantly.')} error={form.error('oneshot.pool_size')} />
        <Input name="oneshot.linger_s" label="Keep a one-off browser open after its job (s)" type="number" min={0} bind:value={form.values['oneshot.linger_s']} readonly={form.isEnv('oneshot.linger_s')} badge={form.badge('oneshot.linger_s')} hint={form.hint('oneshot.linger_s', 'Lets a quick follow-up job reuse it.')} error={form.error('oneshot.linger_s')} />
      </div>
      <Disclosure summary="Advanced">
        <div class="pair">
          <Input name="client.mcp_http_idle_min" label="End an idle MCP HTTP client after (min)" type="number" min={0} bind:value={form.values['client.mcp_http_idle_min']} readonly={form.isEnv('client.mcp_http_idle_min')} badge={form.badge('client.mcp_http_idle_min')} hint={form.hint('client.mcp_http_idle_min', IDLE_HINT)} error={form.error('client.mcp_http_idle_min')} />
          <Input name="client.rest_idle_min" label="End an idle REST client after (min)" type="number" min={0} bind:value={form.values['client.rest_idle_min']} readonly={form.isEnv('client.rest_idle_min')} badge={form.badge('client.rest_idle_min')} hint={form.hint('client.rest_idle_min', IDLE_HINT)} error={form.error('client.rest_idle_min')} />
        </div>
      </Disclosure>
    {/if}
  </section>
  <SaveBar dirty={form.dirty} saving={form.saving} disabled={form.invalid || selectedToolsets.length === 0} onsave={form.save} ondiscard={form.discard} />
</div>

<style>
  .section {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
  }

  section {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  h3 {
    font-size: var(--text-md-size);
    line-height: var(--text-md-line);
    letter-spacing: 0;
  }

  h4 {
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
    font-weight: 500;
    letter-spacing: 0;
  }

  .lead,
  .note {
    color: var(--text-secondary);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-3);
  }

  .clients {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .clients li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .client-label {
    font-weight: 500;
  }

  .test {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }

  .result {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .tools-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .filter {
    width: min(240px, 100%);
  }

  .tool-groups {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-inline-size: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding-top: var(--space-2);
    border-top: 1px solid var(--border);
  }

  .group-head {
    display: grid;
    grid-template-columns: auto 1fr;
    column-gap: var(--space-2);
    align-items: center;
  }

  .expander {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    padding: 0;
    background: none;
    border: 0;
    color: inherit;
    font: inherit;
    font-weight: 500;
    cursor: pointer;
  }

  .count {
    color: var(--text-secondary);
    font-weight: 400;
    font-variant-numeric: tabular-nums;
  }

  .group-head input {
    width: 16px;
    height: 16px;
    margin: 0;
    accent-color: var(--accent);
    cursor: pointer;
  }

  .group-head input:disabled {
    cursor: not-allowed;
  }

  .group-head .field-hint {
    grid-column: 2;
  }

  .summary {
    font-weight: 500;
    font-variant-numeric: tabular-nums;
  }

  .dimmed {
    opacity: 0.6;
  }

  .group ul {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: 0 0 0 var(--space-5);
    list-style: none;
  }
</style>
