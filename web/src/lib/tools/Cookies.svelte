<script lang="ts">
  import { api, unwrap, type ApiError } from '$lib/api/client';
  import { liveQuery } from '$lib/api/live.svelte';
  import { refOf } from '$lib/events/data';
  import type { components } from '$lib/api/schema';
  import { absolute, clip } from '$lib/format';
  import { matchesText } from '$lib/list.svelte';
  import Button from '$lib/ui/Button.svelte';
  import Checkbox from '$lib/ui/Checkbox.svelte';
  import Disclosure from '$lib/ui/Disclosure.svelte';
  import FilterBar from '$lib/ui/FilterBar.svelte';
  import Input from '$lib/ui/Input.svelte';
  import Menu from '$lib/ui/Menu.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Table from '$lib/ui/Table.svelte';
  import { confirm } from '$lib/ui/confirm.svelte';
  import { toast } from '$lib/ui/toast.svelte';
  import { MAX_CELL, asApiError, tabPath, type Tab } from './tab';

  type Cookie = components['schemas']['Cookie'];
  type SameSite = components['schemas']['SameSite'];

  const COLUMNS = [
    { key: 'name', label: 'Name', width: '24%' },
    { key: 'value', label: 'Value' },
    { key: 'domain', label: 'Domain', width: '22%', priority: 2 as const },
    { key: 'expires', label: 'Expires', width: '120px', priority: 3 as const },
    { key: 'actions', label: 'Actions', width: '48px', srOnly: true },
  ];
  const SAME_SITE = [
    { value: 'Lax', label: 'Lax' },
    { value: 'Strict', label: 'Strict' },
    { value: 'None', label: 'None' },
  ];
  const EMPTY_FORM = { name: '', value: '', domain: '', path: '/', secure: false, httpOnly: false, sameSite: 'Lax' as SameSite };

  let { tab, readonly }: { tab: Tab; readonly: boolean } = $props();

  const tabId = $derived(tab.id);
  const jar = liveQuery(async () => (await unwrap(api.POST('/v1/tabs/{tab_id}/cookies_get', { params: tabPath(tabId), body: {} }))).cookies, {
    kinds: ['tab.navigated'],
    match: (e) => refOf(e, 'tab_id') === tabId,
  });

  let query = $state('');
  let editing = $state(false);
  let form = $state({ ...EMPTY_FORM });
  let saving = $state(false);
  let saveError = $state<ApiError | null>(null);

  const rows = $derived((jar.data ?? []).filter((c) => matchesText(query, c.name, c.domain, c.value)));

  // The daemon reports a session cookie as expiring at 0 or -1.
  const expires = (c: Cookie) => (c.expires > 0 ? absolute(c.expires * 1000) : 'Session');

  async function copy(text: string, what: string) {
    await navigator.clipboard.writeText(text);
    toast.success(`${what} copied`);
  }

  function edit(c: Cookie) {
    form = { name: c.name, value: c.value, domain: c.domain, path: c.path, secure: c.secure, httpOnly: c.httpOnly, sameSite: c.sameSite };
    saveError = null;
    editing = true;
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    saving = true;
    saveError = null;
    const { domain, ...rest } = form;
    try {
      await unwrap(api.POST('/v1/tabs/{tab_id}/cookies_set', { params: tabPath(tab.id), body: { cookies: [domain.trim() ? { ...rest, domain } : { ...rest, url: tab.url }] } }));
      toast.success(`Cookie ${clip(form.name, 60)} set`);
      form = { ...EMPTY_FORM };
      jar.reload();
    } catch (err) {
      saveError = asApiError(err);
    } finally {
      saving = false;
    }
  }

  async function clearAll() {
    const ok = await confirm({
      title: 'Clear every cookie?',
      description: "The browser forgets all its cookies, for every site, not only this page's. Signed-in sites sign out.",
      confirmLabel: 'Clear cookies',
      tone: 'danger',
    });
    if (!ok) return;

    try {
      await unwrap(api.POST('/v1/tabs/{tab_id}/cookies_clear', { params: tabPath(tab.id), body: {} }));
      toast.success('Cookies cleared');
      jar.reload();
    } catch (e) {
      toast.apiError(e, "Couldn't clear the cookies");
    }
  }
</script>

<div class="stack">
  <FilterBar bind:query label="Filter cookies" placeholder="Filter by name, domain or value" shown={rows.length} total={jar.data?.length ?? 0} noun="cookie" filtered={query.trim() !== ''}>
    {#snippet actions()}
      <Button size="sm" variant="ghost" icon="copy" disabled={!jar.data?.length} onclick={() => copy(JSON.stringify(jar.data, null, 2), 'Cookies')}>Copy as JSON</Button>
      <Button size="sm" variant="ghost" icon="refresh" onclick={() => jar.reload()}>Refresh</Button>
    {/snippet}
  </FilterBar>

  <Table
    caption="Cookies"
    columns={COLUMNS}
    {rows}
    key={(c: Cookie) => `${c.domain}\n${c.path}\n${c.name}`}
    loading={jar.loading}
    error={jar.error}
    onretry={() => jar.reload()}
    empty={{ title: jar.data?.length ? 'No cookies match' : 'This page has no cookies', compact: true }}
  >
    {#snippet row(c: Cookie)}
      <td class="truncate mono" title={clip(c.name, MAX_CELL)}>{clip(c.name, MAX_CELL)}</td>
      <td class="truncate mono" title={clip(c.value, MAX_CELL)}>{clip(c.value, MAX_CELL)}</td>
      <td class="truncate" title={c.domain}>{clip(c.domain, MAX_CELL)}</td>
      <td class="num">{expires(c)}</td>
      <td>
        <Menu
          label="Actions for {clip(c.name, 60)}"
          items={[
            { label: 'Copy value', onselect: () => copy(c.value, 'Value') },
            { label: 'Edit…', disabled: readonly, onselect: () => edit(c) },
          ]}
        />
      </td>
    {/snippet}
  </Table>

  <Disclosure summary="Set a cookie" bind:open={editing}>
    <form class="form" onsubmit={save}>
      <div class="pair">
        <Input label="Name" bind:value={form.name} required disabled={readonly} />
        <Input label="Value" bind:value={form.value} disabled={readonly} />
        <Input label="Domain" bind:value={form.domain} placeholder="This page's host" disabled={readonly} />
        <Input label="Path" bind:value={form.path} disabled={readonly} />
        <Select label="SameSite" bind:value={form.sameSite} options={SAME_SITE} disabled={readonly} />
      </div>
      <div class="flags">
        <Checkbox label="Secure" bind:checked={form.secure} disabled={readonly} />
        <Checkbox label="HttpOnly" bind:checked={form.httpOnly} disabled={readonly} />
      </div>
      {#if saveError}<p class="field-error" role="alert">Couldn't set the cookie: {saveError.message}</p>{/if}
      <div><Button type="submit" loading={saving} disabled={readonly || form.name.trim() === ''}>Set cookie</Button></div>
    </form>
  </Disclosure>

  <div><Button variant="ghost" disabled={readonly || !jar.data?.length} onclick={clearAll}>Clear all cookies…</Button></div>
</div>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .pair {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: var(--space-3);
  }

  .flags {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-5);
  }
</style>
