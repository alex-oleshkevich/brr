<script lang="ts">
  import type { Component } from 'svelte';
  import { duration } from '$lib/format';
  import Input from '$lib/ui/Input.svelte';
  import SecretField from '$lib/ui/SecretField.svelte';
  import SegmentedControl from '$lib/ui/SegmentedControl.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Switch from '$lib/ui/Switch.svelte';
  import Textarea from '$lib/ui/Textarea.svelte';
  import EngineOrder from './custom/EngineOrder.svelte';
  import FetchProxy from './custom/FetchProxy.svelte';
  import ProfilePicker from './custom/ProfilePicker.svelte';
  import TagLimits from './custom/TagLimits.svelte';
  import type { FieldDef } from './fields';
  import { pick, type CustomProps, type SettingsForm } from './form.svelte';

  let { field, form }: { field: FieldDef; form: SettingsForm } = $props();

  const CUSTOM: Record<string, Component<CustomProps>> = {
    'limits.max_instances_per_tag': TagLimits,
    'fetch.engines': EngineOrder,
    'fetch.proxy': FetchProxy,
    'oneshot.profile': ProfilePicker,
  };
  const UNIT_MS = { s: 1000, min: 60_000 };
  const RESTART_NOTE = 'Takes effect after the daemon restarts.';

  const key = $derived(field.key);
  const lock = $derived(form.lockReason(key));
  const restart = $derived(form.restartRequired.includes(key));
  const error = $derived(form.error(key));
  const warning = $derived(field.warn?.(form.values) ?? null);
  const badge = $derived(form.isEnv(key) ? 'From environment' : restart ? 'Restart required' : undefined);
  const span = $derived(!['text', 'url', 'number', 'duration', 'time', 'select', 'info'].includes(field.kind));
  const spelled = $derived.by(() => {
    const value = form.values[key];
    if (field.kind !== 'duration' || !field.unit || typeof value !== 'number' || value < 60) return null;
    return `That is ${duration(value * UNIT_MS[field.unit])}.`;
  });
  const hint = $derived([lock ?? field.hint, restart && !lock ? RESTART_NOTE : null, spelled].filter(Boolean).join(' ') || undefined);
  const Custom = $derived(CUSTOM[key]);

  const text = () => form.values[key] as string;
  const number = () => form.values[key] as number | null;
  const set = (value: unknown) => (form.values[key] = value);
</script>

<div class="setting" class:span id="setting-{key}">
  {#if field.kind === 'number' || field.kind === 'duration'}
    <Input name={key} label={field.label} type="number" min={field.min} max={field.max} step={field.step ?? 1} bind:value={number, set} readonly={Boolean(lock)} {badge} {hint} {error} />
  {:else if field.kind === 'text' || field.kind === 'url' || field.kind === 'time'}
    <Input name={key} label={field.label} type={field.kind} placeholder={field.placeholder} autocomplete="off" bind:value={text, set} readonly={Boolean(lock)} {badge} {hint} {error} />
  {:else if field.kind === 'select'}
    <Select name={key} label={field.label} options={field.options ?? []} bind:value={text, set} disabled={Boolean(lock)} {badge} {hint} {error} />
  {:else if field.kind === 'choice'}
    <p class="field-label" aria-hidden="true">{field.label}</p>
    <SegmentedControl name={key} label={field.label} options={field.options ?? []} bind:value={text, set} disabled={Boolean(lock)} />
    {#if hint}<p class="field-hint">{hint}</p>{/if}
  {:else if field.kind === 'toggle'}
    <Switch name={key} label={field.label} bind:checked={() => form.values[key] === true, set} disabled={Boolean(lock)} {hint} />
  {:else if field.kind === 'list'}
    <Textarea name={key} label={field.label} rows={4} bind:value={text, set} readonly={Boolean(lock)} {hint} {error} />
  {:else if field.kind === 'secret'}
    {@const stored = form.secrets[key] ?? { set: false }}
    <!-- A save or a new status closes the editor the user opened. -->
    {#key `${stored.set}${stored.hint}${form.saves}`}
      <SecretField label={field.label} {stored} bind:value={text, set} {hint} error={field.confirm ? null : error} autocomplete="new-password" />
    {/key}
    {#if field.confirm && text() !== ''}
      <Input label="Type it again" type="password" autocomplete="new-password" bind:value={() => form.confirmations[key] ?? '', (v) => (form.confirmations[key] = String(v ?? ''))} {error} />
    {/if}
  {:else if field.kind === 'info'}
    <fieldset class="info" name={field.value ? undefined : key}>
      <legend class="field-label">{field.label}</legend>
      <p class="value">{field.value ? field.value() : String(pick(form.settings, key) ?? 'Not set yet')}</p>
      {#if field.hint}<p class="field-hint">{field.hint}</p>{/if}
    </fieldset>
  {:else if field.kind === 'link'}
    <div class="link">
      <span class="field-label">{field.label}</span>
      <a href={field.href}>Change on the MCP tools page</a>
      {#if field.hint}<p class="field-hint">{field.hint}</p>{/if}
    </div>
  {:else if Custom}
    <Custom {field} {form} {lock} {hint} {error} />
  {/if}
  {#if warning}<p class="warning" role="status">{warning}</p>{/if}
</div>

<style>
  .setting {
    min-width: 0;
    scroll-margin-top: calc(var(--topbar-h) + var(--space-4));
    border-radius: var(--radius-md);
  }

  .setting.span {
    grid-column: 1 / -1;
  }

  .setting:global(.flash) {
    animation: flash 1.6s var(--ease-out);
  }

  @keyframes flash {
    from {
      box-shadow: 0 0 0 4px var(--ring);
    }
    to {
      box-shadow: 0 0 0 4px transparent;
    }
  }

  .setting > .field-label {
    margin-bottom: var(--space-2);
  }

  .setting > .field-hint {
    margin-top: var(--space-2);
  }

  .info {
    min-inline-size: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  .info legend {
    padding: 0;
  }

  .info .value {
    margin: var(--space-2) 0 0;
    color: var(--text);
  }

  .info .field-hint {
    margin-top: var(--space-1);
  }

  .link {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-1) var(--space-3);
  }

  .link a {
    text-decoration: underline;
  }

  .link .field-hint {
    flex-basis: 100%;
  }

  .warning {
    margin-top: var(--space-2);
    padding: var(--space-2) var(--space-3);
    background: var(--warning-soft);
    border: 1px solid var(--warning-border);
    border-radius: var(--radius-md);
    color: var(--text);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }
</style>
