<script lang="ts">
  import { ApiError, api, unwrap } from '$lib/api/client';
  import type { components } from '$lib/api/schema';
  import { clock } from '$lib/clock.svelte';
  import { relative } from '$lib/format';
  import Button from '$lib/ui/Button.svelte';
  import Card from '$lib/ui/Card.svelte';
  import Input from '$lib/ui/Input.svelte';
  import KeyValue from '$lib/ui/KeyValue.svelte';
  import SegmentedControl from '$lib/ui/SegmentedControl.svelte';
  import { confirm } from '$lib/ui/confirm.svelte';
  import { toast } from '$lib/ui/toast.svelte';

  type Status = components['schemas']['BitwardenStatus'];

  const SERVERS = {
    com: 'https://vault.bitwarden.com',
    eu: 'https://vault.bitwarden.eu',
  };
  const SERVER_OPTIONS = [
    { value: 'com', label: 'Bitwarden.com' },
    { value: 'eu', label: 'Bitwarden EU' },
    { value: 'custom', label: 'Self-hosted' },
  ];
  const KEY_PATH = 'Bitwarden web vault → Account settings → Security → Keys → View API key';

  let { status, serverUrl, onchange }: { status: Status; serverUrl: string | undefined; onchange: () => void } = $props();

  let server = $state('com');
  let customUrl = $state('');
  let clientId = $state('');
  let clientSecret = $state('');
  let masterPassword = $state('');
  let connectError = $state<string | null>(null);
  let seeded = false;
  let connecting = $state(false);
  let syncing = $state(false);
  let disconnecting = $state(false);

  // The saved server picks the preset once; after that the user's choice wins.
  $effect(() => {
    if (serverUrl === undefined || seeded) return;
    seeded = true;
    const preset = Object.entries(SERVERS).find(([, url]) => url === serverUrl)?.[0];
    server = preset ?? 'custom';
    if (!preset) customUrl = serverUrl;
  });

  const chosenUrl = $derived(server === 'custom' ? customUrl.trim() : SERVERS[server as keyof typeof SERVERS]);
  const urlError = $derived(server === 'custom' && customUrl.trim() !== '' && !customUrl.trim().startsWith('https://') ? 'Use an https:// address.' : null);
  const canConnect = $derived(chosenUrl !== '' && !urlError && clientId.trim() !== '' && clientSecret !== '' && masterPassword !== '');

  async function connect(event: SubmitEvent) {
    event.preventDefault();
    if (connecting || !canConnect) return;
    connecting = true;
    connectError = null;
    try {
      const out = await unwrap(
        api.POST('/v1/bitwarden/connect', {
          body: { server_url: chosenUrl, client_id: clientId.trim(), client_secret: clientSecret, master_password: masterPassword },
        }),
      );
      clientId = '';
      toast.success('Bitwarden connected', `${out.items} login ${out.items === 1 ? 'item' : 'items'} available.`);
      onchange();
    } catch (e) {
      if (e instanceof ApiError && !e.offline) connectError = e.message;
      else toast.apiError(e, "Couldn't connect to Bitwarden");
    } finally {
      // Secrets never outlive the attempt.
      clientSecret = '';
      masterPassword = '';
      connecting = false;
    }
  }

  async function sync() {
    if (syncing) return;
    syncing = true;
    try {
      const out = await unwrap(api.POST('/v1/bitwarden/sync', { body: {} }));
      if (out.error) toast.error("Couldn't sync Bitwarden", out.error);
      else toast.success('Bitwarden synced');
      onchange();
    } catch (e) {
      toast.apiError(e, "Couldn't sync Bitwarden");
    } finally {
      syncing = false;
    }
  }

  async function disconnect() {
    const ok = await confirm({
      title: 'Disconnect Bitwarden?',
      description: 'brr forgets the API key and master password. Logins added from Bitwarden stop working until you connect again.',
      confirmLabel: 'Disconnect',
      tone: 'danger',
    });
    if (!ok || disconnecting) return;
    disconnecting = true;
    try {
      await unwrap(api.POST('/v1/bitwarden/disconnect', { body: {} }));
      toast.success('Bitwarden disconnected');
      onchange();
    } catch (e) {
      toast.apiError(e, "Couldn't disconnect Bitwarden");
    } finally {
      disconnecting = false;
    }
  }
</script>

{#if status.connected}
  <Card title="Connected" description="brr decrypts linked logins in memory when it types them. Passwords and codes are never saved in brr.">
    <KeyValue
      items={[
        { label: 'Account', value: status.email ?? null },
        { label: 'Vault', value: status.unlocked ? 'Unlocked' : 'Locked', tone: status.unlocked ? undefined : ('danger' as const) },
        { label: 'Login items', value: String(status.items) },
        { label: 'Last sync', value: status.synced_at ? relative(status.synced_at, clock.now) : 'Never' },
        { label: 'Server', value: serverUrl ?? null, mono: true },
      ]}
    />
    {#if status.error}<p class="error" role="alert">{status.error}</p>{/if}
    <div class="actions">
      <Button loading={syncing} onclick={sync}>Sync now</Button>
      <Button variant="ghost" loading={disconnecting} onclick={disconnect}>Disconnect…</Button>
    </div>
  </Card>
{:else}
  <Card title="Connect Bitwarden" description="Type logins stored in Bitwarden or Vaultwarden. brr keeps the API key and master password sealed in its own vault.">
    <form class="fields" onsubmit={connect}>
      <SegmentedControl label="Server" bind:value={server} options={SERVER_OPTIONS} />
      {#if server === 'custom'}
        <Input label="Server URL" type="url" bind:value={customUrl} placeholder="https://vault.example.com" error={urlError} autocomplete="off" />
      {/if}
      <Input label="Client ID" bind:value={clientId} placeholder="user.xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx" autocomplete="off" required />
      <Input label="Client secret" type="password" bind:value={clientSecret} autocomplete="off" required />
      <Input label="Master password" type="password" bind:value={masterPassword} autocomplete="off" required />
      <p class="note">Find the API key in the {KEY_PATH}. Use a dedicated account or organization that holds only the logins you want agents to use.</p>
      {#if connectError ?? status.error}
        <p class="error" role="alert">{connectError ?? status.error}</p>
      {/if}
      <div>
        <Button variant="primary" type="submit" loading={connecting} disabled={!canConnect}>Connect</Button>
      </div>
    </form>
  </Card>
{/if}

<style>
  .fields {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    max-width: 520px;
  }

  .actions {
    display: flex;
    gap: var(--space-2);
    margin-top: var(--space-4);
  }

  .note {
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  .error {
    margin-top: var(--space-3);
    padding: var(--space-2) var(--space-3);
    background: var(--danger-soft);
    border: 1px solid var(--danger-border);
    border-radius: var(--radius-md);
    color: var(--danger);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  .fields .error {
    margin-top: 0;
  }
</style>
