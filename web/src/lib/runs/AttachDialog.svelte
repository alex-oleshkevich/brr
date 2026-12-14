<script lang="ts">
  import { goto } from '$app/navigation';
  import { ApiError, api, unwrap } from '$lib/api/client';
  import Button from '$lib/ui/Button.svelte';
  import Dialog from '$lib/ui/Dialog.svelte';
  import Input from '$lib/ui/Input.svelte';
  import SegmentedControl from '$lib/ui/SegmentedControl.svelte';
  import { toast } from '$lib/ui/toast.svelte';

  let { open = $bindable(false) }: { open?: boolean } = $props();

  const modes = [
    { value: 'cdp', label: 'Address' },
    { value: 'install', label: 'Installed' },
    { value: 'extension', label: 'Extension' },
  ];
  const BODIES = {
    cdp: (value: string) => ({ cdp_url: withScheme(value) }),
    install: (value: string) => ({ install_name: value }),
    extension: () => ({ via: 'extension' as const }),
  };

  let mode = $state('cdp');
  let target = $state('');
  let error = $state<string | null>(null);
  let attaching = $state(false);

  $effect(() => {
    if (open) {
      mode = 'cdp';
      target = '';
      error = null;
    }
  });

  // A stale error goes away as soon as the person edits the field.
  $effect(() => {
    void target;
    void mode;
    error = null;
  });

  // "127.0.0.1:9222" is what people type; the daemon wants a full URL.
  const withScheme = (value: string) => (/^[a-z][a-z0-9+.-]*:\/\//i.test(value) ? value : `http://${value}`);

  async function attach(e: SubmitEvent) {
    e.preventDefault();
    attaching = true;
    error = null;
    const value = target.trim();
    try {
      const out = await unwrap(
        api.POST('/v1/instances/attach', { body: BODIES[mode as keyof typeof BODIES](value) }),
      );
      toast.success('Attached to the browser');
      open = false;
      void goto(`/browsers/${out.instance.id}`);
    } catch (err) {
      if (err instanceof ApiError && ['InvalidArgument', 'Conflict', 'NotFound'].includes(err.code)) error = err.message;
      else toast.apiError(err, "Couldn't attach to the browser");
    } finally {
      attaching = false;
    }
  }
</script>

<Dialog bind:open size="sm" title="Attach a browser" description="Use a browser you already run. brr watches it and never stops it.">
  <form id="attach-form" onsubmit={attach}>
    <SegmentedControl label="How to find it" bind:value={mode} options={modes} />
    {#if mode === 'cdp'}
      <Input
        label="Debugging address"
        bind:value={target}
        type="text"
        required
        {error}
        placeholder="http://127.0.0.1:9222"
        hint="The address the browser prints when started with --remote-debugging-port."
        autocomplete="off"
      />
    {:else if mode === 'install'}
      <Input label="Browser name" bind:value={target} required {error} placeholder="chrome" hint="The name of a browser installed on this machine." autocomplete="off" />
    {:else}
      <div class="extension" aria-live="polite">
        {#if attaching}
          <p class="waiting"><span class="spinner" aria-hidden="true"></span>Waiting for the extension. In Chrome, click the brr icon, then Allow and connect.</p>
        {:else}
          <p>Click Attach, then click the brr icon in Chrome's toolbar and choose Allow and connect within 30 seconds.</p>
          <p class="muted">Don't have it yet? <a href="/extensions#companion">Get the companion extension</a>.</p>
        {/if}
        {#if error}<p class="field-error" role="alert">{error}</p>{/if}
      </div>
    {/if}
  </form>
  {#snippet footer()}
    <Button onclick={() => (open = false)}>Cancel</Button>
    <Button variant="primary" type="submit" loading={attaching} disabled={mode !== 'extension' && !target.trim()} form="attach-form">Attach</Button>
  {/snippet}
</Dialog>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .extension {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .muted {
    color: var(--text-muted);
    font-size: var(--text-sm-size);
  }

  .muted a {
    text-decoration: underline;
  }

  .waiting {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .spinner {
    flex: none;
    width: 14px;
    height: 14px;
    border: 2px solid var(--border-strong);
    border-top-color: var(--brand);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
