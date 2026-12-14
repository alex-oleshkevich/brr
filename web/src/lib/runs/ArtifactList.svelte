<script lang="ts">
  import { untrack } from 'svelte';
  import { api, unwrap } from '$lib/api/client';
  import { allProfiles } from '$lib/api/lists';
  import { liveQuery } from '$lib/api/live.svelte';
  import { pagedQuery } from '$lib/api/paged.svelte';
  import type { components } from '$lib/api/schema';
  import { clock } from '$lib/clock.svelte';
  import { absolute, bytes, relative } from '$lib/format';
  import { urlState } from '$lib/list.svelte';
  import Badge from '$lib/ui/Badge.svelte';
  import Button from '$lib/ui/Button.svelte';
  import FilterBar from '$lib/ui/FilterBar.svelte';
  import Menu from '$lib/ui/Menu.svelte';
  import PagedFooter from '$lib/ui/PagedFooter.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Table from '$lib/ui/Table.svelte';
  import { confirm } from '$lib/ui/confirm.svelte';
  import { toast } from '$lib/ui/toast.svelte';

  type Artifact = components['schemas']['Artifact'];
  type Kind = components['schemas']['ArtifactKind'];

  const KINDS: { value: Kind; label: string; one: string }[] = [
    { value: 'download', label: 'Downloads', one: 'Download' },
    { value: 'screenshot', label: 'Screenshots', one: 'Screenshot' },
    { value: 'pdf', label: 'PDFs', one: 'PDF' },
    { value: 'mhtml', label: 'MHTML', one: 'MHTML' },
    { value: 'har', label: 'HAR', one: 'HAR' },
    { value: 'html', label: 'HTML', one: 'HTML' },
    { value: 'markdown', label: 'Markdown', one: 'Markdown' },
  ];
  const PAGE = 100;
  const FILE_KINDS = ['artifact.*', 'download.completed', 'download.cancelled', 'retention.sweep_completed'];

  // Scoped to one browser (its page, its run) the list is short and needs no filters or Profile column.
  let { instanceId }: { instanceId?: string } = $props();

  // A mount is scoped or not for its whole life; only which browser it shows can change.
  const scoped = untrack(() => instanceId !== undefined);
  const view = scoped ? { q: '', kind: '', profile: '', browser: '' } : urlState({ q: '', kind: '', profile: '', browser: '' });

  const profiles = liveQuery(allProfiles, { kinds: ['profile.*'] });
  const list = pagedQuery(
    async (cursor) => {
      const out = await unwrap(
        api.GET('/v1/artifacts', {
          params: {
            query: {
              limit: PAGE,
              cursor,
              kind: (view.kind || undefined) as Kind | undefined,
              profile_id: view.profile || undefined,
              instance_id: instanceId ?? (view.browser || undefined),
            },
          },
        }),
      );
      return { items: out.artifacts, next: out.next_cursor };
    },
    { kinds: FILE_KINDS, key: (a) => a.id, moreError: "Couldn't load more files" },
  );

  const profileName = $derived(new Map((profiles.data ?? []).map((p) => [p.id, p.name])));
  // The built-in one-off profile is brr's, not the user's: it stays out of the picker.
  const profileOptions = $derived([
    { value: '', label: 'All profiles' },
    ...(profiles.data ?? []).filter((p) => !p.builtin).map((p) => ({ value: p.id, label: p.name })),
  ]);
  const kindOptions = [{ value: '', label: 'All types' }, ...KINDS.map(({ value, label }) => ({ value, label }))];
  const kindLabel = (k: string) => KINDS.find((o) => o.value === k)?.one ?? k;
  const fileName = (a: Artifact) => a.filename || `${kindLabel(a.kind)} · ${absolute(a.created_at)}`;
  const contentUrl = (a: Artifact) => `/v1/artifacts/${a.id}/content`;
  const profileLabel = (a: Artifact) => (a.profile_id ? (profileName.get(a.profile_id) ?? 'Deleted profile') : 'None');

  const filtering = $derived(view.q.trim() !== '' || view.kind !== '' || view.profile !== '' || view.browser !== '');
  const rows = $derived(list.items?.filter((a) => !view.q.trim() || fileName(a).toLowerCase().includes(view.q.trim().toLowerCase())));

  const columns = [
    { key: 'name', label: 'Name' },
    { key: 'kind', label: 'Type', width: '128px' },
    ...(scoped ? [] : [{ key: 'profile', label: 'Profile', width: '20%', priority: 2 as const }]),
    { key: 'size', label: 'Size', width: '96px', align: 'right' as const },
    { key: 'saved', label: 'Saved', width: '120px', priority: 2 as const },
    { key: 'actions', label: 'Actions', srOnly: true },
  ];

  function clearFilters() {
    view.q = '';
    view.kind = '';
    view.profile = '';
    view.browser = '';
  }

  function download(a: Artifact) {
    const link = document.createElement('a');
    link.href = contentUrl(a);
    link.download = fileName(a);
    link.click();
  }

  async function remove(a: Artifact) {
    const ok = await confirm({
      title: `Delete ${fileName(a)}?`,
      description: "The stored file is deleted. This can't be undone.",
      confirmLabel: 'Delete file',
      tone: 'danger',
    });
    if (!ok) return;

    try {
      await unwrap(api.DELETE('/v1/artifacts/{artifact_id}', { params: { path: { artifact_id: a.id } } }));
      toast.success('File deleted');
      list.reload();
    } catch (e) {
      toast.apiError(e, "Couldn't delete the file");
    }
  }
</script>

{#snippet clearAction()}
  <Button onclick={clearFilters}>Clear filters</Button>
{/snippet}

{#snippet more()}
  <PagedFooter {list} />
{/snippet}

{#if !scoped}
  <FilterBar
    label="Filter files"
    placeholder="Filter by name"
    bind:query={view.q}
    filtered={filtering}
    onclear={clearFilters}
    shown={rows?.length ?? 0}
    total={list.items?.length ?? 0}
    noun="file"
  >
    <Select label="Type" hideLabel bind:value={view.kind} options={kindOptions} />
    <Select label="Profile" hideLabel bind:value={view.profile} options={profileOptions} />
    {#if view.browser}<Button onclick={() => (view.browser = '')}>One browser only · Show all</Button>{/if}
  </FilterBar>
{/if}

<Table
  caption="Files"
  {columns}
  {rows}
  key={(a: Artifact) => a.id}
  loading={list.loading}
  error={list.error}
  onretry={() => list.reload()}
  empty={filtering
    ? { title: 'No files match these filters.', action: clearAction }
    : scoped
      ? { title: 'No files yet. Screenshots, PDFs and downloads from this browser appear here.', compact: true }
      : { title: 'No files yet', description: 'Agents save screenshots, PDFs and recordings here (return=url). `brr shot -o` saves locally only.' }}
  footer={list.hasMore || list.capped ? more : undefined}
>
  {#snippet row(a: Artifact)}
    <td class="truncate">
      <a href={contentUrl(a)} target="_blank" rel="noopener" title={fileName(a)}>{fileName(a)}</a>
    </td>
    <td><Badge>{kindLabel(a.kind)}</Badge></td>
    {#if !scoped}<td class="truncate" title={profileLabel(a)}>{profileLabel(a)}</td>{/if}
    <td class="num right">{bytes(a.size_bytes)}</td>
    <td title={absolute(a.created_at)}>{relative(a.created_at, clock.now)}</td>
    <td>
      <Menu
        label="Actions for {fileName(a)}"
        items={[
          { label: 'Open', onselect: () => window.open(contentUrl(a), '_blank', 'noopener') },
          { label: 'Download', onselect: () => download(a) },
          'separator',
          { label: 'Delete…', tone: 'danger', onselect: () => remove(a) },
        ]}
      />
    </td>
  {/snippet}
</Table>
