<script lang="ts">
  import { untrack } from 'svelte';
  import { ApiError, api, unwrap } from '$lib/api/client';
  import type { components } from '$lib/api/schema';
  import Input from '$lib/ui/Input.svelte';
  import Sheet from '$lib/ui/Sheet.svelte';
  import { toast } from '$lib/ui/toast.svelte';

  type Host = components['schemas']['Host'];

  const MAX_BROWSERS = 64;
  const DEFAULT_BROWSERS = 4;
  const SSH_URL = /^ssh:\/\/[A-Za-z0-9._][A-Za-z0-9._-]*@[A-Za-z0-9._][A-Za-z0-9._-]*(:\d{1,5})?$/;
  const FIELDS = ['name', 'docker_url', 'max_instances'];

  let {
    open = $bindable(false),
    host,
    onsaved,
    ondelete,
  }: { open?: boolean; host?: Host; onsaved: (saved: Host) => void; ondelete: (host: Host) => void } = $props();

  let name = $state('');
  let dockerUrl = $state('');
  let maxInstances = $state<number | null>(DEFAULT_BROWSERS);
  let initial = $state('');
  let errors = $state<Record<string, string>>({});
  let saving = $state(false);

  const snapshot = () => JSON.stringify([name, dockerUrl, maxInstances]);
  const dirty = $derived(open && initial !== '' && snapshot() !== initial);

  $effect(() => {
    errors = {};
    if (!open) return;

    // A host check replaces the host object while the sheet is open; it must not reset the form.
    untrack(() => {
      name = host?.name ?? '';
      dockerUrl = host?.docker_url ?? '';
      maxInstances = host?.max_instances ?? DEFAULT_BROWSERS;
      initial = snapshot();
    });
  });

  async function save(event: SubmitEvent) {
    event.preventDefault();
    errors = {};
    if (!name.trim()) errors.name = 'Enter a name.';
    if (!SSH_URL.test(dockerUrl.trim())) errors.docker_url = 'Enter ssh://user@host or ssh://user@host:port.';
    if (maxInstances === null || !Number.isInteger(maxInstances) || maxInstances < 1 || maxInstances > MAX_BROWSERS)
      errors.max_instances = `Enter a whole number from 1 to ${MAX_BROWSERS}.`;
    if (Object.keys(errors).length) return;

    saving = true;
    const body = { name: name.trim(), docker_url: dockerUrl.trim(), max_instances: maxInstances as number };
    try {
      const saved = host
        ? await unwrap(api.PATCH('/v1/hosts/{host}', { params: { path: { host: host.id } }, body }))
        : await unwrap(api.POST('/v1/hosts', { body }));
      toast.success(host ? 'Host saved' : 'Host added');
      initial = '';
      onsaved(saved);
      open = false;
    } catch (e) {
      const field = e instanceof ApiError && e.code === 'InvalidArgument' ? (e.details as { field?: string }).field : undefined;
      if (field && FIELDS.includes(field)) errors = { [field]: (e as ApiError).message };
      else if (e instanceof ApiError && e.code === 'Conflict') errors = { name: 'A host with this name exists.' };
      else toast.apiError(e, "Couldn't save the host");
    } finally {
      saving = false;
    }
  }
</script>

<Sheet
  bind:open
  title={host ? 'Edit host' : 'Add host'}
  description="brr reaches the machine over SSH with the daemon user's keys and runs browsers there in Docker."
  {dirty}
  busy={saving}
  submit={{ label: host ? 'Save host' : 'Add host', form: 'host-form', loading: saving }}
  remove={host ? { label: 'Delete host', onclick: () => ondelete(host) } : undefined}
>
  <form id="host-form" class="fields" onsubmit={save} novalidate>
    <Input label="Name" bind:value={name} required placeholder="build-box" error={errors.name} autocomplete="off" />
    <Input
      label="SSH URL"
      bind:value={dockerUrl}
      required
      placeholder="ssh://user@host"
      hint="The user must be allowed to run docker on that machine."
      error={errors.docker_url}
      autocomplete="off"
    />
    <Input label="Max browsers" type="number" min={1} max={MAX_BROWSERS} step={1} bind:value={maxInstances} required error={errors.max_instances} />
  </form>
</Sheet>

<style>
  .fields {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }
</style>
