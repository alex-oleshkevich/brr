<script lang="ts">
  import { getSettings } from '$lib/api/settings';
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import { api, unwrap } from '$lib/api/client';
  import { allCredentials, allProfiles } from '$lib/api/lists';
  import { liveQuery } from '$lib/api/live.svelte';
  import { byNumber, byText, matchesText, sortRows, takeParam, urlState } from '$lib/list.svelte';
  import { clock } from '$lib/clock.svelte';
  import BitwardenDialog from '$lib/credentials/BitwardenDialog.svelte';
  import BitwardenPanel from '$lib/credentials/BitwardenPanel.svelte';
  import CredentialSheet from '$lib/credentials/CredentialSheet.svelte';
  import ImportCsvDialog from '$lib/credentials/ImportCsvDialog.svelte';
  import LinkDialog from '$lib/credentials/LinkDialog.svelte';
  import { relative } from '$lib/format';
  import { settingsHref } from '$lib/settings/sections';
  import Badge from '$lib/ui/Badge.svelte';
  import Button from '$lib/ui/Button.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import FilterBar from '$lib/ui/FilterBar.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Menu from '$lib/ui/Menu.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';
  import StateBadge from '$lib/ui/StateBadge.svelte';
  import Table from '$lib/ui/Table.svelte';
  import { confirm } from '$lib/ui/confirm.svelte';
  import { toast } from '$lib/ui/toast.svelte';
  import type { components } from '$lib/api/schema';

  type Credential = components['schemas']['Credential'];
  type Profile = components['schemas']['Profile'];

  const LINKED_LABELS = { linked: 'Linked to a profile', unlinked: 'Not linked' } as const;
  const SOURCE_LABELS: Record<Credential['source'], string> = { local: 'Stored in brr', bitwarden: 'Bitwarden' };

  const view = urlState({ q: '', source: '', linked: '', sort: 'site' });
  const current = $derived(page.url.searchParams.get('view') === 'bitwarden' ? 'bitwarden' : 'logins');

  let dialogOpen = $state(false);
  let editing = $state<Credential | null>(null);
  let importOpen = $state(false);
  let bitwardenOpen = $state(false);
  let linkOpen = $state(false);
  let linking = $state<Credential | null>(null);

  const list = liveQuery(allCredentials, { kinds: ['login.*', 'profile.*'] });
  const profilesQuery = liveQuery(allProfiles, { kinds: ['profile.*'] });

  const bitwarden = liveQuery(() => unwrap(api.GET('/v1/bitwarden/status')), { kinds: ['bitwarden.synced', 'bitwarden.sync_failed'] });
  const settings = liveQuery(async () => (await getSettings()).settings.bitwarden, { kinds: ['settings.changed'] });

  const tabs = $derived(
    (['logins', 'bitwarden'] as const).map((id) => {
      const url = new URL(page.url);
      if (id === 'logins') url.searchParams.delete('view');
      else url.searchParams.set('view', id);
      return {
        label: id === 'logins' ? 'Logins' : 'Bitwarden',
        href: url.pathname + url.search,
        current: id === current,
        count: id === 'logins' ? list.data?.length : undefined,
      };
    }),
  );

  const profiles = $derived(profilesQuery.data ?? []);
  const linkable = $derived(profiles.filter((p) => !p.builtin));
  const profileNames = $derived(new Map(profiles.map((p) => [p.id, p.name])));
  const profileName = (id: string) => profileNames.get(id) ?? id;

  const compares = {
    site: byText((c: Credential) => c.site),
    username: byText((c: Credential) => c.username),
    profiles: byNumber((c: Credential) => c.profile_ids.length),
    login: byNumber((c: Credential) => c.last_login?.at),
  };
  const filtering = $derived(view.q.trim() !== '' || view.source !== '' || view.linked !== '');
  const rows = $derived(
    list.data &&
      sortRows(
        list.data.filter(
          (c) =>
            matchesText(view.q, c.site, c.username, ...c.profile_ids.map(profileName)) &&
            (!view.source || c.source === view.source) &&
            (!view.linked || (c.profile_ids.length > 0) === (view.linked === 'linked')),
        ),
        view.sort,
        compares,
      ),
  );

  function clearFilters() {
    view.q = '';
    view.source = '';
    view.linked = '';
  }

  onMount(() => {
    if (takeParam('add')) add();
  });

  function add() {
    editing = null;
    dialogOpen = true;
  }

  function edit(cred: Credential) {
    editing = cred;
    dialogOpen = true;
  }

  function link(cred: Credential) {
    linking = cred;
    linkOpen = true;
  }

  // Login checks of the linked Profiles that use this login; they stop working once it is gone.
  async function affectedChecks(cred: Credential): Promise<string[] | null> {
    try {
      const perProfile = await Promise.all(
        cred.profile_ids.map(async (id) => {
          const out = await unwrap(api.GET('/v1/profiles/{profile}/login-checks', { params: { path: { profile: id } } }));
          return out.login_checks.filter((c) => c.credential_id === cred.id).map((c) => `${profileName(id)}: ${c.url}`);
        }),
      );
      return perProfile.flat();
    } catch {
      return null;
    }
  }

  async function remove(cred: Credential) {
    const names = cred.profile_ids.map(profileName);
    const checks = await affectedChecks(cred);
    const linked = names.length === 0 ? "It isn't linked to any Profile." : `It is linked to ${names.join(', ')}.`;
    const effect =
      checks === null
        ? ' Login checks that use it stop working.'
        : checks.length === 0
          ? ' No login checks use it.'
          : ` These login checks stop working: ${checks.join('; ')}.`;
    dialogOpen = false;
    const ok = await confirm({
      title: `Delete the login for ${cred.site}?`,
      description: `${linked}${effect} The stored password is gone for good.`,
      confirmLabel: 'Delete login',
      tone: 'danger',
      typeToConfirm: 'delete',
    });
    if (!ok) return;
    try {
      await unwrap(api.DELETE('/v1/credentials/{credential_id}', { params: { path: { credential_id: cred.id } } }));
      toast.success('Login deleted');
      list.reload();
    } catch (e) {
      toast.apiError(e, "Couldn't delete the login");
    }
  }
</script>

<PageHeader title="Logins" description="A stored username, password and optional one-time code that brr types into a site for a Profile. Secrets are never shown here or to agents." {tabs}>
  {#snippet actions()}
    {#if current === 'logins'}
      {#if bitwarden.data?.connected}
        <Button onclick={() => (bitwardenOpen = true)}>Add from Bitwarden</Button>
      {/if}
      <Button onclick={() => (importOpen = true)}>Import CSV</Button>
      <Button variant="primary" icon="plus" onclick={add}>Add login</Button>
    {/if}
  {/snippet}
</PageHeader>

<CredentialSheet bind:open={dialogOpen} credential={editing} profiles={linkable} onsaved={() => list.reload()} ondelete={remove} />
<ImportCsvDialog bind:open={importOpen} onsaved={() => list.reload()} />
<BitwardenDialog bind:open={bitwardenOpen} profiles={linkable} onsaved={() => list.reload()} />
<LinkDialog bind:open={linkOpen} credential={linking} profiles={linkable} onsaved={() => list.reload()} />

{#snippet clearAction()}
  <Button onclick={clearFilters}>Clear filters</Button>
{/snippet}

{#if current === 'bitwarden'}
  {#if bitwarden.loading && !bitwarden.data}
    <div aria-busy="true"><Skeleton height="240px" radius="var(--radius-lg)" /></div>
  {:else if bitwarden.error && !bitwarden.data}
    <EmptyState tone="danger" title="Couldn't load the Bitwarden connection" description={bitwarden.error.message}>
      {#snippet action()}<Button onclick={() => bitwarden.reload()}>Retry</Button>{/snippet}
    </EmptyState>
  {:else if bitwarden.data}
    <BitwardenPanel status={bitwarden.data} serverUrl={settings.data?.server_url} onchange={() => (bitwarden.reload(), settings.reload(), list.reload())} />
    {#if settings.data}
      <p class="note">
        brr re-reads the vault every {settings.data.sync_interval_min} min. <a href={settingsHref('logins', 'bitwarden.sync_interval_min')}>Change in Settings</a>
      </p>
    {/if}
  {/if}
{:else}
  {#if list.data?.length}
    <FilterBar
      label="Filter logins"
      placeholder="Filter by site, username or profile"
      bind:query={view.q}
      filtered={filtering}
      onclear={clearFilters}
      shown={rows?.length ?? 0}
      total={list.data.length}
      noun="login"
    >
      <Select label="Stored in" hideLabel bind:value={view.source} options={[{ value: '', label: 'Any source' }, ...Object.entries(SOURCE_LABELS).map(([value, label]) => ({ value, label }))]} />
      <Select label="Linked" hideLabel bind:value={view.linked} options={[{ value: '', label: 'Linked or not' }, ...Object.entries(LINKED_LABELS).map(([value, label]) => ({ value, label }))]} />
    </FilterBar>
  {/if}

  <Table
    caption="Logins"
    columns={[
      { key: 'site', label: 'Site', width: '28%', sortable: true },
      { key: 'username', label: 'Username', width: '20%', sortable: true },
      { key: 'profiles', label: 'Profiles', width: '26%', sortable: true, descFirst: true, priority: 2 },
      { key: 'login', label: 'Last login', width: '18%', sortable: true, descFirst: true, priority: 2 },
      { key: 'actions', label: 'Actions', width: '48px', srOnly: true },
    ]}
    {rows}
    bind:sort={view.sort}
    key={(row: Credential) => row.id}
    loading={list.loading && !list.data}
    error={list.data ? null : list.error}
    onretry={() => list.reload()}
    empty={filtering
      ? { title: 'No matching logins', description: 'Try another site, username or filter.', action: clearAction }
      : { title: 'No logins yet', description: 'Add a login, import a password export from Chrome or Firefox, or connect Bitwarden.' }}
  >
    {#snippet row(cred: Credential)}
      <td class="link-cell">
        <span class="site">
          <button type="button" class="open truncate" title={cred.site} onclick={() => edit(cred)}>{cred.site}</button>
          {#if cred.source === 'bitwarden'}<Badge>Bitwarden</Badge>{/if}
          {#if cred.passkeys.length > 0}<Badge>Passkey · {[...new Set(cred.passkeys.map((p) => p.rp_id))].join(', ')}</Badge>{/if}
        </span>
      </td>
      <td class="truncate">{cred.username}</td>
      <td class="above">
        {#if cred.profile_ids.length === 0}
          <span class="not-linked">Not linked</span>
        {:else}
          <span class="profiles">
            {#each cred.profile_ids.slice(0, 2) as id (id)}<a class="truncate" href="/profiles/{id}?tab=logins">{profileName(id)}</a>{/each}
            {#if cred.profile_ids.length > 2}<span class="more" title={cred.profile_ids.slice(2).map(profileName).join(', ')}>+{cred.profile_ids.length - 2}</span>{/if}
          </span>
        {/if}
      </td>
      <td>
        {#if cred.last_login}
          <span class="login">
            <StateBadge kind="login" state={cred.last_login.ok ? 'ok' : 'failed'} />
            <span>{relative(cred.last_login.at, clock.now)}</span>
          </span>
        {:else}
          <span class="not-linked">Never</span>
        {/if}
      </td>
      <td class="above">
        <Menu
          label="Actions for {cred.site}"
          items={[
            { label: 'Edit…', onselect: () => edit(cred) },
            { label: 'Link to profiles…', onselect: () => link(cred) },
            { label: 'Delete…', tone: 'danger', onselect: () => remove(cred) },
          ]}
        />
      </td>
    {/snippet}
  </Table>
{/if}

<style>
  /* The site opens the login from anywhere on the row; the profile links and the menu sit above it. */
  :global(tr:has(> td.link-cell)) {
    position: relative;
    cursor: pointer;
  }

  .site {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .site :global(.badge) {
    flex: none;
  }

  .open {
    min-width: 0;
    padding: 0;
    background: none;
    border: 0;
    color: var(--text);
    font: inherit;
    font-weight: 500;
    text-align: left;
    cursor: pointer;
  }

  .open::after {
    content: '';
    position: absolute;
    inset: 0;
  }

  .open:hover {
    color: var(--brand);
  }

  .open:focus-visible {
    outline: none;
  }

  .open:focus-visible::after {
    outline: 2px solid var(--ring);
    outline-offset: -2px;
  }

  .above {
    position: relative;
    z-index: 1;
  }

  .not-linked {
    color: var(--text-muted);
  }

  .profiles {
    display: flex;
    align-items: center;
    gap: var(--space-1) var(--space-3);
    min-width: 0;
  }

  .profiles a {
    min-width: 0;
  }

  .profiles a:hover {
    text-decoration: underline;
  }

  .more {
    color: var(--text-muted);
    font-size: var(--text-sm-size);
  }

  .login {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }

  .note {
    margin-top: var(--space-3);
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  .note a {
    text-decoration: underline;
  }
</style>
