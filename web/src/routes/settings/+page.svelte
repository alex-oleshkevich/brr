<script lang="ts">
  import { goto } from '$app/navigation';
  import { matchesText } from '$lib/list.svelte';
  import { SECTION_FIELDS } from '$lib/settings/fields';
  import { settingsGroups, settingsHref, settingsSections } from '$lib/settings/sections';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import Icon from '$lib/ui/Icon.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';

  const MAX_RESULTS = 30;

  const index = settingsSections.flatMap((section) =>
    SECTION_FIELDS[section.id].blocks.flatMap((block) =>
      block.fields.map((field) => ({
        field,
        section,
        where: block.title && block.title !== section.label ? `${section.label} › ${block.title}` : section.label,
        href: field.kind === 'link' && field.href ? field.href : settingsHref(section.id, field.key),
        // Read-only rows that are not config keys show no key.
        key: field.value ? undefined : field.key,
      })),
    ),
  );

  let query = $state('');

  const results = $derived(query.trim() ? index.filter((entry) => matchesText(query, entry.field.label, entry.key, entry.field.hint, entry.where)).slice(0, MAX_RESULTS) : []);

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && results.length) void goto(results[0].href);
  }
</script>

<PageHeader title="Settings" description="Everything brr keeps in config.toml. Find a setting by its name, key or what it does." />

<div class="landing">
  <div class="search">
    <Icon name="search" />
    <input class="control" type="search" aria-label="Search settings" placeholder="Search settings, for example idle, proxy or sandbox.memory_mb" autocomplete="off" bind:value={query} {onkeydown} />
  </div>

  {#if query.trim()}
    {#if results.length}
      <ul class="results" aria-label="Matching settings">
        {#each results as entry (entry.field.key)}
          <li>
            <a href={entry.href}>
              <span class="label">{entry.field.label}</span>
              {#if entry.key}<code>{entry.key}</code>{/if}
              <span class="where">{entry.where}</span>
              {#if entry.field.hint}<span class="hint">{entry.field.hint}</span>{/if}
            </a>
          </li>
        {/each}
      </ul>
    {:else}
      <EmptyState title="No settings match" description="Try another word, or a key such as idle.tab_min." />
    {/if}
  {:else}
    {#each settingsGroups as group (group.label)}
      <section aria-labelledby="group-{group.label}">
        <h2 id="group-{group.label}">{group.label}</h2>
        <div class="sections">
          {#each group.sections as section (section.id)}
            <a class="section" href={settingsHref(section.id)}>
              <span class="label">{section.label}</span>
              <span class="hint">{section.description}</span>
            </a>
          {/each}
        </div>
      </section>
    {/each}
  {/if}
</div>

<style>
  .landing {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    max-width: 880px;
  }

  .search {
    position: relative;
  }

  .search :global(svg) {
    position: absolute;
    top: 50%;
    left: var(--space-3);
    color: var(--text-muted);
    transform: translateY(-50%);
    pointer-events: none;
  }

  .search input {
    width: 100%;
    padding-left: calc(var(--space-3) + 16px + var(--space-2));
  }

  h2 {
    margin-bottom: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-xs-size);
    line-height: var(--text-xs-line);
    font-weight: 500;
  }

  .sections {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 260px), 1fr));
    gap: var(--space-3);
  }

  .section,
  .results a {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    padding: var(--space-3) var(--space-4);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    transition: border-color var(--duration-fast) var(--ease-standard);
  }

  .section:hover,
  .results a:hover {
    border-color: var(--border-strong);
  }

  .label {
    font-weight: 500;
  }

  .hint,
  .where {
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    line-height: var(--text-sm-line);
  }

  .results {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .results a {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 2px var(--space-3);
  }

  .results .hint {
    grid-column: 1 / -1;
  }

  code {
    justify-self: end;
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: var(--text-mono-size);
    line-height: var(--text-mono-line);
    overflow-wrap: anywhere;
  }

  .where {
    grid-column: 1;
  }

  @media (max-width: 639px) {
    .results a {
      grid-template-columns: minmax(0, 1fr);
    }

    code {
      justify-self: start;
    }
  }
</style>
