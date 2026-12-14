<script lang="ts">
  import { allBuilds } from '$lib/api/lists';
  import { liveQuery } from '$lib/api/live.svelte';
  import { INSTALLABLE_SOURCES, SOURCE_NAMES, type BuildSource } from '$lib/builds/labels';
  import Badge from '$lib/ui/Badge.svelte';
  import Button from '$lib/ui/Button.svelte';
  import type { CustomProps } from '../form.svelte';

  let { field, form, lock, hint, error }: CustomProps = $props();

  const builds = liveQuery(allBuilds, { kinds: ['build.installed', 'build.removed', 'build.channel_moved'] });

  const engines = $derived(form.values[field.key] as BuildSource[]);
  const installed = $derived(new Set((builds.data ?? []).filter((b) => b.state === 'installed' || b.state === 'registered').map((b) => b.source)));

  const name = (source: BuildSource) => SOURCE_NAMES[source] ?? source;
  const installHref = (source: BuildSource) => (INSTALLABLE_SOURCES.includes(source) ? `/versions?tab=available&source=${source}` : '/versions');

  function move(index: number, delta: number) {
    const next = engines.slice();
    const [item] = next.splice(index, 1);
    next.splice(index + delta, 0, item);
    form.values[field.key] = next;
  }
</script>

<fieldset class="engines" name={field.key} disabled={Boolean(lock)}>
  <legend class="field-label">{field.label}</legend>
  <ol>
    {#each engines as source, index (source)}
      <li>
        <span class="ord">{index + 1}</span>
        <span class="name">{name(source)}</span>
        <span class="moves">
          <Button size="sm" disabled={index === 0} aria-label="Move {name(source)} up" onclick={() => move(index, -1)}>Up</Button>
          <Button size="sm" disabled={index === engines.length - 1} aria-label="Move {name(source)} down" onclick={() => move(index, 1)}>Down</Button>
        </span>
        {#if builds.data}
          <Badge tone={installed.has(source) ? 'success' : 'neutral'}>{installed.has(source) ? 'Installed' : 'Not installed'}</Badge>
          {#if !installed.has(source)}<a href={installHref(source)}>Install</a>{/if}
        {/if}
      </li>
    {/each}
  </ol>
  {#if error}<p class="field-error">{error}</p>{/if}
  {#if hint}<p class="field-hint">{hint}</p>{/if}
  {#if builds.error}<p class="field-hint">Couldn't check which browsers are installed. {builds.error.message}</p>{/if}
</fieldset>

<style>
  .engines {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-inline-size: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    padding: 0;
    margin-bottom: var(--space-2);
  }

  ol {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li,
  .moves {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .ord {
    width: 1.5rem;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  .name {
    min-width: 10rem;
    font-weight: 500;
  }

  a {
    text-decoration: underline;
  }
</style>
