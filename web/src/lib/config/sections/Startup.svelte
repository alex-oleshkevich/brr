<script lang="ts">
  import { untrack } from 'svelte';
  import Input from '$lib/ui/Input.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Switch from '$lib/ui/Switch.svelte';
  import { fieldError } from '../form';
  import type { SectionProps } from '../form';

  const MAX_PRIORITY = 9;
  const ADMISSION_OPTIONS = [
    { value: '', label: 'Default' },
    { value: 'queue', label: 'Wait in line' },
    { value: 'reject', label: 'Fail right away' },
    { value: 'evict', label: 'Make room (stop the least recently used idle browser)' },
  ];

  let { settings, readonly = false, errors, reportInvalid }: SectionProps = $props();

  let startUrl = $state(untrack(() => settings.start_url ?? ''));
  let priority = $state<number | null>(untrack(() => settings.priority ?? null));
  let admission = $state(untrack(() => settings.admission ?? ''));

  const priorityError = $derived(
    priority !== null && !(Number.isInteger(priority) && priority >= 0 && priority <= MAX_PRIORITY)
      ? `Enter a whole number from 0 to ${MAX_PRIORITY}.`
      : null,
  );

  // "example.com" is what people type; the daemon wants a full URL.
  const withScheme = (value: string) => (/^[a-z][a-z0-9+.-]*:/i.test(value) ? value : `https://${value}`);

  $effect(() => {
    const start = startUrl.trim();
    settings.start_url = start ? withScheme(start) : null;
  });
  $effect(() => {
    settings.priority = priority !== null && priorityError === null ? priority : null;
  });
  $effect(() => {
    settings.admission = (admission || null) as typeof settings.admission;
  });
  $effect(() => {
    reportInvalid('priority', priorityError !== null);
    return () => reportInvalid('priority', false);
  });
</script>

<div class="fields">
  <Input
    label="Start page"
    type="text"
    bind:value={startUrl}
    readonly={readonly}
    placeholder={readonly ? 'Not set' : 'example.com'}
    autocomplete="off"
    error={fieldError(errors, 'settings.start_url')}
    hint="Opens in the first tab when there are no tabs to reopen."
  />
  <Switch label="Reopen tabs from last time" bind:checked={settings.restore_tabs} disabled={readonly} hint="When the browser closes, its tabs open again at the next start." />
  <div class="pair">
    <Input
      label="Priority"
      type="number"
      min={0}
      max={MAX_PRIORITY}
      step={1}
      bind:value={priority}
      readonly={readonly}
      placeholder={readonly ? 'Not set' : 'Default'}
      hint="Higher starts first when brr is at capacity."
      error={priorityError ?? fieldError(errors, 'settings.priority')}
    />
    <Select label="When at capacity" bind:value={admission} options={ADMISSION_OPTIONS} disabled={readonly} />
  </div>
  <Switch label="Exclusive" bind:checked={settings.exclusive} disabled={readonly} hint="Agents can't open tabs in this browser while you hold it." />
</div>

<style>
  .fields {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-3);
  }
</style>
