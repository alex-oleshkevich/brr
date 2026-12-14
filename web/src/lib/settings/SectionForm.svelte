<script lang="ts">
  import { tick } from 'svelte';
  import { page } from '$app/state';
  import Button from '$lib/ui/Button.svelte';
  import Card from '$lib/ui/Card.svelte';
  import Disclosure from '$lib/ui/Disclosure.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import SaveBar from '$lib/ui/SaveBar.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';
  import { guardUnsaved } from '$lib/ui/unsaved';
  import CaptchaProvider from './custom/CaptchaProvider.svelte';
  import StorageBackend from './custom/StorageBackend.svelte';
  import type { Block, SectionDef } from './fields';
  import { envName, SettingsForm } from './form.svelte';
  import SettingField from './SettingField.svelte';
  import { FOCUS_PARAM, type SettingsSection } from './sections';

  let { section, def }: { section: SettingsSection; def: SectionDef } = $props();

  const COMPONENTS = { backend: StorageBackend, 'captcha-provider': CaptchaProvider };
  const FLASH_MS = 1600;

  // The page keys this component on the section, so the definition never changes under it.
  // svelte-ignore state_referenced_locally
  const { blocks, note } = def;
  const fields = blocks.flatMap((block) => block.fields);
  const basic = blocks.filter((block) => !block.advanced);
  const advanced = blocks.filter((block) => block.advanced);
  const focus = page.url.searchParams.get(FOCUS_PARAM);
  const form = new SettingsForm(fields);
  // svelte-ignore state_referenced_locally
  guardUnsaved(() => form.unsaved, `${section.label} has unsaved changes. They will be lost.`);

  let advancedOpen = $state(advanced.some((block) => block.fields.some((field) => field.key === focus)));
  let revealed = false;

  const pinned = $derived(fields.filter((field) => field.kind !== 'info' && field.kind !== 'link' && form.isEnv(field.key)));

  $effect(() => {
    if (advanced.some((block) => block.fields.some((field) => form.error(field.key)))) advancedOpen = true;
  });

  $effect(() => {
    if (form.loading || revealed || !focus) return;
    revealed = true;
    void tick().then(() => {
      const target = document.getElementById(`setting-${focus}`);
      if (!target) return;
      target.scrollIntoView({ block: 'center' });
      target.querySelector<HTMLElement>('input:not([type="hidden"]), select, textarea, button')?.focus({ preventScroll: true });
      target.classList.add('flash');
      setTimeout(() => target.classList.remove('flash'), FLASH_MS);
    });
  });
</script>

{#snippet blockBody(block: Block)}
  <div class="fields">
    {#if block.component}
      {@const Extra = COMPONENTS[block.component]}
      <Extra {form} />
    {/if}
    {#each block.fields as field (field.key)}
      {#if field.kind !== 'external'}<SettingField {field} {form} />{/if}
    {/each}
  </div>
{/snippet}

<PageHeader title={section.label} description={section.description} breadcrumb={[{ label: 'Settings', href: '/settings' }]} />

<div class="section">
  {#if note}
    <p class="note">
      {note.text}
      {#each note.links as link, i (link.href)}{i > 0 ? (i === note.links.length - 1 ? ' and ' : ', ') : ' '}<a href={link.href}>{link.label}</a>{/each}
    </p>
  {/if}

  {#if form.loadError}
    <EmptyState tone="danger" title="Couldn't load settings" description={form.loadError.message}>
      {#snippet action()}<Button onclick={form.load}>Retry</Button>{/snippet}
    </EmptyState>
  {:else if form.loading && form.settings === undefined}
    <div class="section" aria-busy="true">
      <Skeleton height="160px" radius="var(--radius-lg)" />
      <Skeleton height="160px" radius="var(--radius-lg)" />
    </div>
  {:else}
    {#if pinned.length}
      <div class="pinned" role="note">
        <p><strong>Set by the environment.</strong> These can't be changed here until the variable is removed and the daemon restarts:</p>
        <ul>
          {#each pinned as field (field.key)}<li>{field.label} <code>{envName(field.key)}</code></li>{/each}
        </ul>
      </div>
    {/if}

    {#each basic as block, i (i)}
      <Card title={block.title} description={block.description}>{@render blockBody(block)}</Card>
    {/each}

    {#if advanced.length}
      <Disclosure summary="Advanced" bind:open={advancedOpen}>
        <div class="advanced">
          {#each advanced as block, i (i)}
            <section>
              <h2>{block.title}</h2>
              {#if block.description}<p class="note">{block.description}</p>{/if}
              {@render blockBody(block)}
            </section>
          {/each}
        </div>
      </Disclosure>
    {/if}
  {/if}

  <SaveBar dirty={form.dirty} saving={form.saving} disabled={form.invalid} onsave={form.save} ondiscard={form.discard} />
</div>

<style>
  .section {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    max-width: 880px;
  }

  .fields {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 280px), 1fr));
    gap: var(--space-5) var(--space-4);
  }

  .note {
    color: var(--text-muted);
  }

  .note a {
    text-decoration: underline;
  }

  .pinned {
    padding: var(--space-3) var(--space-4);
    background: var(--info-soft);
    border: 1px solid var(--info-border);
    border-radius: var(--radius-md);
  }

  .pinned ul {
    margin: var(--space-2) 0 0;
    padding-left: var(--space-5);
  }

  .pinned code {
    font-family: var(--font-mono);
    font-size: var(--text-mono-size);
    overflow-wrap: anywhere;
  }

  .advanced {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    padding-top: var(--space-4);
  }

  .advanced section {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .advanced h2 {
    font-size: var(--text-base-size);
    line-height: var(--text-base-line);
  }
</style>
