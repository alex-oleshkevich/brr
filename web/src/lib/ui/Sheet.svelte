<script lang="ts">
  import type { Snippet } from 'svelte';
  import Button from './Button.svelte';
  import { confirm } from './confirm.svelte';

  let {
    open = $bindable(false),
    title,
    description,
    dirty = false,
    busy = false,
    wide = false,
    children,
    submit,
    remove,
    onclose,
  }: {
    open?: boolean;
    title: string;
    description?: string;
    dirty?: boolean;
    busy?: boolean;
    wide?: boolean;
    children: Snippet;
    // `label` is "<Verb> <object>" ("Save proxy"), as in Dialog.
    submit?: { label: string; form: string; loading?: boolean; disabled?: boolean };
    remove?: { label: string; onclick: () => void };
    onclose?: () => void;
  } = $props();

  const uid = $props.id();
  let dialog: HTMLDialogElement;

  $effect(() => {
    if (open && !dialog.open) {
      dialog.showModal();
      dialog.querySelector<HTMLElement>('[data-autofocus], .body input:not([type="hidden"]), .body select, .body textarea')?.focus();
    } else if (!open && dialog.open) {
      dialog.close();
    }
  });

  async function requestClose() {
    if (busy) return;
    if (dirty) {
      const ok = await confirm({ title: 'Discard changes?', description: `Your edits in ${title} are lost.`, confirmLabel: 'Discard', tone: 'danger' });
      if (!ok) return;
    }
    dialog.close();
  }

  function handleClose() {
    open = false;
    onclose?.();
  }
</script>

<!-- Esc arrives as the native cancel event; it is held back to ask first when there are unsaved edits. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
  bind:this={dialog}
  class="sheet"
  class:wide
  aria-labelledby="sheet-{uid}-title"
  aria-describedby={description ? `sheet-${uid}-desc` : undefined}
  onclose={handleClose}
  oncancel={(e) => {
    e.preventDefault();
    void requestClose();
  }}
  onclick={(e) => e.target === dialog && void requestClose()}
>
  <div class="panel">
    <header>
      <div>
        <h2 id="sheet-{uid}-title">{title}</h2>
        {#if description}<p id="sheet-{uid}-desc">{description}</p>{/if}
      </div>
      <Button variant="ghost" size="sm" iconOnly icon="x" aria-label="Close" onclick={requestClose} />
    </header>
    <div class="body">
      {#if open}{@render children()}{/if}
    </div>
    <footer>
      {#if remove}
        <span class="remove"><Button variant="ghost" disabled={busy} onclick={remove.onclick}>{remove.label}</Button></span>
      {/if}
      <span class="end">
        <Button onclick={requestClose} disabled={busy}>{submit ? 'Cancel' : 'Close'}</Button>
        {#if submit}
          <Button variant="primary" type="submit" form={submit.form} loading={submit.loading} disabled={submit.disabled}>{submit.label}</Button>
        {/if}
      </span>
    </footer>
  </div>
</dialog>

<style>
  dialog {
    position: fixed;
    inset: 0 0 0 auto;
    width: min(var(--sheet-w), 100vw);
    max-width: none;
    height: 100dvh;
    max-height: none;
    margin: 0;
    padding: 0;
    overflow: hidden;
    background: var(--surface-raised);
    color: var(--text);
    border: 0;
    border-left: 1px solid var(--border);
    border-radius: var(--radius-lg) 0 0 var(--radius-lg);
    box-shadow: var(--shadow-2);
    opacity: 0;
    transform: translateX(24px);
    transition:
      opacity var(--duration-slow) var(--ease-out),
      transform var(--duration-slow) var(--ease-out);
  }

  dialog.wide {
    width: min(var(--sheet-w-wide), 100vw);
  }

  dialog[open] {
    opacity: 1;
    transform: none;
  }

  @starting-style {
    dialog[open] {
      opacity: 0;
      transform: translateX(24px);
    }
  }

  dialog::backdrop {
    background: var(--scrim);
    transition: opacity var(--duration-base) var(--ease-standard);
  }

  @starting-style {
    dialog[open]::backdrop {
      opacity: 0;
    }
  }

  .panel {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-4);
    padding: var(--space-5) var(--space-6) var(--space-4);
    border-bottom: 1px solid var(--border);
  }

  h2 {
    font-size: var(--text-lg-size);
    line-height: var(--text-lg-line);
    letter-spacing: -0.005em;
    overflow-wrap: anywhere;
  }

  p {
    margin-top: var(--space-1);
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  .body {
    flex: 1;
    min-height: 0;
    padding: var(--space-5) var(--space-6);
    overflow: auto;
  }

  footer {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-4) var(--space-6);
    border-top: 1px solid var(--border);
  }

  .end {
    display: flex;
    gap: var(--space-2);
    margin-left: auto;
  }

  .remove {
    margin-left: calc(var(--space-3) * -1);
  }

  .remove :global(.btn) {
    color: var(--danger);
  }

  .remove :global(.btn:hover:not(:disabled)) {
    background: var(--danger-soft);
    color: var(--danger);
  }

  @media (max-width: 639px) {
    dialog {
      border-left: 0;
      border-radius: 0;
    }

    header,
    .body,
    footer {
      padding-inline: var(--space-4);
    }
  }
</style>
