<script lang="ts">
  import { tick } from 'svelte';
  import Button from '$lib/ui/Button.svelte';
  import Input from '$lib/ui/Input.svelte';
  import type { TagRow } from '../fields';
  import type { CustomProps } from '../form.svelte';

  let { field, form, lock, hint, error }: CustomProps = $props();

  const NEW_ROW_MAX = 1;

  let list: HTMLElement | undefined = $state();

  const rows = $derived(form.values[field.key] as TagRow[]);

  async function add() {
    form.values[field.key] = [...rows, { tag: '', max: NEW_ROW_MAX }];
    await tick();
    list?.querySelectorAll<HTMLInputElement>('input[type="text"]')[rows.length - 1]?.focus();
  }

  async function remove(index: number) {
    form.values[field.key] = rows.filter((_, i) => i !== index);
    await tick();
    const buttons = list?.querySelectorAll<HTMLElement>('[data-remove]') ?? [];
    (buttons[Math.min(index, buttons.length - 1)] ?? list?.querySelector<HTMLElement>('[data-add]'))?.focus();
  }
</script>

<fieldset class="tags" name={field.key} bind:this={list}>
  <legend class="field-label">{field.label}</legend>
  {#each rows as row, i (i)}
    <div class="row">
      <Input label="Tag" hideLabel={i > 0} bind:value={row.tag} readonly={Boolean(lock)} />
      <Input label="At most" hideLabel={i > 0} type="number" min={0} step={1} bind:value={row.max} readonly={Boolean(lock)} />
      {#if !lock}
        <div class="remove" class:first={i === 0}>
          <Button variant="ghost" iconOnly icon="x" data-remove aria-label="Remove tag limit {row.tag}" onclick={() => remove(i)} />
        </div>
      {/if}
    </div>
  {/each}
  {#if !lock}<div><Button variant="ghost" icon="plus" data-add onclick={add}>Add a tag limit</Button></div>{/if}
  {#if error}<p class="field-error">{error}</p>{/if}
  {#if hint}<p class="field-hint">{hint}</p>{/if}
</fieldset>

<style>
  .tags {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-inline-size: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    padding: 0;
    margin-bottom: var(--space-2);
  }

  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(96px, 160px) auto;
    gap: var(--space-3);
    align-items: start;
  }

  .remove.first {
    padding-top: calc(var(--text-sm-line) + var(--space-2));
  }
</style>
