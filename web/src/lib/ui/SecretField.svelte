<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';
  import Button from './Button.svelte';

  type Stored = { set: boolean; hint?: string | null };

  let {
    value = $bindable(''),
    label,
    stored,
    required = false,
    error = null,
    hint,
    autocomplete = 'off',
  }: {
    value?: string;
    label: string;
    // Absent for a new item: the field is a plain empty input. Never holds the secret itself.
    stored?: Stored | null;
    required?: boolean;
    error?: string | null;
    hint?: string;
    autocomplete?: HTMLInputAttributes['autocomplete'];
  } = $props();

  const uid = $props.id();
  const inputId = `secret-${uid}`;

  let replacing = $state(false);
  let shown = $state(false);

  const editing = $derived(!stored || replacing);
  // The daemon's hint is "…" plus the last characters.
  const masked = $derived(stored?.hint && stored.hint !== '…' ? `•••• ${stored.hint.slice(1)}` : '••••••••');
  const describedBy = $derived([error ? `${inputId}-error` : null, hint ? `${inputId}-hint` : null].filter(Boolean).join(' ') || undefined);

  function cancel() {
    value = '';
    replacing = false;
    shown = false;
  }
</script>

<div class="field">
  {#if editing}
    <label class="field-label" for={inputId}>{label}</label>
    <div class="row">
      <input
        class="control"
        id={inputId}
        type={shown ? 'text' : 'password'}
        bind:value
        {required}
        {autocomplete}
        spellcheck="false"
        aria-invalid={error ? 'true' : undefined}
        aria-describedby={describedBy}
      />
      <Button variant="ghost" size="sm" onclick={() => (shown = !shown)} aria-pressed={shown}>{shown ? 'Hide' : 'Show'}</Button>
      {#if stored}<Button variant="ghost" size="sm" onclick={cancel}>Cancel</Button>{/if}
    </div>
  {:else}
    <span class="field-label" id="{inputId}-label">{label}</span>
    <div class="row stored" role="group" aria-labelledby="{inputId}-label">
      <span class={stored?.set ? 'masked' : 'unset'}>{stored?.set ? masked : 'Not set'}</span>
      <Button size="sm" onclick={() => (replacing = true)}>{stored?.set ? 'Replace' : 'Add'}</Button>
    </div>
  {/if}
  {#if error || hint}
    <div class="field-note">
      {#if error}<p class="field-error" id="{inputId}-error">{error}</p>{/if}
      {#if hint}<p class="field-hint" id="{inputId}-hint">{hint}</p>{/if}
    </div>
  {/if}
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .row input {
    flex: 1;
    min-width: 0;
  }

  .stored {
    justify-content: space-between;
    min-height: var(--control-h-md);
    padding: 0 var(--space-1) 0 var(--space-3);
    background: var(--surface-sunken);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }

  .masked {
    font-family: var(--font-mono);
    font-size: var(--text-sm-size);
    letter-spacing: 0.04em;
  }

  .unset {
    color: var(--text-muted);
  }
</style>
