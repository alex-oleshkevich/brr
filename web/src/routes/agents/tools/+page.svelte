<script lang="ts">
  import { api, unwrap } from '$lib/api/client';
  import { liveQuery } from '$lib/api/live.svelte';
  import { SettingsForm } from '$lib/settings/form.svelte';
  import Button from '$lib/ui/Button.svelte';
  import Checkbox from '$lib/ui/Checkbox.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import Icon from '$lib/ui/Icon.svelte';
  import Input from '$lib/ui/Input.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import SaveBar from '$lib/ui/SaveBar.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';
  import { guardUnsaved } from '$lib/ui/unsaved';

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

  function indeterminate(node: HTMLInputElement, value: boolean) {
    node.indeterminate = value;
    return {
      update(next: boolean) {
        node.indeterminate = next;
      },
    };
  }

  const form = new SettingsForm([
    { key: 'mcp.default_toolsets', label: 'Toolsets agents see', kind: 'list' },
    { key: 'mcp.disabled_tools', label: 'Tools turned off', kind: 'list' },
  ]);
  const tools = liveQuery(async () => (await unwrap(api.GET('/v1/mcp/tools'))).tools, { kinds: ['settings.changed'] });

  guardUnsaved(() => form.dirty, 'Your MCP tool choices are not saved.');

  function offeredNames(): string[] {
    return String(form.values['mcp.default_toolsets'] ?? '')
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean);
  }

  const selectedToolsets = $derived(offeredNames());

  let toolFilter = $state('');
  let collapsed = $state<Record<string, boolean>>({});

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
</script>

<PageHeader title="MCP tools" description="Choose which tools agents see over MCP. REST and the CLI can always call every tool.">
  {#snippet actions()}
    <Button href="/agent-calls">See agent calls</Button>
  {/snippet}
</PageHeader>

<div class="stack">
  <div class="tools-head">
    <p class="summary">{tools.data && form.settings ? `Agents see ${effectiveTools} of ${tools.data.length} tools.` : ''}</p>
    <div class="filter"><Input label="Filter tools" type="search" placeholder="Name or description" bind:value={toolFilter} /></div>
  </div>
  {#if form.loadError}
    <EmptyState tone="danger" title="Couldn't load settings" description={form.loadError.message}>
      {#snippet action()}<Button onclick={form.load}>Retry</Button>{/snippet}
    </EmptyState>
  {:else if form.loading && form.settings === undefined}
    <div aria-busy="true" class="stack"><Skeleton height="56px" /></div>
  {:else}
    <p class="note">Agents connected now get the change when they reconnect. A client can pass <code>?toolsets=</code> to pick its own.</p>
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
</div>
<SaveBar dirty={form.dirty} saving={form.saving} disabled={form.invalid || selectedToolsets.length === 0} onsave={form.save} ondiscard={form.discard} />

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    max-width: 880px;
  }

  .note {
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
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
    color: var(--text-muted);
    font-weight: 400;
    font-variant-numeric: tabular-nums;
  }

  .group-head input {
    width: 16px;
    height: 16px;
    margin: 0;
    accent-color: var(--brand);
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
