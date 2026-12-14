<script lang="ts">
  import { api, unwrap } from '$lib/api/client';
  import { liveQuery } from '$lib/api/live.svelte';
  import { usd } from '$lib/format';
  import Button from '$lib/ui/Button.svelte';
  import { confirm } from '$lib/ui/confirm.svelte';
  import { toast } from '$lib/ui/toast.svelte';
  import type { SettingsForm } from '../form.svelte';

  let { form }: { form: SettingsForm } = $props();

  const KEY = 'captcha.api_key';
  const POLICY = 'captcha.default_policy';
  const KEY_URL = 'https://2captcha.com/enterpage';
  const SOLVING = { off: 'not solving', on_demand: 'solving when an agent asks', auto: 'auto-solving', human: 'handing captchas to a person' };

  const view = liveQuery(() => unwrap(api.GET('/v1/captcha/settings')), { kinds: ['captcha.*', 'settings.changed'] });
  const timeZone = new Intl.DateTimeFormat(undefined, { timeZoneName: 'short' }).formatToParts().find((part) => part.type === 'timeZoneName')?.value;

  let removing = $state(false);

  const keySet = $derived(view.data?.api_key?.set === true);

  // The form prop is created with the section page and never replaced.
  // svelte-ignore state_referenced_locally
  form.writers[KEY] = async (api_key) => {
    await unwrap(api.PUT('/v1/captcha/settings', { body: { api_key } }));
    view.reload();
  };

  $effect(() => {
    if (!view.data) return;
    form.secrets[KEY] = view.data.api_key ?? { set: false };
    if (keySet) delete form.locks[POLICY];
    else form.locks[POLICY] = 'Add an API key first.';
  });

  async function remove() {
    const ok = await confirm({ title: 'Remove the API key?', description: 'Automatic solving stops. Captcha solving turns off.', confirmLabel: 'Remove API key', tone: 'danger' });
    if (!ok) return;
    removing = true;
    try {
      await unwrap(api.PUT('/v1/captcha/settings', { body: { api_key: null } }));
      view.reload();
      toast.success('API key removed');
    } catch (e) {
      toast.apiError(e, "Couldn't remove the API key");
    } finally {
      removing = false;
    }
  }
</script>

{#if view.data}
  {@const data = view.data}
  <div class="provider">
    <p class="status" data-testid="captcha-status">
      {#if keySet && data.default_policy === 'off'}
        <strong>Off</strong> — the default policy is Off. Change it below to turn solving on.
      {:else if keySet}
        <strong>On</strong> · {SOLVING[data.default_policy]} · {usd(data.spent_today_usd_micros)} of {usd(data.daily_usd_micros)} today · resets 00:00 {timeZone} · <a href="/captcha">See spend and solves</a>
      {:else}
        <strong>Off</strong> — add a 2captcha key to turn it on (<a href={KEY_URL} target="_blank" rel="noreferrer">Get a key ↗</a>)
      {/if}
    </p>
    {#if keySet}<div><Button variant="ghost" size="sm" loading={removing} onclick={remove}>Remove key…</Button></div>{/if}
  </div>
{:else if view.error}
  <p class="field-error">Couldn't load the captcha provider. {view.error.message}</p>
{/if}

<style>
  .provider {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2) var(--space-4);
    grid-column: 1 / -1;
  }

  .status {
    color: var(--text-muted);
  }

  .status strong {
    color: var(--text);
  }

  .status a {
    text-decoration: underline;
  }
</style>
