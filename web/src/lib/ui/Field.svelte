<script lang="ts">
  import type { Snippet } from 'svelte';

  let { label, hint, error = null, children }: { label: string; hint?: string; error?: string | null; children: Snippet } = $props();
</script>

<fieldset>
  <legend class="field-label">{label}</legend>
  {@render children()}
  {#if error || hint}
    <div class="field-note">
      {#if error}<p class="field-error">{error}</p>{/if}
      {#if hint}<p class="field-hint">{hint}</p>{/if}
    </div>
  {/if}
</fieldset>

<style>
  fieldset {
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    padding: 0;
    margin-bottom: var(--space-2);
  }

  .field-note {
    margin-top: var(--space-2);
  }
</style>
