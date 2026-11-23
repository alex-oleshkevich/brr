<script lang="ts">
  import { ApiError, api, unwrap } from '$lib/api/client';
  import type { components } from '$lib/api/schema';
  import Button from '$lib/ui/Button.svelte';
  import Dialog from '$lib/ui/Dialog.svelte';
  import Select from '$lib/ui/Select.svelte';
  import { ACTIVE_STATES } from '$lib/state';
  import NewProfileDialog from '$lib/profiles/NewProfileDialog.svelte';
  import { lastLaunchedProfile, launchProfile } from './launch';

  type Profile = components['schemas']['Profile'];

  let { open = $bindable(false) }: { open?: boolean } = $props();

  let profiles = $state<Profile[]>([]);
  let profile = $state('');
  let failure = $state<string | null>(null);
  let profilesLoaded = $state(false);
  let creating = $state(false);
  let running = $state(new Set<string>());

  const selectedProfile = $derived(profiles.find((p) => p.id === profile));
  // Built-in profiles (the one-off pool) are not something a person launches by hand.
  const pickable = $derived(profiles.filter((p) => !p.builtin));
  const alreadyRunning = $derived(selectedProfile?.kind === 'persistent' && running.has(selectedProfile.id));

  $effect(() => {
    if (!open) return;

    failure = null;
    profile = '';
    profilesLoaded = false;
    loadProfiles();
    loadRunning();
  });

  // A profile that keeps its data runs one browser at a time.
  function loadRunning() {
    void unwrap(api.GET('/v1/instances', { params: { query: { state: ACTIVE_STATES.join(','), limit: 500 } } })).then(
      ({ instances }) => (running = new Set(instances.flatMap((i) => (i.profile_id && !i.ephemeral ? [i.profile_id] : [])))),
      () => (running = new Set()),
    );
  }

  function created(made: Profile) {
    creating = false;
    profiles = [...profiles, made].toSorted((a, b) => a.name.localeCompare(b.name));
    profile = made.id;
    profilesLoaded = true;
  }

  const isBusy = (p: Profile) => p.kind === 'persistent' && running.has(p.id);

  function loadProfiles() {
    failure = null;
    void unwrap(api.GET('/v1/profiles')).then(
      ({ profiles: list }) => {
        profiles = list.toSorted((a, b) => a.name.localeCompare(b.name));
        const last = lastLaunchedProfile();
        const choices = profiles.filter((p) => !p.builtin);
        profile = (choices.find((p) => p.id === last && !isBusy(p)) ?? choices.find((p) => !isBusy(p)) ?? choices[0])?.id ?? '';
        profilesLoaded = true;
      },
      (e: ApiError) => (failure = `Couldn't load your profiles. ${e.message}`),
    );
  }

  function launch(event: SubmitEvent) {
    event.preventDefault();
    if (!selectedProfile) return;

    launchProfile(selectedProfile, {});
    open = false;
  }
</script>

<Dialog bind:open title="Launch a browser">
  <form id="launch-form" onsubmit={launch} novalidate>
    <div class="fields">
      <Select
        label="Profile"
        bind:value={profile}
        options={pickable.map((p) => ({ value: p.id, label: isBusy(p) ? `${p.name} (already running)` : p.name, disabled: isBusy(p) }))}
        hint={profilesLoaded && pickable.length === 0 ? 'You have no profiles yet.' : undefined}
      />
      <Button size="sm" icon="plus" variant={profilesLoaded && pickable.length === 0 ? 'primary' : 'secondary'} onclick={() => (creating = true)}>New profile…</Button>
    </div>
    {#if alreadyRunning}
      <p class="note">This profile keeps its data, so it runs one browser at a time and is already running.</p>
    {/if}
    {#if failure}
      <p class="failure" role="alert">
        {failure}
        {#if !profilesLoaded}<button type="button" class="link" onclick={loadProfiles}>Retry</button>{/if}
      </p>
    {/if}
    <p class="note">You'll be in control of the first tab, so you can use it right away. Release it when an agent should take over.</p>
  </form>
  {#snippet footer()}
    <Button onclick={() => (open = false)}>Cancel</Button>
    <Button variant="primary" type="submit" form="launch-form" disabled={!selectedProfile || alreadyRunning}>Launch</Button>
  {/snippet}
</Dialog>

<NewProfileDialog bind:open={creating} oncreated={created} />

<style>
  .fields {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .failure {
    margin-top: var(--space-4);
    padding: var(--space-3);
    background: var(--danger-bg);
    border: 1px solid var(--danger-border);
    border-radius: var(--radius-md);
    color: var(--danger-fg);
  }

  .failure .link {
    margin-left: var(--space-1);
    color: inherit;
    font: inherit;
    font-weight: 500;
    text-decoration: underline;
    background: none;
    border: 0;
    padding: 0;
    cursor: pointer;
  }

  .note {
    margin-top: var(--space-4);
    color: var(--text-secondary);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }
</style>
