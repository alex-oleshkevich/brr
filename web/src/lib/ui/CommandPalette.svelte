<script lang="ts">
  import { tick } from 'svelte';
  import { goto } from '$app/navigation';
  import { allInstances, allProfiles, allTemplates } from '$lib/api/lists';
  import type { components } from '$lib/api/schema';
  import { templateTitle } from '$lib/config/templates';
  import { profileLabel } from '$lib/instances/actions';
  import { launchProfile } from '$lib/instances/launch';
  import { matchesText } from '$lib/list.svelte';
  import { nav } from '$lib/nav';
  import { settingsHref, settingsSections } from '$lib/settings/sections';
  import { ACTIVE_STATES, stateLabel } from '$lib/state';
  import { theme } from '$lib/theme.svelte';
  import Icon, { type IconName } from './Icon.svelte';

  type Profile = components['schemas']['Profile'];
  type Template = components['schemas']['Template'];
  type Instance = components['schemas']['Instance'];
  type Command = { id: string; label: string; hint?: string; icon: IconName; run: () => void };
  type Group = { name: string; limit: number; commands: Command[] };

  const LAUNCH_SUGGESTIONS = 3;
  const PAGE_LIMIT = 8;
  const OBJECT_LIMIT = 6;

  let { open = $bindable(false) }: { open?: boolean } = $props();

  let dialog = $state<HTMLDialogElement>();
  let query = $state('');
  let active = $state(0);
  let profiles = $state.raw<Profile[]>([]);
  let templates = $state.raw<Template[]>([]);
  let browsers = $state.raw<Instance[]>([]);
  let failed = $state(false);

  const go = (href: string) => () => void goto(href);

  const pages: Command[] = nav.flatMap((group) =>
    group.items.map((item) => ({
      id: `page:${item.href}`,
      label: item.label,
      hint: group.label,
      icon: item.icon,
      run: go(item.href),
    })),
  );

  const actions: Command[] = [
    { id: 'action:launch', label: 'Launch a browser…', icon: 'play', run: go('/browsers?launch=1') },
    { id: 'action:new-profile', label: 'New profile…', icon: 'plus', run: go('/profiles?new=1') },
    { id: 'action:new-template', label: 'New template…', icon: 'plus', run: go('/templates?new=1') },
    { id: 'action:add-extension', label: 'Add extension…', icon: 'puzzle', run: go('/extensions?add=1') },
    { id: 'action:add-login', label: 'Add login…', icon: 'key', run: go('/logins?add=1') },
    { id: 'action:install', label: 'Install a browser version…', icon: 'download', run: go('/versions?tab=available') },
    { id: 'action:theme-light', label: 'Use light theme', icon: 'sun', run: () => void theme.set('light') },
    { id: 'action:theme-dark', label: 'Use dark theme', icon: 'moon', run: () => void theme.set('dark') },
    { id: 'action:theme-system', label: 'Use system theme', icon: 'monitor', run: () => void theme.set('system') },
  ];

  const settings = $derived<Command[]>(
    settingsSections.map((section) => ({
      id: `settings:${section.id}`,
      label: `Settings: ${section.label}`,
      icon: 'settings',
      run: go(settingsHref(section.id)),
    })),
  );

  const ownProfiles = $derived(profiles.filter((p) => !p.builtin));
  const matchingProfiles = $derived(ownProfiles.filter((p) => matchesText(query, p.name, ...p.tags)));

  const groups = $derived.by<Group[]>(() => {
    const searching = query.trim() !== '';
    const launches: Command[] = searching
      ? matchingProfiles.slice(0, LAUNCH_SUGGESTIONS).map((p) => ({ id: `launch:${p.id}`, label: `Launch ${p.name}`, icon: 'play', run: () => launchProfile(p, {}) }))
      : [];

    const all: Group[] = [
      { name: 'Pages', limit: searching ? PAGE_LIMIT : pages.length, commands: pages.filter((c) => matchesText(query, c.label, c.hint)) },
      { name: 'Actions', limit: PAGE_LIMIT, commands: [...launches, ...actions.filter((c) => matchesText(query, c.label))] },
      {
        name: 'Profiles',
        limit: OBJECT_LIMIT,
        commands: searching ? matchingProfiles.map((p) => ({ id: `profile:${p.id}`, label: p.name, hint: p.kind === 'persistent' ? 'Keeps data' : 'Fresh each time', icon: 'user', run: go(`/profiles/${p.id}`) })) : [],
      },
      {
        name: 'Templates',
        limit: OBJECT_LIMIT,
        commands: searching
          ? templates.filter((t) => matchesText(query, templateTitle(t), t.name)).map((t) => ({ id: `template:${t.id}`, label: templateTitle(t), hint: t.builtin ? 'Built-in' : undefined, icon: 'template', run: go(`/templates/${t.id}`) }))
          : [],
      },
      {
        name: 'Browsers',
        limit: OBJECT_LIMIT,
        commands: searching
          ? browsers.filter((b) => matchesText(query, profileLabel(b), b.template_name)).map((b) => ({ id: `browser:${b.id}`, label: profileLabel(b), hint: stateLabel(b.state), icon: 'browser', run: go(`/browsers/${b.id}`) }))
          : [],
      },
      { name: 'Settings', limit: OBJECT_LIMIT, commands: searching ? settings.filter((c) => matchesText(query, c.label)) : [] },
    ];

    return all
      .map((group) => ({ ...group, commands: group.commands.slice(0, group.limit) }))
      .filter((group) => group.commands.length > 0);
  });
  const flat = $derived(groups.flatMap((group) => group.commands));

  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) {
      query = '';
      active = 0;
      dialog.showModal();
      void load();
    } else if (!open && dialog.open) {
      dialog.close();
    }
  });

  async function load() {
    failed = false;
    try {
      [profiles, templates, browsers] = await Promise.all([allProfiles(), allTemplates(), allInstances({ state: ACTIVE_STATES.join(',') })]);
    } catch {
      failed = true;
    }
  }

  function run(command: Command) {
    open = false;
    command.run();
  }

  async function onkeydown(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (flat.length === 0) return;
      active = (active + (e.key === 'ArrowDown' ? 1 : -1) + flat.length) % flat.length;
      await tick();
      document.getElementById(`palette-option-${active}`)?.scrollIntoView({ block: 'nearest' });
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const command = flat[active];
      if (command) run(command);
    }
  }

  function onwindowkeydown(e: KeyboardEvent) {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      open = !open;
    }
  }

  const indexOf = (command: Command) => flat.indexOf(command);
</script>

<svelte:window onkeydown={onwindowkeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog class="palette" aria-label="Command palette" bind:this={dialog} onclose={() => (open = false)} onclick={(e) => e.target === dialog && (open = false)}>
  <div class="search">
    <Icon name="search" />
    <input
      bind:value={query}
      oninput={() => (active = 0)}
      {onkeydown}
      type="text"
      role="combobox"
      aria-label="Search pages, profiles, templates, browsers and actions"
      aria-expanded="true"
      aria-controls="palette-list"
      aria-autocomplete="list"
      aria-activedescendant={flat.length ? `palette-option-${active}` : undefined}
      placeholder="Search pages, profiles, templates, actions…"
      autocomplete="off"
      spellcheck="false"
    />
    <kbd>Esc</kbd>
  </div>

  <div class="list" id="palette-list" role="listbox" aria-label="Results">
    {#each groups as group (group.name)}
      <div class="group" role="group" aria-labelledby="palette-group-{group.name}">
        <p class="group-name" id="palette-group-{group.name}">{group.name}</p>
        {#each group.commands as command (command.id)}
          {@const index = indexOf(command)}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div
            class="option"
            class:active={index === active}
            id="palette-option-{index}"
            role="option"
            tabindex="-1"
            aria-selected={index === active}
            onclick={() => run(command)}
            onpointermove={() => (active = index)}
          >
            <Icon name={command.icon} />
            <span class="label truncate">{command.label}</span>
            {#if command.hint}<span class="hint">{command.hint}</span>{/if}
            {#if index === active}<span class="enter" aria-hidden="true"><Icon name="enter" size={14} /></span>{/if}
          </div>
        {/each}
      </div>
    {:else}
      <p class="none">No pages, objects or actions match “{query.trim()}”.</p>
    {/each}
    {#if failed}<p class="none">Couldn't load profiles, templates and browsers. Pages and actions still work.</p>{/if}
  </div>

  <footer>
    <span><kbd>↑</kbd><kbd>↓</kbd> to move</span>
    <span><kbd>Enter</kbd> to open</span>
    <span><kbd>Ctrl</kbd><kbd>K</kbd> to toggle</span>
  </footer>
</dialog>

<style>
  .palette {
    width: min(640px, calc(100vw - var(--space-8)));
    max-height: min(520px, calc(100vh - 20vh));
    margin: 12vh auto auto;
    padding: 0;
    overflow: hidden;
    background: var(--surface-raised);
    color: var(--text);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-2);
    opacity: 0;
    transform: translateY(-8px) scale(0.98);
    transition:
      opacity var(--duration-base) var(--ease-out),
      transform var(--duration-base) var(--ease-out),
      overlay var(--duration-base) allow-discrete,
      display var(--duration-base) allow-discrete;
  }

  .palette[open] {
    display: flex;
    flex-direction: column;
    opacity: 1;
    transform: none;
  }

  @starting-style {
    .palette[open] {
      opacity: 0;
      transform: translateY(-8px) scale(0.98);
    }
  }

  .palette::backdrop {
    background: var(--scrim);
  }

  .search {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-3);
    height: 52px;
    padding: 0 var(--space-4);
    border-bottom: 1px solid var(--border);
    color: var(--text-muted);
  }

  .search input {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0;
    background: none;
    border: 0;
    color: var(--text);
    font-size: var(--text-lg-size);
    outline: none;
  }

  .search input::placeholder {
    color: var(--text-muted);
  }

  .list {
    flex: 1;
    padding: var(--space-2);
    overflow-y: auto;
    overscroll-behavior: contain;
  }

  .group + .group {
    margin-top: var(--space-2);
  }

  .group-name {
    padding: var(--space-1) var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-xs-size);
    line-height: var(--text-xs-line);
    font-weight: 500;
  }

  .option {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    height: 36px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-md);
    color: var(--text-muted);
    cursor: pointer;
  }

  .option.active {
    background: var(--surface-hover);
    color: var(--text);
  }

  .option.active :global(.icon) {
    color: var(--brand);
  }

  .label {
    flex: 1;
    min-width: 0;
  }

  .hint {
    color: var(--text-muted);
    font-size: var(--text-sm-size);
    white-space: nowrap;
  }

  .enter {
    display: flex;
    color: var(--text-muted);
  }

  .none {
    padding: var(--space-6) var(--space-3);
    color: var(--text-muted);
    text-align: center;
  }

  footer {
    display: flex;
    flex: none;
    gap: var(--space-4);
    padding: var(--space-2) var(--space-4);
    border-top: 1px solid var(--border);
    background: var(--surface-sunken);
    color: var(--text-muted);
    font-size: var(--text-xs-size);
    line-height: var(--text-xs-line);
  }

  kbd {
    display: inline-grid;
    place-items: center;
    min-width: 20px;
    height: 20px;
    margin-right: 2px;
    padding: 0 var(--space-1);
    background: var(--surface-hover);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    font: 500 var(--text-xs-size) / 1 var(--font-sans);
  }

  @media (max-width: 639px) {
    .palette {
      margin-top: var(--space-4);
    }

    footer {
      display: none;
    }
  }
</style>
