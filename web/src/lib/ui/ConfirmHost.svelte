<script lang="ts">
  import Button from './Button.svelte';
  import Dialog from './Dialog.svelte';
  import Input from './Input.svelte';
  import { confirmState } from './confirm.svelte';

  const current = $derived(confirmState.current);
  let open = $state(false);
  let shown = $state<typeof confirmState.current>(null);
  let typed = $state('');

  const word = $derived(shown?.typeToConfirm);
  const locked = $derived(word !== undefined && typed.trim().toLowerCase() !== word.toLowerCase());

  $effect(() => {
    if (current) {
      shown = current;
      typed = '';
      open = true;
    }
  });

  function settle(ok: boolean) {
    if (!shown) return;
    shown.resolve(ok);
    confirmState.current = null;
    shown = null;
    open = false;
  }
</script>

<Dialog bind:open size="sm" title={shown?.title ?? ''} description={shown?.description} onclose={() => settle(false)}>
  {#if word}
    <form id="confirm-form" onsubmit={(e) => (e.preventDefault(), !locked && settle(true))}>
      <Input label="Type {word} to confirm" bind:value={typed} autocomplete="off" />
    </form>
  {/if}
  {#snippet footer()}
    {#if !shown?.info}<Button autofocus={shown?.tone === 'danger' && !word} onclick={() => settle(false)}>Cancel</Button>{/if}
    <Button variant={shown?.tone === 'danger' ? 'danger' : 'primary'} disabled={locked} onclick={() => settle(true)}>
      {shown?.confirmLabel}
    </Button>
  {/snippet}
</Dialog>
