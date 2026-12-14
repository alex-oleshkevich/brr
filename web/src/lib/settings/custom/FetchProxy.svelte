<script lang="ts">
  import { allPools, allProxies } from '$lib/api/lists';
  import { liveQuery } from '$lib/api/live.svelte';
  import Select from '$lib/ui/Select.svelte';
  import type { ProxyChoice } from '../fields';
  import type { CustomProps } from '../form.svelte';

  let { field, form, lock, hint, error }: CustomProps = $props();

  const MODES: { value: ProxyChoice['mode']; label: string }[] = [
    { value: 'auto', label: 'Auto: a healthy proxy if any' },
    { value: 'off', label: 'Off' },
    { value: 'chosen', label: 'A proxy or pool' },
  ];

  const proxies = liveQuery(allProxies, { kinds: ['proxy.health'] });
  const pools = liveQuery(allPools, { kinds: [] });

  const value = $derived(form.values[field.key] as ProxyChoice);
  const options = $derived.by(() => {
    const all = [
      ...(proxies.data ?? []).map((proxy) => ({ value: `proxy:${proxy.id}`, label: `${proxy.host}:${proxy.port}` })),
      ...(pools.data ?? []).map((pool) => ({ value: `pool:${pool.id}`, label: `${pool.name} (pool)` })),
    ];
    if (value.choice && !all.some((option) => option.value === value.choice)) all.unshift({ value: value.choice, label: value.choice });
    return all;
  });

  const set = (next: Partial<ProxyChoice>) => (form.values[field.key] = { ...value, ...next });
</script>

<fieldset class="choices" name={field.key} disabled={Boolean(lock)}>
  <legend class="field-label">{field.label}</legend>
  {#each MODES as mode (mode.value)}
    <label class="choice">
      <input type="radio" name="{field.key}-mode" value={mode.value} checked={value.mode === mode.value} onchange={() => set({ mode: mode.value })} />
      {mode.label}
    </label>
  {/each}
  {#if value.mode === 'chosen'}
    <Select
      label="Proxy or pool"
      value={value.choice}
      onchange={(choice) => set({ choice })}
      {options}
      disabled={options.length === 0}
      {error}
      hint={options.length === 0 ? 'Add a proxy or a pool first.' : undefined}
    />
  {:else if error}
    <p class="field-error">{error}</p>
  {/if}
  {#if hint}<p class="field-hint">{hint}</p>{/if}
  {#if proxies.error || pools.error}<p class="field-hint">Couldn't load proxies. {(proxies.error ?? pools.error)?.message}</p>{/if}
</fieldset>

<style>
  .choices {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-inline-size: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    padding: 0;
    margin-bottom: var(--space-2);
  }

  .choice {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .choice input {
    accent-color: var(--brand);
  }
</style>
