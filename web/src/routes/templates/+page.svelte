<script lang="ts">
  import { getSettings } from '$lib/api/settings';
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { ApiError, api, unwrap } from '$lib/api/client';
  import { allBuilds, allPools, allProfiles, allProxies, allTemplates } from '$lib/api/lists';
  import { liveQuery } from '$lib/api/live.svelte';
  import { count } from '$lib/format';
  import { byNumber, byText, matchesText, sortRows, takeParam, then, urlState } from '$lib/list.svelte';
  import NewProfileDialog from '$lib/profiles/NewProfileDialog.svelte';
  import { engineOf, type Settings } from '$lib/config/form';
  import { proxyName } from '$lib/config/proxy';
  import { NAME_HINT, templatePurpose, templateSlug, templateTitle, uniqueCopyName, type Template } from '$lib/config/templates';
  import Badge from '$lib/ui/Badge.svelte';
  import Button from '$lib/ui/Button.svelte';
  import Dialog from '$lib/ui/Dialog.svelte';
  import FilterBar from '$lib/ui/FilterBar.svelte';
  import Input from '$lib/ui/Input.svelte';
  import Menu from '$lib/ui/Menu.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Table from '$lib/ui/Table.svelte';
  import { confirm } from '$lib/ui/confirm.svelte';
  import { toast } from '$lib/ui/toast.svelte';
  import { profileNameError } from '$lib/profiles/restore';

  const ENGINE_LABELS = { chromium: 'Chromium', camoufox: 'Camoufox' } as const;
  const SOURCE_LABELS = { builtin: 'Built-in', yours: 'Yours' } as const;

  const view = urlState({ q: '', engine: '', source: '', sort: 'name' });

  let creatingProfile = $state(false);
  let createTemplateId = $state<string | undefined>(undefined);
  let duplicating = $state<Template | null>(null);
  let duplicateName = $state('');
  let duplicateOpen = $state(false);
  let duplicateBusy = $state(false);
  let duplicateError = $state<string | null>(null);
  let newOpen = $state(false);
  let newName = $state('');
  let newBase = $state('');
  let newBusy = $state(false);
  let newError = $state<string | null>(null);

  const duplicateNameError = $derived(duplicateName.trim() === '' ? null : profileNameError(duplicateName.trim()));
  const newNameError = $derived(newName.trim() === '' ? null : profileNameError(newName.trim()));

  const list = liveQuery(allTemplates, { kinds: [] });
  $effect(() => {
    const refresh = () => list.reload();
    window.addEventListener('focus', refresh);
    return () => window.removeEventListener('focus', refresh);
  });
  const buildsQuery = liveQuery(allBuilds, { kinds: ['build.*'] });
  const profilesQuery = liveQuery(allProfiles, { kinds: ['profile.*'] });
  const proxiesQuery = liveQuery(allProxies, { kinds: [] });
  const poolsQuery = liveQuery(allPools, { kinds: [] });
  const settingsQuery = liveQuery(async () => (await getSettings()).settings, { kinds: [] });

  const builtins = $derived((list.data ?? []).filter((t) => t.builtin));
  const yours = $derived((list.data ?? []).filter((t) => !t.builtin));
  const profileCount = $derived.by(() => {
    const counts = new Map<string, number>();
    const oneshotName = settingsQuery.data?.oneshot.profile ?? 'oneshot';
    for (const p of profilesQuery.data ?? []) {
      if (p.builtin || p.name === oneshotName) continue;
      if (p.template_id) counts.set(p.template_id, (counts.get(p.template_id) ?? 0) + 1);
    }
    return counts;
  });

  function proxyLabel(settings: Settings): string {
    const choice = settings.proxy;
    if (!choice) return 'No proxy';
    if ('proxy_id' in choice) {
      const proxy = (proxiesQuery.data ?? []).find((p) => p.id === choice.proxy_id);
      return proxy ? proxyName(proxy) : 'Proxy';
    }
    if ('pool_id' in choice) {
      const pool = (poolsQuery.data ?? []).find((p) => p.id === choice.pool_id);
      return pool ? `Pool: ${pool.name}` : 'Proxy pool';
    }
    return 'Proxy';
  }

  const engine = (t: Template) => engineOf(t.settings, buildsQuery.data ?? []);
  const display = (t: Template) => t.settings.display[0].toUpperCase() + t.settings.display.slice(1);

  const compares = {
    name: then(
      byNumber((t: Template) => Number(t.builtin)),
      byText((t: Template) => templateTitle(t)),
    ),
    engine: byText((t: Template) => ENGINE_LABELS[engine(t)]),
    display: byText(display),
    proxy: byText((t: Template) => proxyLabel(t.settings)),
    extensions: byNumber((t: Template) => (t.extensions ?? []).length),
    profiles: byNumber((t: Template) => profileCount.get(t.id) ?? 0),
  };
  const filtering = $derived(view.q.trim() !== '' || view.engine !== '' || view.source !== '');
  const rows = $derived(
    list.data &&
      sortRows(
        list.data.filter(
          (t) =>
            matchesText(view.q, templateTitle(t), t.name, templatePurpose(t)) &&
            (!view.engine || engine(t) === view.engine) &&
            (!view.source || t.builtin === (view.source === 'builtin')),
        ),
        view.sort,
        compares,
      ),
  );

  function clearFilters() {
    view.q = '';
    view.engine = '';
    view.source = '';
  }

  onMount(() => {
    if (takeParam('new')) openNew();
  });

  function newFromTemplate(t: Template) {
    createTemplateId = t.id;
    creatingProfile = true;
  }

  function openDuplicate(t: Template) {
    duplicating = t;
    const base = t.builtin ? templateSlug(templateTitle(t)) : t.name;
    duplicateName = uniqueCopyName(base, new Set((list.data ?? []).map((x) => x.name)));
    duplicateError = null;
    duplicateOpen = true;
  }

  async function duplicate(event: SubmitEvent) {
    event.preventDefault();
    if (!duplicating || !duplicateName.trim() || duplicateBusy) return;
    duplicateBusy = true;
    duplicateError = null;
    try {
      const created = await unwrap(
        api.POST('/v1/templates', { body: { name: duplicateName.trim(), settings: duplicating.settings, extensions: duplicating.extensions ?? [], description: duplicating.description } }),
      );
      toast.success('Template duplicated');
      duplicateOpen = false;
      list.reload();
      await goto(`/templates/${created.id}`);
    } catch (e) {
      if (e instanceof ApiError && (e.code === 'Conflict' || (e.code === 'InvalidArgument' && e.details?.field === 'name'))) {
        duplicateError = e.message;
      } else {
        toast.apiError(e, "Couldn't duplicate the template");
      }
    } finally {
      duplicateBusy = false;
    }
  }

  async function remove(t: Template) {
    const ok = await confirm({
      title: `Delete ${templateTitle(t)}?`,
      description: 'Profiles made from it keep their settings. New profiles can no longer be made from it.',
      confirmLabel: 'Delete template',
      tone: 'danger',
    });
    if (!ok) return;
    try {
      await unwrap(api.DELETE('/v1/templates/{template}', { params: { path: { template: t.id } } }));
      toast.success('Template deleted');
      list.reload();
    } catch (e) {
      toast.apiError(e, "Couldn't delete the template");
    }
  }

  function openNew() {
    newName = '';
    newError = null;
    newBase = builtins[0]?.id ?? '';
    newOpen = true;
  }

  let lastSuggestion = $state('');
  $effect(() => {
    if (!newOpen) return;
    const base = builtins.find((t) => t.id === newBase);
    const suggestion =
      newBase === 'blank-chromium' ? 'chrome-defaults' : newBase === 'blank-camoufox' ? 'camoufox-defaults' : base ? templateSlug(templateTitle(base)) : '';
    if (suggestion && (newName === '' || newName === lastSuggestion)) newName = suggestion;
    lastSuggestion = suggestion;
  });

  async function createTemplate(event: SubmitEvent) {
    event.preventDefault();
    if (!newName.trim() || newBusy) return;
    const blankEngine = newBase === 'blank-chromium' ? 'chromium' : newBase === 'blank-camoufox' ? 'camoufox' : null;
    const base = blankEngine
      ? builtins.find((t) => engineOf(t.settings, buildsQuery.data ?? []) === blankEngine)
      : builtins.find((t) => t.id === newBase) ?? yours.find((t) => t.id === newBase);
    if (!base) {
      newError = 'Choose a starting point.';
      return;
    }
    newBusy = true;
    newError = null;
    try {
      const created = await unwrap(
        api.POST('/v1/templates', {
          body: { name: newName.trim(), settings: base.settings, extensions: blankEngine ? [] : (base.extensions ?? []) },
        }),
      );
      toast.success('Template created');
      newOpen = false;
      list.reload();
      await goto(`/templates/${created.id}`);
    } catch (e) {
      if (e instanceof ApiError && (e.code === 'Conflict' || (e.code === 'InvalidArgument' && e.details?.field === 'name'))) {
        newError = e.message;
      } else {
        toast.apiError(e, "Couldn't create the template");
      }
    } finally {
      newBusy = false;
    }
  }
</script>

<PageHeader title="Templates" description="Starting points for new profiles. A profile copies its template once and does not follow later changes.">
  {#snippet actions()}
    <Button variant="primary" icon="plus" onclick={openNew}>New template</Button>
  {/snippet}
</PageHeader>

<NewProfileDialog bind:open={creatingProfile} templateId={createTemplateId} />

<Dialog bind:open={duplicateOpen} title="Duplicate template">
  <form id="duplicate-template-form" onsubmit={duplicate}>
    <Input label="Name" bind:value={duplicateName} required error={duplicateError ?? duplicateNameError} hint={NAME_HINT} />
  </form>
  {#snippet footer()}
    <Button onclick={() => (duplicateOpen = false)} disabled={duplicateBusy}>Cancel</Button>
    <Button variant="primary" type="submit" form="duplicate-template-form" loading={duplicateBusy} disabled={!duplicateName.trim() || duplicateNameError !== null}>Duplicate</Button>
  {/snippet}
</Dialog>

<Dialog bind:open={newOpen} title="New template" size="lg">
  <form id="new-template-form" onsubmit={createTemplate}>
    <div class="fields">
      <div class="field">
        <span class="field-label" id="new-template-base-label">Start from</span>
        <div class="options" role="radiogroup" aria-labelledby="new-template-base-label">
          {#each builtins as t (t.id)}
            <label class="option" class:selected={newBase === t.id}>
              <input type="radio" name="base" value={t.id} bind:group={newBase} />
              <span>
                <span class="option-name">{templateTitle(t)}</span>
                {#if templatePurpose(t)}<span class="option-summary">{templatePurpose(t)}</span>{/if}
              </span>
            </label>
          {/each}
          <label class="option" class:selected={newBase === 'blank-chromium'}>
            <input type="radio" name="base" value="blank-chromium" bind:group={newBase} />
            <span class="option-name">Start from Chrome defaults</span>
          </label>
          <label class="option" class:selected={newBase === 'blank-camoufox'}>
            <input type="radio" name="base" value="blank-camoufox" bind:group={newBase} />
            <span class="option-name">Start from Camoufox defaults</span>
          </label>
        </div>
      </div>
      <Input label="Name" bind:value={newName} required error={newError ?? newNameError} hint={NAME_HINT} />
    </div>
  </form>
  {#snippet footer()}
    <Button onclick={() => (newOpen = false)} disabled={newBusy}>Cancel</Button>
    <Button variant="primary" type="submit" form="new-template-form" loading={newBusy} disabled={!newName.trim() || !newBase || newNameError !== null}>Create template</Button>
  {/snippet}
</Dialog>

{#snippet clearAction()}
  <Button onclick={clearFilters}>Clear filters</Button>
{/snippet}

{#if list.data?.length}
  <FilterBar
    label="Filter templates"
    placeholder="Filter by name"
    bind:query={view.q}
    filtered={filtering}
    onclear={clearFilters}
    shown={rows?.length ?? 0}
    total={list.data.length}
    noun="template"
  >
    <Select label="Engine" hideLabel bind:value={view.engine} options={[{ value: '', label: 'Any engine' }, ...Object.entries(ENGINE_LABELS).map(([value, label]) => ({ value, label }))]} />
    <Select label="Source" hideLabel bind:value={view.source} options={[{ value: '', label: 'Built-in and yours' }, ...Object.entries(SOURCE_LABELS).map(([value, label]) => ({ value, label }))]} />
  </FilterBar>
{/if}

<Table
  caption="Templates"
  columns={[
    { key: 'name', label: 'Name', width: '34%', sortable: true },
    { key: 'engine', label: 'Engine', width: '12%', sortable: true, priority: 2 },
    { key: 'display', label: 'Display', width: '11%', sortable: true, priority: 2 },
    { key: 'proxy', label: 'Proxy', width: '15%', sortable: true, priority: 2 },
    { key: 'extensions', label: 'Extensions', width: '11%', align: 'right', sortable: true, descFirst: true, priority: 2 },
    { key: 'profiles', label: 'Profiles', width: '11%', align: 'right', sortable: true, descFirst: true },
    { key: 'actions', label: 'Actions', width: '48px', srOnly: true },
  ]}
  {rows}
  bind:sort={view.sort}
  key={(row: Template) => row.id}
  loading={list.loading && !list.data}
  error={list.data ? null : list.error}
  onretry={() => list.reload()}
  empty={filtering
    ? { title: 'No matching templates', description: 'Try another name, engine or source.', action: clearAction }
    : { title: 'No templates yet', description: 'Built-in templates appear here once brr has loaded them.' }}
>
  {#snippet row(t: Template)}
    <td>
      <span class="name">
        <a class="truncate" href="/templates/{t.id}" title={templatePurpose(t) || undefined}>{templateTitle(t)}</a>
        {#if t.builtin}<Badge>Built-in</Badge>{/if}
      </span>
    </td>
    <td>{ENGINE_LABELS[engine(t)]}</td>
    <td>{display(t)}</td>
    <td class="truncate" title={proxyLabel(t.settings)}>{proxyLabel(t.settings)}</td>
    <td class="num right">{(t.extensions ?? []).length}</td>
    <td class="num right">{profileCount.get(t.id) ?? 0}</td>
    <td>
      <Menu
        label="Actions for {templateTitle(t)}"
        items={[
          t.builtin
            ? { label: 'Duplicate', onselect: () => openDuplicate(t) }
            : { label: 'Edit', onselect: () => goto(`/templates/${t.id}`) },
          ...(t.builtin ? [] : [{ label: 'Duplicate…', onselect: () => openDuplicate(t) }]),
          { label: 'New profile from this', onselect: () => newFromTemplate(t) },
          ...(!t.builtin ? ['separator' as const, { label: 'Delete…', tone: 'danger' as const, onselect: () => remove(t) }] : []),
        ]}
      />
    </td>
  {/snippet}
</Table>

<style>
  .name {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .name a {
    min-width: 0;
    font-weight: 500;
  }

  .name :global(.badge) {
    flex: none;
  }

  .fields {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .options {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .option {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: 48px;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    cursor: pointer;
  }

  .option.selected {
    border-color: var(--brand);
    background: var(--brand-soft);
  }

  .option input {
    accent-color: var(--brand);
  }

  .option-name {
    display: block;
    font-weight: 500;
  }

  .option-summary {
    display: block;
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }
</style>
