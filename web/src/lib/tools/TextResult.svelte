<script lang="ts">
  import { saveBlob } from '$lib/download';
  import { clip, count } from '$lib/format';
  import Button from '$lib/ui/Button.svelte';
  import CodeBlock from '$lib/ui/CodeBlock.svelte';
  import { MAX_TEXT } from './tab';

  let { text, label, filename, mime = 'text/plain' }: { text: string; label: string; filename: string; mime?: string } = $props();

  const shown = $derived(clip(text, MAX_TEXT));
</script>

<div class="result">
  <div class="head">
    <span class="note">
      {#if text.length > MAX_TEXT}Showing the first {count(MAX_TEXT)} characters; the download has all {count(text.length)}.{:else}{count(text.length)} characters{/if}
    </span>
    <Button size="sm" icon="download" onclick={() => saveBlob(new Blob([text], { type: mime }), filename)}>Download</Button>
  </div>
  <CodeBlock code={shown} {label} maxHeight="480px" wrap />
</div>

<style>
  .result {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .note {
    color: var(--text-muted);
    font-size: var(--text-sm-size);
  }
</style>
