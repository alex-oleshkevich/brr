<script lang="ts">
  import { getSettings } from '$lib/api/settings';
  import { onMount } from 'svelte';
  import { api, unwrap } from '$lib/api/client';
  import { allExtensions, allTemplates } from '$lib/api/lists';
  import { liveQuery } from '$lib/api/live.svelte';
  import { count } from '$lib/format';
  import { byNumber, byText, matchesText, sortRows, takeParam, urlState } from '$lib/list.svelte';
  import AddExtensionDialog from '$lib/extensions/AddExtensionDialog.svelte';
  import AddToTemplatesDialog from '$lib/extensions/AddToTemplatesDialog.svelte';
  import { templateTitle } from '$lib/config/templates';
  import { saveBlob } from '$lib/download';
  import { settingsHref } from '$lib/settings/sections';
  import Button from '$lib/ui/Button.svelte';
  import Card from '$lib/ui/Card.svelte';
  import Dialog from '$lib/ui/Dialog.svelte';
  import FilterBar from '$lib/ui/FilterBar.svelte';
  import KeyValue from '$lib/ui/KeyValue.svelte';
  import Menu from '$lib/ui/Menu.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Table from '$lib/ui/Table.svelte';
  import { confirm } from '$lib/ui/confirm.svelte';
  import { toast } from '$lib/ui/toast.svelte';
  import type { components } from '$lib/api/schema';

  type ExtensionView = components['schemas']['ExtensionView'];

  const SOURCE_LABELS: Record<ExtensionView['source'], string> = {
    cws: 'Chrome Web Store',
    amo: 'Firefox Add-ons',
    local: 'Local file',
  };
  const ENGINE_LABELS: Record<ExtensionView['engine'], string> = { chromium: 'Chromium', camoufox: 'Camoufox' };

  const view = urlState({ q: '', engine: '', source: '', sort: 'name' });

  let adding = $state(false);
  let updating = $state<string | null>(null);
  let addingToTemplates = $state<ExtensionView | null>(null);
  let addToTemplatesOpen = $state(false);

  const list = liveQuery(allExtensions, { kinds: ['extension.*'] });
  const templates = liveQuery(allTemplates, { kinds: [] });
  const templateNames = $derived(new Map((templates.data ?? []).map((t) => [t.id, templateTitle(t)])));
  const templateName = (id: string) => templateNames.get(id) ?? id;
  const info = liveQuery(() => unwrap(api.GET('/v1/system/info')), { kinds: [] });
  const extensionId = liveQuery(async () => (await getSettings()).settings.server.extension_id, { kinds: ['settings.changed'] });
  let downloading = $state(false);

  async function downloadCompanion() {
    downloading = true;
    try {
      const out = await unwrap(api.GET('/v1/extensions/companion'));
      saveBlob(await (await fetch(`data:application/zip;base64,${out.file}`)).blob(), out.filename);
    } catch (e) {
      toast.apiError(e, "Couldn't download the companion extension");
    } finally {
      downloading = false;
    }
  }

  const compares = {
    name: byText((e: ExtensionView) => e.name),
    engine: byText((e: ExtensionView) => ENGINE_LABELS[e.engine]),
    source: byText((e: ExtensionView) => SOURCE_LABELS[e.source]),
    version: byText((e: ExtensionView) => e.latest_version),
    templates: byNumber((e: ExtensionView) => (e.template_ids ?? []).length),
    profiles: byNumber((e: ExtensionView) => e.profiles.length),
  };
  const filtering = $derived(view.q.trim() !== '' || view.engine !== '' || view.source !== '');
  const rows = $derived(
    list.data &&
      sortRows(
        list.data.filter(
          (e) => matchesText(view.q, e.name, e.source_ref) && (!view.engine || e.engine === view.engine) && (!view.source || e.source === view.source),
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
    if (takeParam('add')) adding = true;
  });

  async function checkUpdate(ext: ExtensionView) {
    if (updating) return;
    updating = ext.id;
    try {
      const out = await unwrap(api.POST('/v1/extensions/{extension_id}/update', { params: { path: { extension_id: ext.id } }, body: {} }));
      toast.success(out.updated ? `Updated to ${out.to}` : 'Already up to date');
    } catch (e) {
      toast.apiError(e, "Couldn't check for updates");
    } finally {
      updating = null;
    }
  }

  function openAddToTemplates(ext: ExtensionView) {
    addingToTemplates = ext;
    addToTemplatesOpen = true;
  }

  let refusing = $state<ExtensionView | null>(null);
  let refusalOpen = $state(false);

  async function remove(ext: ExtensionView) {
    // The daemon refuses while a Profile enables it; say so up front instead of confirming first.
    if (ext.profiles.length > 0) {
      refusing = ext;
      refusalOpen = true;
      return;
    }
    const templateNames = (ext.template_ids ?? []).map(templateName);
    const ok = await confirm({
      title: `Remove ${ext.name}?`,
      description: templateNames.length > 0 ? `It is removed from these templates, and they lose it: ${templateNames.join(', ')}.` : "It's removed from your extensions.",
      confirmLabel: 'Remove extension',
      tone: 'danger',
    });
    if (!ok) return;
    try {
      await unwrap(api.DELETE('/v1/extensions/{extension_id}', { params: { path: { extension_id: ext.id } } }));
      toast.success('Extension removed');
      list.reload();
    } catch (e) {
      toast.apiError(e, "Couldn't remove the extension");
    }
  }
</script>

<PageHeader title="Extensions" description="Add-ons your templates and profiles can use. Add one here, then turn it on in a template or profile.">
  {#snippet actions()}
    <Button variant="primary" icon="plus" onclick={() => (adding = true)}>Add extension</Button>
  {/snippet}
</PageHeader>

<AddExtensionDialog bind:open={adding} onadded={() => list.reload()} />
<AddToTemplatesDialog bind:open={addToTemplatesOpen} extension={addingToTemplates} onsaved={() => { templates.reload(); list.reload(); }} />

{#if refusalOpen && refusing}
  <Dialog bind:open={refusalOpen} title="Can't remove {refusing.name} yet">
    <p>These profiles have it turned on. Turn it off in each profile first, then remove it:</p>
    <ul class="profiles">
      {#each refusing.profiles as p (p.id)}
        <li><a href="/profiles/{p.id}?tab=settings">{p.name}</a></li>
      {/each}
    </ul>
    {#snippet footer()}
      <Button variant="primary" onclick={() => (refusalOpen = false)}>Close</Button>
    {/snippet}
  </Dialog>
{/if}

{#snippet clearAction()}
  <Button onclick={clearFilters}>Clear filters</Button>
{/snippet}

{#if list.data?.length}
  <FilterBar
    label="Filter extensions"
    placeholder="Filter by name"
    bind:query={view.q}
    filtered={filtering}
    onclear={clearFilters}
    shown={rows?.length ?? 0}
    total={list.data.length}
    noun="extension"
  >
    <Select label="Engine" hideLabel bind:value={view.engine} options={[{ value: '', label: 'Any engine' }, ...Object.entries(ENGINE_LABELS).map(([value, label]) => ({ value, label }))]} />
    <Select label="Source" hideLabel bind:value={view.source} options={[{ value: '', label: 'Any source' }, ...Object.entries(SOURCE_LABELS).map(([value, label]) => ({ value, label }))]} />
  </FilterBar>
{/if}

<Table
  caption="Extensions"
  columns={[
    { key: 'name', label: 'Name', width: '24%', sortable: true },
    { key: 'engine', label: 'Engine', width: '12%', sortable: true, priority: 2 },
    { key: 'source', label: 'Source', width: '15%', sortable: true, priority: 2 },
    { key: 'version', label: 'Version', width: '11%', sortable: true },
    { key: 'templates', label: 'Templates using it', width: '17%', sortable: true, descFirst: true, priority: 2 },
    { key: 'profiles', label: 'Profiles using it', width: '17%', sortable: true, descFirst: true, priority: 2 },
    { key: 'actions', label: 'Actions', width: '48px', srOnly: true },
  ]}
  {rows}
  bind:sort={view.sort}
  key={(row: ExtensionView) => row.id}
  loading={list.loading}
  error={list.error}
  onretry={() => list.reload()}
  empty={filtering
    ? { title: 'No matching extensions', description: 'Try another name, engine or source.', action: clearAction }
    : { title: 'No extensions yet', description: 'Add one from the Chrome Web Store, Firefox Add-ons or a file. Then turn it on for a profile.' }}
>
  {#snippet row(ext: ExtensionView)}
    <td>
      <span class="truncate">{ext.name}</span>
    </td>
    <td>{ENGINE_LABELS[ext.engine]}</td>
    <td>{SOURCE_LABELS[ext.source]}</td>
    <td class="num">{ext.latest_version ?? '—'}</td>
    <td class="truncate" title={(ext.template_ids ?? []).map(templateName).join(', ') || undefined}>
      {(ext.template_ids ?? []).length === 0 ? 'None' : (ext.template_ids ?? []).map(templateName).join(', ')}
    </td>
    <td class="truncate" title={ext.profiles.map((p) => p.name).join(', ') || undefined}>{ext.profiles.length === 0 ? 'None' : ext.profiles.map((p) => p.name).join(', ')}</td>

    <td>
      <Menu
        label="Actions for {ext.name}"
        items={[
          {
            label: updating === ext.id ? 'Updating…' : 'Update',
            disabled: updating === ext.id || ext.source === 'local',
            hint: ext.source === 'local' ? "Local-file extensions can't be checked for updates." : undefined,
            onselect: () => checkUpdate(ext),
          },
          { label: 'Add to templates…', onselect: () => openAddToTemplates(ext) },
          { label: 'Remove…', onselect: () => remove(ext) },
        ]}
      />
    </td>
  {/snippet}
</Table>

<div class="companion">
  <Card id="companion" title="Companion extension" description="Lets brr and your agents use tabs in the Chrome you already run. Only tabs you put in its blue brr group are shared.">
    <ol class="steps">
      <li>Download the zip and unzip it.</li>
      <li>Open <code>chrome://extensions</code>, turn on Developer mode, click Load unpacked and pick the unzipped folder.</li>
      <li>Click the brr icon in Chrome's toolbar, then Allow and connect. The browser appears under <a href="/browsers?view=attached">Browsers → Attached</a>.</li>
      {#if info.data?.auth.enabled}
        <li>brr has an operator key, so it only accepts the extension ID you allow. Copy the ID Chrome shows for the extension into <a href={settingsHref('general', 'server.extension_id')}>Settings → General</a>, then restart the daemon.</li>
      {/if}
    </ol>
    {#if info.data?.auth.enabled}
      <KeyValue items={[{ label: 'Allowed extension ID', value: extensionId.data ?? null, mono: true, copy: true }]} />
    {/if}
    <div class="download">
      <Button icon="download" loading={downloading} onclick={downloadCompanion}>Download companion zip</Button>
    </div>
  </Card>
</div>

<style>
  .companion {
    margin-top: var(--space-8);
  }

  .steps {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0 0 var(--space-4);
    padding-left: var(--space-5);
    max-width: 72ch;
  }

  .steps a {
    text-decoration: underline;
  }

  code {
    font-family: var(--font-mono);
    font-size: var(--text-sm-size);
  }

  .download {
    margin-top: var(--space-4);
  }

  .profiles {
    margin: var(--space-3) 0 0;
    padding-left: var(--space-5);
  }
</style>
