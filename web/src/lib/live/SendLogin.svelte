<script lang="ts">
  import { api, unwrap } from '$lib/api/client';
  import { fetchAll } from '$lib/api/paged.svelte';
  import type { components } from '$lib/api/schema';
  import Button from '$lib/ui/Button.svelte';
  import Checkbox from '$lib/ui/Checkbox.svelte';
  import Dialog from '$lib/ui/Dialog.svelte';
  import Input from '$lib/ui/Input.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';
  import { toast } from '$lib/ui/toast.svelte';

  type Credential = components['schemas']['Credential'];

  const PAGE_LIMIT = 100;

  let { tabId, instanceId, url, enabled }: { tabId: string; instanceId: string; url: string; enabled: boolean } = $props();

  let open = $state(false);
  let loading = $state(false);
  let loadError = $state('');
  let credentials = $state<Credential[]>([]);
  let profileId = $state<string | null>(null);
  let filter = $state('');
  let selected = $state('');
  let submit = $state(true);
  let sending = $state(false);
  let sendError = $state('');

  const uid = $props.id();

  const hostOf = (value: string) => {
    try {
      return new URL(/^[a-z][a-z0-9+.-]*:/i.test(value) ? value : `https://${value}`).hostname.toLowerCase().replace(/^www\./, '');
    } catch {
      return '';
    }
  };
  const tabHost = $derived(hostOf(url));
  const linked = (c: Credential) => profileId !== null && c.profile_ids.includes(profileId);
  const onThisSite = (c: Credential) => {
    const site = hostOf(c.site);
    return site !== '' && tabHost !== '' && (tabHost === site || tabHost.endsWith(`.${site}`));
  };
  // Linked logins first, and within each group the ones for the page that is open.
  const rank = (c: Credential) => (linked(c) ? 0 : 2) + (onThisSite(c) ? 0 : 1);

  const shown = $derived.by(() => {
    const needle = filter.trim().toLowerCase();
    const found = needle ? credentials.filter((c) => `${c.site} ${c.username}`.toLowerCase().includes(needle)) : credentials;

    return found.toSorted((a, b) => rank(a) - rank(b));
  });

  async function load() {
    loading = true;
    loadError = '';
    try {
      const [all, instance] = await Promise.all([
        fetchAll(async (cursor) => {
          const page = await unwrap(api.GET('/v1/credentials', { params: { query: { limit: PAGE_LIMIT, cursor } } }));
          return { items: page.credentials, next: page.next_cursor };
        }),
        unwrap(api.GET('/v1/instances/{instance_id}', { params: { path: { instance_id: instanceId } } })),
      ]);
      credentials = all;
      profileId = instance.profile_id ?? null;
      const first = all.toSorted((a, b) => rank(a) - rank(b)).find(linked);
      selected = first?.id ?? '';
    } catch (e) {
      loadError = e instanceof Error ? e.message : "Couldn't load the logins.";
    } finally {
      loading = false;
    }
  }

  function show() {
    filter = '';
    selected = '';
    sendError = '';
    submit = true;
    open = true;
    void load();
  }

  async function send() {
    if (!selected || sending) return;
    sending = true;
    sendError = '';
    try {
      await unwrap(api.POST('/v1/tabs/{tab_id}/login', { params: { path: { tab_id: tabId } }, body: { credential_id: selected, submit } }));
      toast.success(submit ? 'Login sent' : 'Login filled');
      open = false;
    } catch (e) {
      sendError = e instanceof Error ? e.message : "Couldn't send the login.";
    } finally {
      sending = false;
    }
  }
</script>

<Button
  icon="user"
  disabled={!enabled}
  title={enabled ? undefined : 'Take control of this tab to send a login'}
  onclick={show}>Send login</Button
>

<Dialog bind:open title="Send login" description="Fills the login form of this tab. The password never leaves the daemon.">
  <div class="stack">
    <Input label="Filter logins" type="search" bind:value={filter} placeholder="Site or username" autocomplete="off" />

    {#if loading}
      <div aria-busy="true"><Skeleton height="96px" radius="var(--radius-md)" /></div>
    {:else if loadError}
      <p class="field-error" role="alert">{loadError}</p>
    {:else if credentials.length === 0}
      <p class="field-hint">No logins in the vault yet. <a href="/logins" target="_blank" rel="noopener">Add one</a>.</p>
    {:else if shown.length === 0}
      <p class="field-hint">No logins match.</p>
    {:else}
      <fieldset class="list">
        <legend class="sr-only">Login to send</legend>
        {#each shown as cred (cred.id)}
          {@const ok = linked(cred)}
          <div class="row" class:off={!ok}>
            <input id="login-{uid}-{cred.id}" type="radio" name="login-{uid}" value={cred.id} bind:group={selected} disabled={!ok} />
            <label for="login-{uid}-{cred.id}">
              <span class="site">{cred.site}</span>
              <span class="user">{cred.username}</span>
            </label>
            {#if !ok}
              <span class="note">not linked to this profile · <a href="/logins" target="_blank" rel="noopener">Link it</a></span>
            {:else if onThisSite(cred)}
              <span class="note">this site</span>
            {/if}
          </div>
        {/each}
      </fieldset>
    {/if}

    <Checkbox bind:checked={submit} label="Also submit" hint="Presses the form's submit button after filling." />

    {#if sendError}<p class="field-error" role="alert">{sendError}</p>{/if}
  </div>

  {#snippet footer()}
    <Button onclick={() => (open = false)} disabled={sending}>Cancel</Button>
    <Button variant="primary" loading={sending} disabled={!selected} onclick={send}>Send</Button>
  {/snippet}
</Dialog>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    max-height: 260px;
    margin: 0;
    padding: 0;
    overflow: auto;
    border: 0;
  }

  .row {
    display: grid;
    grid-template-columns: auto 1fr;
    column-gap: var(--space-2);
    align-items: center;
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-md);
  }

  .row label {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    cursor: pointer;
  }

  .row.off label {
    cursor: default;
  }

  .row.off .site,
  .row.off .user {
    color: var(--text-tertiary);
  }

  .site {
    font-weight: 500;
  }

  .user {
    color: var(--text-secondary);
  }

  .note {
    grid-column: 2;
    color: var(--text-tertiary);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }
</style>
