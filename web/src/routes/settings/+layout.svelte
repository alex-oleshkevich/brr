<script lang="ts">
  import { getSettings } from '$lib/api/settings';
  import type { Snippet } from 'svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import { liveQuery } from '$lib/api/live.svelte';
  import { SECTION_FIELDS } from '$lib/settings/fields';
  import { settingsGroups, settingsHref, settingsSections, SETTINGS_PATH, type SettingsSectionId } from '$lib/settings/sections';
  import Icon from '$lib/ui/Icon.svelte';

  let { children }: { children: Snippet } = $props();

  const LABELS = new Map(Object.values(SECTION_FIELDS).flatMap((def) => def.blocks.flatMap((block) => block.fields.map((field) => [field.key, field.label]))));

  const settings = liveQuery(() => getSettings(), { kinds: ['settings.changed'] });

  const current = $derived(settingsSections.find((section) => section.id === page.params.section)?.id);
  const pending = $derived((settings.data?.restart_pending ?? []).map((key) => LABELS.get(key) ?? key));

  function pick(e: Event & { currentTarget: HTMLSelectElement }) {
    const select = e.currentTarget;
    // A cancelled navigation (unsaved changes) leaves the select on the section still shown.
    void goto(settingsHref(select.value as SettingsSectionId)).finally(() => (select.value = current ?? ''));
  }
</script>

<div class="settings">
  <nav class="tree" aria-label="Settings sections">
    <a class="item all" href={SETTINGS_PATH} aria-current={current ? undefined : 'page'}><Icon name="search" />All settings</a>
    {#each settingsGroups as group (group.label)}
      <div class="group" role="group" aria-labelledby="settings-group-{group.label}">
        <p class="heading" id="settings-group-{group.label}">{group.label}</p>
        {#each group.sections as section (section.id)}
          <a class="item" href={settingsHref(section.id)} aria-current={section.id === current ? 'page' : undefined}>{section.label}</a>
        {/each}
      </div>
    {/each}
  </nav>

  {#if current}
    <label class="picker">
      <span class="field-label">Section</span>
      <select class="control" value={current} onchange={pick}>
        {#each settingsGroups as group (group.label)}
          <optgroup label={group.label}>
            {#each group.sections as section (section.id)}<option value={section.id}>{section.label}</option>{/each}
          </optgroup>
        {/each}
      </select>
    </label>
  {/if}

  <div class="content">
    {#if pending.length}
      <p class="restart" role="status">
        <Icon name="refresh" />
        <span><strong>Restart the daemon to apply</strong> {pending.join(', ')}. Until then brr keeps using the old values.</span>
      </p>
    {/if}
    {@render children()}
  </div>
</div>

<style>
  .settings {
    display: grid;
    grid-template-columns: 200px minmax(0, 1fr);
    gap: var(--space-8);
    align-items: start;
  }

  .tree {
    position: sticky;
    top: var(--space-4);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .heading {
    padding: var(--space-1) var(--space-2) 2px;
    color: var(--text-muted);
    font-size: var(--text-xs-size);
    line-height: var(--text-xs-line);
    font-weight: 500;
  }

  .item {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--control-h-sm);
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-md);
    color: var(--text-muted);
    font-weight: 500;
  }

  .item:hover {
    background: var(--surface-hover);
    color: var(--text);
  }

  .item[aria-current='page'] {
    background: var(--brand-soft);
    color: var(--text);
  }

  .picker {
    display: none;
  }

  .content {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .restart {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
    max-width: 880px;
    margin-bottom: var(--space-4);
    padding: var(--space-3) var(--space-4);
    background: var(--warning-soft);
    border: 1px solid var(--warning-border);
    border-radius: var(--radius-md);
  }

  .restart :global(svg) {
    flex: none;
    margin-top: 3px;
    color: var(--warning);
  }

  @media (max-width: 899px) {
    .settings {
      grid-template-columns: minmax(0, 1fr);
      gap: var(--space-4);
    }

    .tree {
      display: none;
    }

    .picker {
      display: flex;
      flex-direction: column;
      gap: var(--space-2);
    }
  }
</style>
