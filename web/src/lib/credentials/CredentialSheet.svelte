<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { revealInvalid } from '$lib/scroll';
  import { ApiError, api, unwrap } from '$lib/api/client';
  import type { components } from '$lib/api/schema';
  import { clock } from '$lib/clock.svelte';
  import { relative } from '$lib/format';
  import Checkbox from '$lib/ui/Checkbox.svelte';
  import Disclosure from '$lib/ui/Disclosure.svelte';
  import Field from '$lib/ui/Field.svelte';
  import Input from '$lib/ui/Input.svelte';
  import SecretField from '$lib/ui/SecretField.svelte';
  import Sheet from '$lib/ui/Sheet.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';
  import StateBadge from '$lib/ui/StateBadge.svelte';
  import Textarea from '$lib/ui/Textarea.svelte';
  import { toast } from '$lib/ui/toast.svelte';

  const FIELDS = ['site', 'login_url', 'username', 'password', 'totp', 'notes'];

  type Credential = components['schemas']['Credential'];
  type Profile = components['schemas']['Profile'];
  type LoginCheck = components['schemas']['LoginCheck'];

  let {
    open = $bindable(false),
    credential = null,
    profiles,
    onsaved,
    ondelete,
  }: { open?: boolean; credential?: Credential | null; profiles: Profile[]; onsaved?: () => void; ondelete: (credential: Credential) => void } = $props();

  const editing = $derived(credential !== null);
  // Bitwarden logins keep their secrets in Bitwarden; only the site, selectors and links are edited here.
  const external = $derived(credential?.source === 'bitwarden');
  const profileName = (id: string) => profiles.find((p) => p.id === id)?.name ?? id;

  let site = $state('');
  let loginUrl = $state('');
  let username = $state('');
  let password = $state('');
  let totp = $state('');
  let removeTotp = $state(false);
  let notes = $state('');
  let selUsername = $state('');
  let selPassword = $state('');
  let selSubmit = $state('');
  let selTotp = $state('');
  let linked = $state<string[]>([]);
  let initial = $state('');
  let saving = $state(false);
  let errors = $state<Record<string, string>>({});
  let checks = $state<LoginCheck[] | null>(null);
  let checksError = $state<string | null>(null);

  const snapshot = () => JSON.stringify([site, loginUrl, username, password, totp, removeTotp, notes, selUsername, selPassword, selSubmit, selTotp, linked.toSorted()]);
  const dirty = $derived(open && initial !== '' && snapshot() !== initial);

  $effect(() => {
    if (!open) return;
    untrack(() => {
      site = credential?.site ?? '';
      loginUrl = credential?.login_url ?? '';
      username = credential?.username ?? '';
      password = '';
      totp = '';
      notes = '';
      removeTotp = false;
      selUsername = credential?.selectors.username_selector ?? '';
      selPassword = credential?.selectors.password_selector ?? '';
      selSubmit = credential?.selectors.submit_selector ?? '';
      selTotp = credential?.selectors.totp_selector ?? '';
      linked = [...(credential?.profile_ids ?? [])];
      errors = {};
      initial = snapshot();
      if (credential) void loadChecks(credential);
    });
  });

  // Checks live per Profile; this login's are the ones of its Profiles that type it.
  async function loadChecks(cred: Credential) {
    checks = null;
    checksError = null;
    try {
      const perProfile = await Promise.all(
        cred.profile_ids.map(async (id) => {
          const out = await unwrap(api.GET('/v1/profiles/{profile}/login-checks', { params: { path: { profile: id } } }));
          return out.login_checks.filter((c) => c.credential_id === cred.id);
        }),
      );
      checks = perProfile.flat();
    } catch (e) {
      checksError = e instanceof Error ? e.message : "Couldn't load the login checks";
    }
  }

  // A bare host is accepted; the daemon adds https://, this only tells the user.
  const siteHint = $derived(site.trim() && !site.includes('://') ? `Saved as https://${site.trim()}` : undefined);

  const toggleProfile = (id: string, checked: boolean) => (linked = checked ? [...linked, id] : linked.filter((p) => p !== id));

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (saving) return;
    saving = true;
    errors = {};
    const selectors = {
      username_selector: selUsername || null,
      password_selector: selPassword || null,
      submit_selector: selSubmit || null,
      totp_selector: selTotp || null,
    };
    try {
      if (credential) {
        await unwrap(
          api.PATCH('/v1/credentials/{credential_id}', {
            params: { path: { credential_id: credential.id } },
            body: {
              site: site.trim(),
              username: username.trim(),
              login_url: loginUrl.trim() === '' ? null : loginUrl.trim(),
              selectors,
              profile_ids: linked,
              ...(password ? { password } : {}),
              ...(removeTotp ? { totp: null } : totp ? { totp } : {}),
              ...(notes ? { notes } : {}),
            },
          }),
        );
        toast.success('Login saved');
      } else {
        await unwrap(
          api.POST('/v1/credentials', {
            body: {
              site: site.trim(),
              username: username.trim(),
              password,
              login_url: loginUrl.trim() === '' ? null : loginUrl.trim(),
              selectors,
              profile_ids: linked,
              ...(totp ? { totp } : {}),
              ...(notes ? { notes } : {}),
            },
          }),
        );
        toast.success('Login added');
      }
      initial = '';
      open = false;
      onsaved?.();
    } catch (e) {
      const field = e instanceof ApiError && e.code === 'InvalidArgument' ? (e.details as { field?: string }).field : undefined;
      if (field && FIELDS.includes(field)) {
        errors = { [field]: (e as ApiError).message };
        await tick();
        revealInvalid(document.getElementById('credential-form') ?? document);
      } else toast.apiError(e, "Couldn't save the login");
    } finally {
      password = '';
      totp = '';
      saving = false;
    }
  }
</script>

<Sheet
  bind:open
  title={editing ? `Login for ${credential?.site.replace(/^https?:\/\//, '')}` : 'Add login'}
  description={external ? 'From Bitwarden. Its password and one-time code stay in Bitwarden.' : undefined}
  {dirty}
  busy={saving}
  submit={{ label: editing ? 'Save login' : 'Add login', form: 'credential-form', loading: saving, disabled: !site.trim() || !username.trim() || (!editing && !password) }}
  remove={credential ? { label: 'Delete login', onclick: () => ondelete(credential) } : undefined}
>
  <form id="credential-form" class="fields" onsubmit={save}>
    <Input label="Site" bind:value={site} required placeholder="github.com" hint={siteHint} error={errors.site} />
    <Input label="Login page (optional)" bind:value={loginUrl} placeholder={site || 'Same as the site'} error={errors.login_url} />
    <Input label="Username" bind:value={username} required autocomplete="off" error={errors.username} />
    {#if !external}
      <SecretField label="Password" bind:value={password} stored={editing ? { set: true } : undefined} required={!editing} autocomplete="new-password" error={errors.password} />
      <SecretField
        label="One-time code secret (optional)"
        bind:value={totp}
        stored={editing ? { set: !!credential?.totp_set && !removeTotp } : undefined}
        hint="The setup key shown when you enable two-factor sign-in, or its otpauth:// link."
        error={errors.totp}
      />
      {#if editing && credential?.totp_set}
        <Checkbox label="Remove the one-time code secret" bind:checked={removeTotp} />
      {/if}
    {/if}

    <Field label="Profiles that use it">
      <div class="profiles">
        {#each profiles as profile (profile.id)}
          <Checkbox label={profile.name} checked={linked.includes(profile.id)} onchange={(checked) => toggleProfile(profile.id, checked)} />
        {:else}
          <p class="muted">No profiles yet.</p>
        {/each}
      </div>
    </Field>

    {#if credential}
      <section class="checks" aria-labelledby="credential-checks">
        <h3 id="credential-checks" class="field-label">Login checks</h3>
        {#if checksError}
          <p class="error">{checksError}</p>
        {:else if checks === null}
          <div aria-busy="true"><Skeleton height="40px" radius="var(--radius-md)" /></div>
        {:else if checks.length === 0}
          <p class="muted">
            {credential.profile_ids.length ? 'No login checks use it. Add one on a profile’s Logins & checks tab.' : 'Link it to a profile, then add a login check there.'}
          </p>
        {:else}
          <ul>
            {#each checks as check (check.id)}
              <li>
                <a href="/profiles/{check.profile_id}?tab=logins">{profileName(check.profile_id)}</a>
                <span class="url truncate" title={check.url}>{check.url}</span>
                <span class="status">
                  <StateBadge kind="login" state={check.last_status} label={check.last_status === 'unknown' ? 'Not checked' : undefined} />
                  {#if check.last_checked_at}<span class="muted">{relative(check.last_checked_at, clock.now)}</span>{/if}
                </span>
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    {/if}

    {#if !external}
      <Textarea label="Notes (optional)" bind:value={notes} rows={3} placeholder={editing ? 'Leave empty to keep the current notes' : undefined} />
    {/if}

    <Disclosure summary="Custom form fields (optional)">
      <div class="fields">
        <Input label="Username selector" bind:value={selUsername} />
        <Input label="Password selector" bind:value={selPassword} />
        <Input label="Submit selector" bind:value={selSubmit} />
        <Input label="TOTP selector" bind:value={selTotp} />
      </div>
    </Disclosure>
  </form>
</Sheet>

<style>
  .fields {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .profiles {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .checks {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  ul {
    display: flex;
    flex-direction: column;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 0 var(--space-3);
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--border);
  }

  li:last-child {
    border-bottom: 0;
  }

  li a {
    font-weight: 500;
  }

  .url {
    grid-column: 1;
    color: var(--text-muted);
    font-size: var(--text-sm-size);
  }

  .status {
    grid-column: 2;
    grid-row: 1 / 3;
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .muted {
    color: var(--text-muted);
    font-size: var(--text-sm-size);
  }

  .error {
    color: var(--danger);
    font-size: var(--text-sm-size);
  }
</style>
