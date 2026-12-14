<script lang="ts">
  import { page } from '$app/state';
  import { api, unwrap } from '$lib/api/client';
  import { allProfiles } from '$lib/api/lists';
  import { liveQuery } from '$lib/api/live.svelte';
  import { urlState } from '$lib/list.svelte';
  import { settingsHref } from '$lib/settings/sections';
  import Badge from '$lib/ui/Badge.svelte';
  import Button from '$lib/ui/Button.svelte';
  import Card from '$lib/ui/Card.svelte';
  import CodeBlock from '$lib/ui/CodeBlock.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import KeyValue from '$lib/ui/KeyValue.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';
  import StatusDot from '$lib/ui/StatusDot.svelte';
  import Tabs from '$lib/ui/Tabs.svelte';

  // Names the daemon expects; they come from crates/brr-daemon/src/wire.rs.
  const CLIENT_HEADER = 'Brr-Client';
  const CLIENT_KIND_HEADER = 'Brr-Client-Kind';
  const SKILL_INSTALL = 'brr skill install';
  const AGENTS = [
    { id: 'claude', label: 'Claude Code' },
    { id: 'codex', label: 'Codex' },
    { id: 'cursor', label: 'Cursor' },
    { id: 'http', label: 'MCP over HTTP' },
    { id: 'playwright', label: 'Playwright' },
    { id: 'rest', label: 'REST' },
  ];

  const view = urlState({ agent: 'claude' });
  const info = liveQuery(() => unwrap(api.GET('/v1/system/info')), { kinds: ['settings.changed'] });
  const access = $derived(info.data?.auth);

  const origin = page.url.origin;
  // Playwright needs a WebSocket address; /cdp speaks only WebSocket.
  const cdpUrl = `${origin.replace(/^http/, 'ws')}/cdp`;
  const mcpEntry = { command: 'brr', args: ['mcp'] };
  const mcpJson = JSON.stringify({ mcpServers: { brr: mcpEntry } }, null, 2);
  const mcpToml = `[mcp_servers.brr]\ncommand = "brr"\nargs = ["mcp"]`;
  const httpJson = JSON.stringify({ mcpServers: { brr: { url: `${origin}/mcp` } } }, null, 2);
  const restExample = `curl -s -X POST ${origin}/v1/clients -H 'Content-Type: application/json' -d '{"label":"my-agent"}'\n# then send the returned id on every call:\ncurl -s ${origin}/v1/profiles -H '${CLIENT_HEADER}: <client id>'`;
  const playwright = `import { chromium } from 'playwright';\n\nconst browser = await chromium.connectOverCDP('${cdpUrl}?profile=work');`;

  // brr never shows the operator key; the snippets carry a placeholder for it.
  const remoteUrl = $derived((access?.public_url ?? origin).replace(/\/$/, ''));
  const remoteCdp = $derived(`${remoteUrl.replace(/^http/, 'ws')}/cdp`);
  const claudeOauth = $derived(`claude mcp add --transport http brr ${remoteUrl}/mcp`);
  const claudeKey = $derived(`claude mcp add --transport http brr ${remoteUrl}/mcp --header "Authorization: Bearer <operator key>"`);
  const codexToml = $derived(`[mcp_servers.brr]\nurl = "${remoteUrl}/mcp"\nbearer_token_env_var = "BRR_OPERATOR_KEY"`);
  const remotePlaywright = $derived(
    `import { chromium } from 'playwright';\n\nconst browser = await chromium.connectOverCDP('${remoteCdp}?profile=work', {\n  headers: { Authorization: 'Bearer <operator key>' },\n});`,
  );

  const status = $derived.by(() => {
    if (!access) return null;
    if (!access.enabled)
      return {
        tone: 'warning' as const,
        label: 'Open',
        text: `Anyone who can reach ${origin} can drive your browsers, with no sign-in. That is fine on this computer; set an operator key before brr listens on a network.`,
      };
    if (!access.oauth)
      return {
        tone: 'success' as const,
        label: 'Operator key',
        text: 'Every agent sends the operator key. Agents that sign in through a browser, such as Claude Code with OAuth, cannot connect until brr has a public URL.',
      };
    return {
      tone: 'success' as const,
      label: 'Operator key and OAuth',
      text: `Agents sign in through a consent page at ${remoteUrl}, or send the operator key. You can revoke a signed-in agent under Clients & access.`,
    };
  });

  let testing = $state(false);
  let result = $state<{ ok: boolean; text: string } | null>(null);

  async function test() {
    testing = true;
    try {
      const names = (await allProfiles()).filter((p) => !p.builtin).map((p) => p.name);
      result = { ok: true, text: `The REST API answered at ${origin}. ${names.length ? `Profiles agents can use: ${names.join(', ')}.` : 'You have no profiles yet; create one first.'}` };
    } catch (e) {
      result = { ok: false, text: e instanceof Error ? e.message : "Couldn't reach brr." };
    } finally {
      testing = false;
    }
  }
</script>

<PageHeader title="Connect" description="Give an AI agent or your own code real browsers it can drive while you watch." />

<div class="stack">
  <Card title="Access">
    {#snippet actions()}<Button variant="ghost" size="sm" href={settingsHref('general', 'server.public_url')}>Network settings</Button>{/snippet}
    {#if info.error && !info.data}
      <EmptyState tone="danger" title="Couldn't load the access status" description={info.error.message}>
        {#snippet action()}<Button onclick={() => info.reload()}>Retry</Button>{/snippet}
      </EmptyState>
    {:else if !access || !status}
      <div aria-busy="true" class="lines"><Skeleton width="200px" height="20px" /><Skeleton height="40px" /></div>
    {:else}
      <div class="lines" data-testid="access-status">
        <p class="headline"><StatusDot tone={status.tone} label={status.label} /></p>
        <p class="note">{status.text}</p>
        <KeyValue
          items={[
            { label: 'Operator key', value: access.enabled ? 'Set' : 'Not set' },
            { label: 'OAuth', value: access.oauth ? `Served at ${remoteUrl}` : 'Not served' },
          ]}
        />
      </div>
    {/if}
  </Card>

  <section class="snippets" aria-labelledby="snippets-title">
    <h2 id="snippets-title">Pick how it connects</h2>
    <Tabs items={AGENTS} bind:value={view.agent} label="Agent" idPrefix="agent" />
    <div role="tabpanel" id="agent-panel-{view.agent}" aria-labelledby="agent-tab-{view.agent}" class="panel">
      {#if view.agent === 'claude' || view.agent === 'cursor' || view.agent === 'codex'}
        <p class="note">
          Add brr as an MCP server. The agent starts it on demand, so brr must be on its PATH. For a daemon at another address, set
          <code>BRR_SERVER__BIND</code> (for example <code>127.0.0.1:9899</code>) in the server entry's environment.
        </p>
      {/if}

      {#if view.agent === 'claude'}
        <h3>.mcp.json in your project</h3>
        <CodeBlock code={mcpJson} label="MCP config for Claude Code" maxHeight="none" />
        <h3>The server entry on its own</h3>
        <CodeBlock code={JSON.stringify(mcpEntry)} label="MCP server entry" maxHeight="none" />
        {#if access?.enabled}
          <h3>From another machine</h3>
          {#if access.oauth}
            <CodeBlock code={claudeOauth} label="Claude Code OAuth command" maxHeight="none" />
            <p class="note">Claude Code opens a consent page; approve it once.</p>
          {/if}
          <CodeBlock code={claudeKey} label="Claude Code header command" maxHeight="none" />
          <p class="note">Replace <code>&lt;operator key&gt;</code> with yours. brr never shows it.</p>
        {/if}
      {:else if view.agent === 'codex'}
        <h3>~/.codex/config.toml</h3>
        <CodeBlock code={mcpToml} label="MCP config for Codex" maxHeight="none" />
        {#if access?.enabled}
          <h3>From another machine</h3>
          <CodeBlock code={codexToml} label="Codex config with the operator key" maxHeight="none" />
          <p class="note">Export the key as <code>BRR_OPERATOR_KEY</code> before starting Codex.</p>
        {/if}
      {:else if view.agent === 'cursor'}
        <h3>.cursor/mcp.json</h3>
        <CodeBlock code={mcpJson} label="MCP config for Cursor" maxHeight="none" />
      {:else if view.agent === 'http'}
        <p class="note">For agents that connect to a running server instead of starting one.</p>
        <h3>Server URL</h3>
        <CodeBlock code="{origin}/mcp" label="HTTP MCP URL" maxHeight="none" />
        <h3>Example config</h3>
        <CodeBlock code={httpJson} label="HTTP MCP config" maxHeight="none" />
      {:else if view.agent === 'playwright'}
        <p class="note">Drive a brr browser over the Chrome DevTools Protocol, from Playwright or Puppeteer. Add <code>?profile=NAME</code> to pick a profile.</p>
        <h3>WebSocket URL</h3>
        <CodeBlock code={cdpUrl} label="CDP URL" maxHeight="none" />
        <h3>Example</h3>
        <CodeBlock code={access?.enabled ? remotePlaywright : playwright} label="Playwright example" maxHeight="none" />
      {:else}
        <p class="note">For your own code. Each caller registers once, then names itself on every request.</p>
        <h3>Base URL</h3>
        <CodeBlock code="{origin}/v1" label="REST base URL" maxHeight="none" />
        <h3>Client header</h3>
        <CodeBlock code={CLIENT_HEADER} label="Client header name" maxHeight="none" />
        <p class="note">An optional <code>{CLIENT_KIND_HEADER}</code> says what kind of caller it is, such as <code>cli</code>.</p>
        <h3>Example</h3>
        <CodeBlock code={restExample} label="REST example" maxHeight="none" />
        <div class="test">
          <Button loading={testing} onclick={test}>Test the REST API</Button>
          {#if result}
            <p role="status" class="result">
              <Badge tone={result.ok ? 'success' : 'danger'}>{result.ok ? 'Works' : 'Failed'}</Badge>
              <span>{result.text}</span>
            </p>
          {/if}
        </div>
      {/if}
    </div>
  </section>

  <Card title="Teach your agent brr">
    <div class="lines">
      <p class="note">Installs a skill so Claude Code, Codex and similar agents know when and how to use brr. It tells them to run <code>brr prime</code>, which prints the guide and what is running now.</p>
      <CodeBlock code={SKILL_INSTALL} label="Install the brr skill" maxHeight="none" />
    </div>
  </Card>

  <p class="next">
    Connected agents show under <a href="/agents/clients">Clients & access</a>; choose what they can call in <a href="/agents/tools">MCP tools</a>.
  </p>
</div>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    max-width: 880px;
  }

  .lines,
  .panel,
  .snippets {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  .panel {
    padding-top: var(--space-2);
  }

  h2 {
    font-size: var(--text-lg-size);
    line-height: var(--text-lg-line);
  }

  h3 {
    margin-top: var(--space-2);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
    font-weight: 500;
  }

  .headline {
    font-weight: 500;
  }

  .note,
  .next {
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  .next a {
    color: var(--text);
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .test {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
    margin-top: var(--space-2);
  }

  .result {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    min-width: 0;
    overflow-wrap: anywhere;
  }
</style>
