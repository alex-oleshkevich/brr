<script lang="ts">
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import { ApiError, api, unwrap } from '$lib/api/client';
  import { liveQuery } from '$lib/api/live.svelte';
  import { pagedQuery } from '$lib/api/paged.svelte';
  import type { components } from '$lib/api/schema';
  import { clock } from '$lib/clock.svelte';
  import { absolute, duration, relative } from '$lib/format';
  import Badge from '$lib/ui/Badge.svelte';
  import Button from '$lib/ui/Button.svelte';
  import CodeBlock from '$lib/ui/CodeBlock.svelte';
  import Dialog from '$lib/ui/Dialog.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import OrderLabel from '$lib/ui/OrderLabel.svelte';
  import PagedFooter from '$lib/ui/PagedFooter.svelte';
  import SegmentedControl from '$lib/ui/SegmentedControl.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';
  import Table from '$lib/ui/Table.svelte';

  type Summary = components['schemas']['McpCallSummary'];
  type Call = components['schemas']['McpCall'];

  const LIMIT = 50;
  const ALL = 'all';
  const RESULT_OPTIONS = [
    { value: 'all', label: 'All' },
    { value: 'ok', label: 'OK' },
    { value: 'error', label: 'Error' },
  ];

  const initial = page.url.searchParams;
  let tool = $state(initial.get('tool') ?? ALL);
  let clientId = $state(initial.get('client') ?? ALL);
  let result = $state(initial.get('result') ?? ALL);
  let picked = $state<Summary | null>(null);
  let detailOpen = $state(false);
  let detail = $state<Call | null>(null);
  let detailError = $state<ApiError | null>(null);
  let detailLoading = $state(false);

  const tools = liveQuery(async () => (await unwrap(api.GET('/v1/mcp/tools'))).tools, { kinds: ['settings.changed'] });
  const clients = liveQuery(async () => (await unwrap(api.GET('/v1/clients'))).clients, {
    kinds: ['client.created', 'client.ended'],
  });

  function updateUrl(changes: Record<string, string | null>) {
    const url = new URL(page.url);
    for (const [key, value] of Object.entries(changes)) {
      if (value) url.searchParams.set(key, value);
      else url.searchParams.delete(key);
    }
    if (url.search !== page.url.search) void goto(url, { replaceState: true, keepFocus: true, noScroll: true });
  }

  $effect(() => {
    updateUrl({
      tool: tool === ALL ? null : tool,
      client: clientId === ALL ? null : clientId,
      result: result === ALL ? null : result,
    });
  });

  // List rows are McpCallSummary; the body is { calls, next_cursor }. One call is the McpCall itself.
  const list = pagedQuery<Summary>(
    async (cursor) => {
      const out = await unwrap(
        api.GET('/v1/mcp/calls', {
          params: {
            query: {
              tool: tool === ALL ? undefined : tool,
              client_id: clientId === ALL ? undefined : clientId,
              ok: result === ALL ? undefined : result === 'ok',
              limit: LIMIT,
              cursor,
            },
          },
        }),
      );
      return { items: out.calls, next: out.next_cursor };
    },
    { kinds: [], key: (row) => row.id, moreError: "Couldn't load more agent calls" },
  );

  const toolOptions = $derived.by(() => {
    const options = (tools.data ?? []).map((item) => ({ value: item.name, label: item.name }));
    if (tool !== ALL && !options.some((option) => option.value === tool)) options.unshift({ value: tool, label: tool });
    return [{ value: ALL, label: 'All tools' }, ...options];
  });
  const clientOptions = $derived.by(() => {
    const options = (clients.data ?? [])
      .filter((client) => client.kind !== 'ui')
      .map((client) => ({ value: client.id, label: client.label || client.id }));
    if (clientId !== ALL && !options.some((option) => option.value === clientId)) {
      const seen = list.items?.find((row) => row.client_id === clientId);
      options.unshift({ value: clientId, label: seen?.client_label || clientId });
    }
    return [{ value: ALL, label: 'All clients' }, ...options];
  });
  const filtered = $derived(tool !== ALL || clientId !== ALL || result !== ALL);
  const columns = [
    { key: 'time', label: 'Time', width: '140px' },
    { key: 'tool', label: 'Tool', width: '22%' },
    { key: 'client', label: 'Client', width: '22%' },
    { key: 'duration', label: 'Duration', width: '100px', align: 'right' as const },
    { key: 'result', label: 'Result', width: '18%' },
    { key: 'view', label: 'View', srOnly: true },
  ];
  const empty = $derived(
    filtered
      ? { title: 'No matching calls', description: 'Nothing matches these filters.' }
      : { title: 'No agent calls', description: 'Calls agents make over MCP show up here.' },
  );

  function callDuration(ms: number): string {
    if (ms < 1000) return `${ms} ms`;
    const seconds = ms / 1000;
    if (seconds < 10) return `${seconds.toFixed(1)} s`;
    if (seconds < 60) return `${Math.round(seconds)} s`;
    return duration(ms);
  }

  function pretty(value: unknown): string {
    return JSON.stringify(value, null, 2) ?? 'null';
  }

  async function open(row: Summary) {
    picked = row;
    detail = null;
    detailError = null;
    detailOpen = true;
    detailLoading = true;
    try {
      detail = await unwrap(api.GET('/v1/mcp/calls/{id}', { params: { path: { id: row.id } } }));
    } catch (e) {
      detailError = e instanceof ApiError ? e : new ApiError(0, 'Unreachable', String(e), {});
    } finally {
      detailLoading = false;
    }
  }

  function clear() {
    tool = ALL;
    clientId = ALL;
    result = ALL;
  }
</script>

{#snippet clearAction()}
  <Button onclick={clear}>Clear filters</Button>
{/snippet}

<div class="stack">
  <div class="filters">
    <div class="tool"><Select label="Tool" bind:value={tool} options={toolOptions} /></div>
    <div class="client"><Select label="Client" bind:value={clientId} options={clientOptions} /></div>
    <SegmentedControl label="Result" bind:value={result} options={RESULT_OPTIONS} />
    <div class="order"><OrderLabel /></div>
  </div>

  <Table
    caption="Agent calls"
    {columns}
    rows={list.items}
    key={(row: Summary) => row.id}
    loading={list.loading}
    error={list.error}
    onretry={() => list.reload()}
    empty={{ ...empty, action: filtered ? clearAction : undefined }}
    footer={list.hasMore || list.capped ? more : undefined}
  >
    {#snippet row(item: Summary)}
      <td>
        <time datetime={new Date(item.ts).toISOString()} title={absolute(item.ts)}>{relative(item.ts, clock.now)}</time>
      </td>
      <td>
        <button type="button" class="tool-link" onclick={() => open(item)}>{item.tool}</button>
      </td>
      <td class="truncate" title={item.client_label || item.client_id}>{item.client_label || item.client_id}</td>
      <td class="num">{callDuration(item.duration_ms)}</td>
      <td>
        {#if item.ok}
          <Badge tone="success">ok</Badge>
        {:else}
          <Badge tone="danger">{item.error_code ?? 'error'}</Badge>
        {/if}
      </td>
      <td>
        <Button variant="ghost" size="sm" aria-label="View {item.tool} call" onclick={() => open(item)}>View</Button>
      </td>
    {/snippet}
  </Table>
</div>

{#snippet more()}
  <PagedFooter {list} />
{/snippet}

<Dialog
  bind:open={detailOpen}
  size="lg"
  title={detail?.tool ?? picked?.tool ?? 'Agent call'}
  description={detail ? `${detail.client_label || detail.client_id} · ${callDuration(detail.duration_ms)}` : undefined}
  onclose={() => (picked = null)}
>
  {#if detailLoading}
    <div class="detail" aria-busy="true">
      <Skeleton height="80px" />
      <Skeleton height="80px" />
    </div>
  {:else if detailError}
    <EmptyState tone="danger" title="Couldn't load this call" description={detailError.message}>
      {#snippet action()}<Button onclick={() => picked && open(picked)}>Retry</Button>{/snippet}
    </EmptyState>
  {:else if detail}
    <div class="detail">
      {#if !detail.ok}
        <p class="failure">
          <Badge tone="danger">{detail.error_code ?? 'error'}</Badge>
          {detail.error_message ?? 'The call failed.'}
        </p>
      {/if}
      <h3>Arguments</h3>
      <CodeBlock code={pretty(detail.args)} label="Call arguments" maxHeight="240px" />
      <h3>Result</h3>
      {#if detail.result == null}
        <p class="muted">No result</p>
      {:else}
        <CodeBlock code={pretty(detail.result)} label="Call result" maxHeight="240px" />
      {/if}
    </div>
  {/if}
</Dialog>

<style>
  .stack,
  .detail {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-3);
  }

  .order {
    margin-left: auto;
  }

  .tool,
  .client {
    width: min(240px, 100%);
  }

  .tool-link {
    max-width: 100%;
    padding: 0;
    overflow: hidden;
    background: none;
    border: 0;
    color: var(--text);
    font: inherit;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }

  .tool-link:hover {
    color: var(--brand);
    text-decoration: underline;
  }

  .num {
    font-variant-numeric: tabular-nums;
    text-align: right;
  }

  .failure {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin: 0;
  }

  .muted {
    margin: 0;
    color: var(--text-muted);
  }

  h3 {
    margin: 0;
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
    font-weight: 500;
  }
</style>
