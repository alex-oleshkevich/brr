<script lang="ts">
  import { untrack } from 'svelte';
  import { ApiError, api, unwrap } from '$lib/api/client';
  import type { components } from '$lib/api/schema';
  import { profileNameError } from '$lib/profiles/restore';
  import Checkbox from '$lib/ui/Checkbox.svelte';
  import Field from '$lib/ui/Field.svelte';
  import Input from '$lib/ui/Input.svelte';
  import SegmentedControl from '$lib/ui/SegmentedControl.svelte';
  import Sheet from '$lib/ui/Sheet.svelte';
  import { toast } from '$lib/ui/toast.svelte';
  import HealthDot from './HealthDot.svelte';
  import { proxyLabel, type Proxy } from './format';

  type Pool = components['schemas']['Pool'];

  let {
    open = $bindable(false),
    pool,
    proxies,
    onsaved,
    ondelete,
  }: { open?: boolean; pool?: Pool; proxies: Proxy[]; onsaved: () => void; ondelete: (pool: Pool) => void } = $props();

  const modes = [
    { value: 'sticky', label: 'Sticky per profile', hint: 'A profile keeps the same proxy between launches.' },
    { value: 'rotate', label: 'Rotate per launch', hint: 'Each launch takes the next healthy proxy.' },
  ];

  let name = $state('');
  let mode = $state('sticky');
  let selected = $state<Record<string, boolean>>({});
  let initial = $state('');
  let serverNameError = $state<string | null>(null);
  let saving = $state(false);

  const members = () => proxies.filter((p) => selected[p.id]).map((p) => p.id);
  const snapshot = () => JSON.stringify([name, mode, members()]);
  const dirty = $derived(open && initial !== '' && snapshot() !== initial);
  const nameRuleError = $derived(profileNameError(name.trim()));
  const nameError = $derived(name.trim() ? (nameRuleError ?? serverNameError) : null);

  $effect(() => {
    void name;
    untrack(() => (serverNameError = null));
  });

  $effect(() => {
    if (!open) return;
    untrack(() => {
      name = pool?.name ?? '';
      mode = pool?.mode ?? 'sticky';
      selected = Object.fromEntries((pool?.proxy_ids ?? []).map((id) => [id, true]));
      serverNameError = null;
      initial = snapshot();
    });
  });

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (nameRuleError) return;

    saving = true;
    const body = { name: name.trim(), mode: mode as 'sticky' | 'rotate', proxy_ids: members() };
    try {
      if (pool) await unwrap(api.PATCH('/v1/proxy-pools/{pool}', { params: { path: { pool: pool.id } }, body }));
      else await unwrap(api.POST('/v1/proxy-pools', { body }));
      toast.success(pool ? 'Pool saved' : 'Pool created');
      initial = '';
      onsaved();
      open = false;
    } catch (e) {
      if (e instanceof ApiError && ['Conflict', 'InvalidArgument'].includes(e.code)) serverNameError = e.message;
      else toast.apiError(e, "Couldn't save the pool");
    } finally {
      saving = false;
    }
  }
</script>

<Sheet
  bind:open
  title={pool ? 'Edit pool' : 'New pool'}
  {dirty}
  busy={saving}
  submit={{ label: pool ? 'Save pool' : 'Create pool', form: 'pool-form', loading: saving, disabled: !!nameRuleError }}
  remove={pool ? { label: 'Delete pool', onclick: () => ondelete(pool) } : undefined}
>
  <form id="pool-form" class="fields" onsubmit={save} novalidate>
    <Input label="Name" bind:value={name} required error={nameError} hint={nameError ? undefined : 'Use 1 to 64 characters from A-Z, a-z, 0-9, ".", "_" and "-".'} autocomplete="off" />
    <SegmentedControl label="Mode" bind:value={mode} options={modes} />
    <Field label="Proxies in this pool">
      <div class="members">
        {#each proxies as proxy (proxy.id)}
          <div class="member">
            <Checkbox label={proxyLabel(proxy)} bind:checked={() => !!selected[proxy.id], (checked) => (selected[proxy.id] = checked)} />
            <HealthDot {proxy} />
          </div>
        {:else}
          <p class="none">No proxies yet. Add one on the Proxies tab first.</p>
        {/each}
      </div>
    </Field>
  </form>
</Sheet>

<style>
  .fields {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }

  .members {
    display: flex;
    flex-direction: column;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }

  .member {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    min-height: var(--row-h);
    padding: var(--space-1) var(--space-3);
    border-bottom: 1px solid var(--border);
  }

  .member:last-child {
    border-bottom: 0;
  }

  .member :global(label) {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .none {
    padding: var(--space-3);
    color: var(--text-muted);
  }
</style>
