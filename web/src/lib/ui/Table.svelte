<script lang="ts" generics="T">
  import type { Snippet } from 'svelte';
  import type { ApiError } from '$lib/api/client';
  import Button from './Button.svelte';
  import EmptyState from './EmptyState.svelte';
  import Icon from './Icon.svelte';
  import Skeleton from './Skeleton.svelte';

  // `priority` 2 and 3 columns give way first as the table narrows; `sortable` columns sort through `sort` ("key" or "-key").
  type Column = {
    key: string;
    label: string;
    width?: string;
    align?: 'left' | 'right';
    srOnly?: boolean;
    keepWidth?: boolean;
    sortable?: boolean;
    descFirst?: boolean;
    priority?: 1 | 2 | 3;
  };

  let {
    caption,
    columns,
    rows,
    key,
    loading,
    error,
    onretry,
    empty,
    row,
    footer,
    expanded,
    detail,
    rowClass,
    rowId,
    rowCurrent,
    flush = false,
    sort = $bindable(),
  }: {
    caption: string;
    columns: Column[];
    rows: T[] | undefined;
    key: (row: T) => string;
    loading: boolean;
    error: ApiError | null;
    onretry: () => void;
    empty: { title: string; description?: string; action?: Snippet; compact?: boolean };
    row: Snippet<[T]>;
    footer?: Snippet;
    expanded?: (row: T) => boolean;
    detail?: Snippet<[T]>;
    rowClass?: (row: T) => string | undefined;
    rowId?: (row: T) => string;
    rowCurrent?: (row: T) => boolean;
    flush?: boolean;
    sort?: string;
  } = $props();

  const SKELETON_ROWS = 5;
  // Room for one small icon button between the cell paddings, so every table's menu lines up. `keepWidth` opts out for a text action.
  const ACTIONS_COL_W = '56px';
  // Widths of the table itself, not the window: the same table sits in a page, a card or a dialog.
  const STACK_BELOW = 640;
  const PRIORITY_2_FROM = 820;
  const PRIORITY_3_FROM = 1180;

  let width = $state(0);
  const stacked = $derived(width > 0 && width < STACK_BELOW);
  const level = $derived(width === 0 || width >= PRIORITY_3_FROM ? 3 : width >= PRIORITY_2_FROM ? 2 : stacked ? 2 : 1);
  const visible = (column: Column) => (column.priority ?? 1) <= level;
  const shown = $derived(columns.filter(visible));
  const hasActions = $derived(columns[columns.length - 1]?.srOnly === true);
  const sortable = $derived(shown.some((column) => column.sortable));

  // Row snippets render every cell; the cells learn their column's label (the stacked layout prints it) and hide with it.
  const cells = (tr: HTMLTableRowElement) => {
    for (const [index, cell] of [...tr.cells].entries()) {
      const column = columns[index];
      if (!column) continue;
      cell.dataset.label = column.label;
      cell.hidden = !visible(column);
    }
  };

  const direction = (column: Column) => (sort === column.key ? 'ascending' : sort === `-${column.key}` ? 'descending' : undefined);

  function toggle(column: Column) {
    const current = direction(column);
    if (current) sort = current === 'ascending' ? `-${column.key}` : column.key;
    else sort = column.descFirst ? `-${column.key}` : column.key;
  }
</script>

<div class="wrap table-wrap" class:flush class:stacked class:sortable class:has-actions={hasActions} bind:clientWidth={width}>
  <table aria-busy={loading || undefined}>
    <caption class="sr-only">{caption}</caption>
    <colgroup>
      {#each shown as column, index (column.key)}<col style:width={index === shown.length - 1 && column.srOnly && !column.keepWidth ? ACTIONS_COL_W : column.width} />{/each}
    </colgroup>
    <thead>
      <tr>
        {#each shown as column (column.key)}
          {@const dir = column.sortable ? direction(column) : undefined}
          <th scope="col" class:num={column.align === 'right'} class:right={column.align === 'right'} class:sortable={column.sortable} aria-sort={dir}>
            {#if column.srOnly}
              <span class="sr-only">{column.label}</span>
            {:else if column.sortable}
              <button type="button" class="sort" class:active={dir} onclick={() => toggle(column)}>
                <span class="truncate">{column.label}</span>
                <span class="arrow" aria-hidden="true"><Icon name={dir === 'ascending' ? 'arrow-up' : dir === 'descending' ? 'arrow-down' : 'chevrons-up-down'} size={14} /></span>
              </button>
            {:else}
              {column.label}
            {/if}
          </th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#if loading}
        {#each { length: SKELETON_ROWS } as _, index (index)}
          <tr class="skeleton-row">
            {#each shown as column (column.key)}<td><Skeleton width={column.srOnly ? '16px' : '70%'} /></td>{/each}
          </tr>
        {/each}
      {:else if error}
        <tr class="plain">
          <td colspan={shown.length}>
            <EmptyState tone="danger" title="Couldn't load {caption.toLowerCase()}" description={error.message}>
              {#snippet action()}<Button onclick={onretry}>Retry</Button>{/snippet}
            </EmptyState>
          </td>
        </tr>
      {:else if rows && rows.length === 0}
        <tr class="plain">
          <td colspan={shown.length}>
            <EmptyState title={empty.title} description={empty.description} action={empty.action} compact={empty.compact} />
          </td>
        </tr>
      {:else if rows}
        {#each rows as item (key(item))}
          <tr class={rowClass?.(item)} id={rowId?.(item)} aria-current={rowCurrent?.(item) ? 'true' : undefined} {@attach cells}>{@render row(item)}</tr>
          {#if detail && expanded?.(item)}
            <tr class="plain detail"><td colspan={shown.length}>{@render detail(item)}</td></tr>
          {/if}
        {/each}
      {/if}
    </tbody>
  </table>
  {#if footer}<div class="footer">{@render footer()}</div>{/if}
</div>

<style>
  .wrap {
    overflow: hidden;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
  }

  .wrap.flush {
    background: none;
    border: 0;
    border-radius: 0;
  }

  table {
    width: 100%;
    table-layout: fixed;
    border-collapse: collapse;
  }

  th {
    height: var(--row-h-header);
    padding: 0 var(--space-3);
    border-bottom: 1px solid var(--border);
    color: var(--text-muted);
    font-size: var(--text-xs-size);
    line-height: var(--text-xs-line);
    font-weight: 500;
    text-align: left;
    white-space: nowrap;
  }

  th.right {
    text-align: right;
  }

  .sort {
    position: relative;
    display: inline-flex;
    align-items: center;
    max-width: 100%;
    height: 24px;
    margin: 0 calc(var(--space-1) * -1);
    padding: 0 var(--space-1);
    background: none;
    border: 0;
    border-radius: var(--radius-sm);
    color: inherit;
    font: inherit;
    cursor: pointer;
    transition:
      background-color var(--duration-fast) var(--ease-standard),
      color var(--duration-fast) var(--ease-standard);
  }

  th.right .arrow {
    right: calc(100% - 2px);
    left: auto;
  }

  .sort:hover {
    background: var(--surface-hover);
    color: var(--text);
  }

  .sort.active {
    color: var(--text);
  }

  /* The arrow hangs into the cell padding, so a narrow column keeps its whole label. */
  .arrow {
    position: absolute;
    top: 50%;
    left: calc(100% - 2px);
    display: inline-flex;
    transform: translateY(-50%);
    color: var(--text-muted);
    opacity: 0;
    transition: opacity var(--duration-fast) var(--ease-standard);
  }

  .sort:hover .arrow,
  .sort:focus-visible .arrow {
    opacity: 1;
  }

  .sort.active .arrow {
    color: var(--brand);
    opacity: 1;
  }

  th:first-child,
  tbody :global(td:first-child) {
    padding-left: var(--space-4);
  }

  th:last-child,
  tbody :global(td:last-child) {
    padding-right: var(--space-4);
  }

  tbody :global(td) {
    height: var(--row-h);
    padding: 0 var(--space-3);
    border-bottom: 1px solid var(--border);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* The trailing actions column keeps its menu at the same right edge on every table. */
  .has-actions tbody :global(tr:not(.plain) td:last-child) {
    text-align: right;
  }

  tbody tr:last-child :global(td) {
    border-bottom: 0;
  }

  tbody tr:not(.plain) {
    transition: background-color var(--duration-fast) var(--ease-standard);
  }

  tbody tr:not(.plain):hover {
    background: var(--surface-hover);
  }

  .plain :global(td) {
    padding: 0;
    height: auto;
    white-space: normal;
  }

  .detail :global(td) {
    padding: var(--space-3) var(--space-4);
    background: var(--surface-sunken);
  }

  .footer {
    padding: var(--space-3) var(--space-4);
    border-top: 1px solid var(--border);
    background: var(--surface-sunken);
  }

  .stacked table,
  .stacked tbody,
  .stacked thead {
    display: block;
  }

  .stacked colgroup {
    display: none;
  }

  .stacked thead tr {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--row-h-header);
    padding: var(--space-3) var(--space-4);
    background: var(--surface-sunken);
    border-bottom: 1px solid var(--border);
  }

  .stacked th {
    height: auto;
    padding: 0;
    border: 0;
    background: none;
  }

  .stacked th:not(.sortable) {
    display: none;
  }

  .stacked:not(.sortable) thead {
    display: none;
  }

  .stacked th .sort {
    gap: var(--space-1);
    height: 26px;
    margin: 0;
    padding: 0 var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-full);
    background: var(--surface);
  }

  .stacked th .sort.active {
    border-color: var(--brand-border);
    background: var(--brand-soft);
    color: var(--brand);
  }

  .stacked th .arrow,
  .stacked th.right .arrow {
    position: static;
    transform: none;
  }

  .stacked th .sort:not(.active) .arrow {
    display: none;
  }

  .stacked tbody tr {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    column-gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid var(--border);
  }

  .stacked tbody tr:last-child {
    border-bottom: 0;
  }

  .stacked tbody tr.plain,
  .stacked tbody tr.plain :global(td) {
    display: block;
    padding: 0;
  }

  .stacked tbody tr:not(.plain) :global(td:not([hidden])) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    grid-column: 1 / -1;
    height: auto;
    min-height: 28px;
    padding: 0;
    border: 0;
    text-align: right;
  }

  .stacked tbody tr:not(.plain) :global(td:not([hidden]))::before {
    content: attr(data-label);
    flex: none;
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    text-align: left;
  }

  .stacked tbody tr:not(.plain) :global(td:first-child > *) {
    flex: 1 1 auto;
    min-width: 0;
  }

  .stacked tbody tr:not(.plain) :global(td:first-child) {
    grid-column: 1;
    justify-content: flex-start;
    min-height: var(--control-h-md);
    font-weight: 500;
    text-align: left;
  }

  .stacked tbody tr:not(.plain) :global(td:first-child)::before,
  .stacked.has-actions tbody tr:not(.plain) :global(td:last-child)::before {
    content: none;
  }

  .stacked.has-actions tbody tr:not(.plain) :global(td:last-child) {
    grid-column: 2;
    grid-row: 1;
  }

  .stacked tbody tr.skeleton-row :global(td:not(:first-child)) {
    display: none;
  }
</style>
