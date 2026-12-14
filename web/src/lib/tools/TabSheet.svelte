<script lang="ts">
  import { clip } from '$lib/format';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import Sheet from '$lib/ui/Sheet.svelte';
  import Tabs from '$lib/ui/Tabs.svelte';
  import Block from './Block.svelte';
  import Capture from './Capture.svelte';
  import Console from './Console.svelte';
  import Cookies from './Cookies.svelte';
  import Emulate from './Emulate.svelte';
  import Network from './Network.svelte';
  import WebStorage from './WebStorage.svelte';
  import { heldBy, type Tab } from './tab';

  const TOOLS = [
    { id: 'capture', label: 'Capture' },
    { id: 'console', label: 'Console' },
    { id: 'network', label: 'Network' },
    { id: 'cookies', label: 'Cookies' },
    { id: 'storage', label: 'Storage' },
    { id: 'emulate', label: 'Emulation' },
    { id: 'block', label: 'Blocking' },
  ];
  const TITLE_MAX = 120;

  let {
    open = $bindable(false),
    tool = $bindable('capture'),
    tab,
    instanceId,
    onclose,
  }: { open?: boolean; tool?: string; tab: Tab | undefined; instanceId: string; onclose?: () => void } = $props();

  const held = $derived(tab ? heldBy(tab) : null);
  const readonly = $derived(held !== null);
  const filesHref = $derived(`/files?browser=${instanceId}`);
  const current = $derived(TOOLS.some((t) => t.id === tool) ? tool : 'capture');
</script>

<Sheet bind:open title={tab ? clip(tab.title || tab.url || 'Untitled tab', TITLE_MAX) : 'Tab tools'} description={tab?.url ? clip(tab.url, TITLE_MAX) : undefined} wide {onclose}>
  {#if !tab}
    <EmptyState title="This tab has closed" description="Its tools went with it. Pick another tab from the list." />
  {:else}
    <div class="tools">
      {#if held}<p class="held" role="note">In use by {clip(held, 60)}. You can look, but changes need the tab: take control in the live view first.</p>{/if}
      <Tabs items={TOOLS} bind:value={tool} label="Tab tools" idPrefix="tab-tool" />
      <div role="tabpanel" id="tab-tool-panel-{current}" aria-labelledby="tab-tool-tab-{current}">
        {#key tab.id}
          {#if current === 'capture'}
            <Capture {tab} {filesHref} />
          {:else if current === 'console'}
            <Console {tab} {readonly} />
          {:else if current === 'network'}
            <Network {tab} {readonly} {filesHref} />
          {:else if current === 'cookies'}
            <Cookies {tab} {readonly} />
          {:else if current === 'storage'}
            <WebStorage {tab} {readonly} />
          {:else if current === 'emulate'}
            <Emulate {tab} {readonly} />
          {:else}
            <Block {tab} {readonly} />
          {/if}
        {/key}
      </div>
    </div>
  {/if}
</Sheet>

<style>
  .tools {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }

  .held {
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--warning-border);
    border-radius: var(--radius-lg);
    background: var(--warning-soft);
  }
</style>
