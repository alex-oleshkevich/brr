<script lang="ts">
  import { allProfiles } from '$lib/api/lists';
  import { liveQuery } from '$lib/api/live.svelte';
  import Select from '$lib/ui/Select.svelte';
  import type { CustomProps } from '../form.svelte';

  let { field, form, lock, hint, error }: CustomProps = $props();

  const profiles = liveQuery(allProfiles, { kinds: ['profile.created', 'profile.deleted', 'profile.updated'] });

  const current = $derived(String(form.values[field.key] ?? ''));
  const options = $derived.by(() => {
    const names = (profiles.data ?? []).map((profile) => profile.name);
    if (current && !names.includes(current)) names.unshift(current);
    return names.map((name) => ({ value: name, label: name }));
  });
</script>

<Select
  name={field.key}
  label={field.label}
  bind:value={() => current, (name) => (form.values[field.key] = name)}
  {options}
  disabled={Boolean(lock)}
  badge={form.isEnv(field.key) ? 'From environment' : undefined}
  hint={profiles.error ? `${hint ?? ''} Couldn't load profiles. ${profiles.error.message}`.trim() : hint}
  {error}
/>
