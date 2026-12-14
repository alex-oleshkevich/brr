<script lang="ts">
  import { api, unwrap, type ApiError } from '$lib/api/client';
  import type { components } from '$lib/api/schema';
  import { SOURCE_NAMES } from '$lib/builds/labels';
  import { captchaType } from '$lib/events/summary';
  import { bytes, clip } from '$lib/format';
  import Button from '$lib/ui/Button.svelte';
  import Checkbox from '$lib/ui/Checkbox.svelte';
  import CodeBlock from '$lib/ui/CodeBlock.svelte';
  import Disclosure from '$lib/ui/Disclosure.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import Input from '$lib/ui/Input.svelte';
  import KeyValue from '$lib/ui/KeyValue.svelte';
  import SegmentedControl from '$lib/ui/SegmentedControl.svelte';
  import Select from '$lib/ui/Select.svelte';
  import TextResult from '$lib/tools/TextResult.svelte';
  import { MAX_CELL, MAX_TEXT, asApiError } from '$lib/tools/tab';
  import { MODES, attemptsLine } from './web';

  type Result = components['schemas']['FetchResult'];
  type Mode = components['schemas']['ContentMode'];

  const VIEWS = [
    { value: 'text', label: 'Text' },
    { value: 'raw', label: 'Raw response' },
  ];

  let url = $state('');
  let mode = $state<Mode>('main');
  let keep = $state(false);
  let proxy = $state('');
  let locale = $state('');
  let view = $state('text');
  let busy = $state(false);
  let error = $state<ApiError | null>(null);
  let result = $state<Result | null>(null);

  async function run(cursor?: string) {
    busy = true;
    error = null;
    try {
      result = await unwrap(
        api.POST('/v1/web/fetch', {
          body: { url: url.trim(), mode, keep, cursor, proxy: proxy.trim() || undefined, locale: locale.trim() || undefined },
        }),
      );
    } catch (e) {
      error = asApiError(e);
      result = null;
    } finally {
      busy = false;
    }
  }

  const details = (r: Result) => [
    { label: 'Title', value: clip(r.title, MAX_CELL) || '—' },
    { label: 'Address', value: clip(r.final_url, MAX_CELL), mono: true, copy: true },
    { label: 'Status', value: r.status ?? '—' },
    { label: 'Browser', value: `${SOURCE_NAMES[r.engine]} ${r.build_version}` },
    { label: 'Proxy', value: r.proxy ? clip(r.proxy, MAX_CELL) : 'None' },
    { label: 'Captcha', value: r.captcha ? `${captchaType(r.captcha.captcha_type)}, solved by ${r.captcha.solved_by}` : 'None' },
    { label: 'Attempts', value: attemptsLine(r.attempts) },
    { label: 'Page size', value: `${bytes(r.total_bytes)}${r.content_type === 'pdf' ? ' (PDF)' : ''}` },
  ];
  const raw = (r: Result) => JSON.stringify({ ...r, text: clip(r.text, MAX_TEXT) }, null, 2);
</script>

<form class="form" onsubmit={(e) => (e.preventDefault(), void run())}>
  <div class="row">
    <Input label="Address" type="url" bind:value={url} required placeholder="https://example.com" />
    <Select label="Content" bind:value={mode} options={MODES} />
  </div>
  <Checkbox label="Keep the tab open afterwards" bind:checked={keep} hint="It stays in a running browser for you to look at." />
  <Disclosure summary="More options">
    <div class="row">
      <Input label="Proxy" bind:value={proxy} placeholder="Settings default" hint="A proxy or pool name, or a proxy URL." />
      <Input label="Locale" bind:value={locale} placeholder="Example: en-US" />
    </div>
  </Disclosure>
  <div><Button variant="primary" type="submit" loading={busy} disabled={url.trim() === ''}>Fetch</Button></div>
</form>

<div class="result" aria-live="polite">
  {#if error}
    <EmptyState tone="danger" title="The fetch failed" description={error.message} />
  {:else if result}
    <KeyValue items={details(result)} />
    {#if result.tab_id && result.instance_id}
      <div><Button size="sm" href="/browsers/{result.instance_id}?tab={result.tab_id}">Open the kept tab</Button></div>
    {/if}
    <SegmentedControl label="View" bind:value={view} options={VIEWS} />
    {#if view === 'raw'}
      <CodeBlock code={raw(result)} label="Raw response" maxHeight="480px" />
    {:else}
      <TextResult text={result.text} label="Page text" filename="page.txt" />
    {/if}
    {#if result.text_truncated || result.next_cursor}
      <div class="more">
        <span class="note">{result.next_cursor ? 'The page goes on.' : 'The text was cut at the size limit in Settings.'}</span>
        {#if result.next_cursor}<Button size="sm" loading={busy} onclick={() => run(result?.next_cursor ?? undefined)}>Next part</Button>{/if}
      </div>
    {/if}
  {/if}
</div>

<style>
  .form,
  .result {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .result {
    margin-top: var(--space-6);
  }

  .row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: var(--space-3);
  }

  .more {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
  }

  .note {
    color: var(--text-muted);
  }
</style>
