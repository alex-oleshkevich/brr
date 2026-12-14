<script lang="ts">
  import { api, unwrap, type ApiError } from '$lib/api/client';
  import { settingsHref } from '$lib/settings/sections';
  import Button from '$lib/ui/Button.svelte';
  import Checkbox from '$lib/ui/Checkbox.svelte';
  import Disclosure from '$lib/ui/Disclosure.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import Input from '$lib/ui/Input.svelte';
  import SegmentedControl from '$lib/ui/SegmentedControl.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Textarea from '$lib/ui/Textarea.svelte';
  import Delivery from '$lib/tools/Delivery.svelte';
  import TextResult from '$lib/tools/TextResult.svelte';
  import { asApiError, type Delivery as Delivered } from '$lib/tools/tab';

  type Kind = 'screenshot' | 'pdf' | 'mhtml' | 'markdown' | 'content' | 'links';
  type Result = { type: 'file'; delivery: Delivered; label: string; filename: string } | { type: 'text'; text: string; label: string; filename: string; mime: string };

  const KINDS: { value: Kind; label: string; filename: string; text: boolean }[] = [
    { value: 'screenshot', label: 'Screenshot', filename: 'screenshot', text: false },
    { value: 'pdf', label: 'PDF', filename: 'page.pdf', text: false },
    { value: 'mhtml', label: 'MHTML archive', filename: 'page.mhtml', text: false },
    { value: 'markdown', label: 'Markdown', filename: 'page.md', text: true },
    { value: 'content', label: 'Rendered HTML', filename: 'page.html', text: true },
    { value: 'links', label: 'Links', filename: 'links.json', text: true },
  ];
  const SOURCES = [
    { value: 'url', label: 'Address' },
    { value: 'html', label: 'HTML' },
  ];
  const FORMATS = [
    { value: 'png', label: 'PNG' },
    { value: 'jpeg', label: 'JPEG' },
    { value: 'webp', label: 'WebP' },
  ];

  let kind = $state<Kind>('screenshot');
  let source = $state('url');
  let url = $state('');
  let html = $state('');
  let fullPage = $state(false);
  let format = $state<'png' | 'jpeg' | 'webp'>('png');
  let landscape = $state(false);
  let device = $state('');
  let waitFor = $state('');
  let proxy = $state('');
  let busy = $state(false);
  let error = $state<ApiError | null>(null);
  let result = $state<Result | null>(null);

  const spec = $derived(KINDS.find((k) => k.value === kind) ?? KINDS[0]);
  const ready = $derived(source === 'url' ? url.trim() !== '' : html.trim() !== '');

  const decode = (base64: string) => new TextDecoder().decode(Uint8Array.from(atob(base64), (c) => c.charCodeAt(0)));

  async function run(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = null;
    result = null;
    const job = spec;
    const body = {
      ...(source === 'url' ? { url: url.trim() } : { html }),
      return: job.text ? ('inline' as const) : ('url' as const),
      ...(kind === 'screenshot' && { full_page: fullPage, format }),
      ...(kind === 'pdf' && { landscape }),
      device: device.trim() || undefined,
      wait_for: waitFor.trim() || undefined,
      proxy: proxy.trim() || undefined,
    };
    const paths = {
      screenshot: '/v1/oneshot/screenshot',
      pdf: '/v1/oneshot/pdf',
      mhtml: '/v1/oneshot/mhtml',
      markdown: '/v1/oneshot/markdown',
      content: '/v1/oneshot/content',
      links: '/v1/oneshot/links',
    } as const;

    try {
      const delivery = await unwrap(api.POST(paths[kind], { body }));
      if (!job.text) {
        result = { type: 'file', delivery, label: job.label, filename: kind === 'screenshot' ? `screenshot.${format}` : job.filename };
      } else {
        const text = delivery.inline_base64 ? decode(delivery.inline_base64) : '';
        result = { type: 'text', text: kind === 'links' ? JSON.stringify(JSON.parse(text), null, 2) : text, label: job.label, filename: job.filename, mime: delivery.mime };
      }
    } catch (err) {
      error = asApiError(err);
    } finally {
      busy = false;
    }
  }
</script>

<form class="form" onsubmit={run}>
  <p class="hint">Runs in a throwaway context of the one-off profile set in <a href={settingsHref('web')}>Settings → Web tools</a>.</p>
  <div class="row">
    <Select label="Job" bind:value={kind} options={KINDS.map(({ value, label }) => ({ value, label }))} />
    {#if kind === 'screenshot'}<Select label="Format" bind:value={format} options={FORMATS} />{/if}
  </div>
  <SegmentedControl label="Page from" bind:value={source} options={SOURCES} />
  {#if source === 'url'}
    <Input label="Address" type="url" bind:value={url} required placeholder="https://example.com" />
  {:else}
    <Textarea label="HTML" bind:value={html} rows={6} placeholder={'<h1>Hello</h1>'} hint="Rendered as a page in the browser, not here." />
  {/if}
  {#if kind === 'screenshot'}<Checkbox label="Whole page, not only the first screen" bind:checked={fullPage} />{/if}
  {#if kind === 'pdf'}<Checkbox label="Landscape" bind:checked={landscape} />{/if}
  <Disclosure summary="More options">
    <div class="row">
      <Input label="Device" bind:value={device} placeholder="Example: iPhone 15" />
      <Input label="Wait for selector" bind:value={waitFor} placeholder="Example: main article" />
      <Input label="Proxy" bind:value={proxy} placeholder="None" hint="A proxy URL." />
    </div>
  </Disclosure>
  <div><Button variant="primary" type="submit" loading={busy} disabled={!ready}>Run</Button></div>
</form>

<div class="result" aria-live="polite">
  {#if error}
    <EmptyState tone="danger" title="The job failed" description={error.message} />
  {:else if result?.type === 'file'}
    <Delivery delivery={result.delivery} label={result.label} filename={result.filename} filesHref="/files" />
  {:else if result?.type === 'text'}
    <TextResult text={result.text} label={result.label} filename={result.filename} mime={result.mime} />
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

  .hint {
    color: var(--text-muted);
  }

  /* A link inside running text can't rely on colour alone. */
  .hint a {
    text-decoration: underline;
  }

  .row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: var(--space-3);
  }
</style>
