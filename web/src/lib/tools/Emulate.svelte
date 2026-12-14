<script lang="ts">
  import { api, unwrap, type ApiError } from '$lib/api/client';
  import type { components } from '$lib/api/schema';
  import Button from '$lib/ui/Button.svelte';
  import Input from '$lib/ui/Input.svelte';
  import Select from '$lib/ui/Select.svelte';
  import { toast } from '$lib/ui/toast.svelte';
  import { asApiError, tabPath, type Tab } from './tab';

  // A few of the daemon's device descriptors; any other name from them works too.
  const DEVICES = ['iPhone 15', 'iPhone 15 Pro Max', 'iPhone SE', 'Pixel 8', 'Pixel 9 Pro', 'Galaxy S24', 'iPad Mini', 'iPad Pro 11'];
  const SCHEMES = [
    { value: '', label: 'As it is' },
    { value: 'light', label: 'Light' },
    { value: 'dark', label: 'Dark' },
  ];
  const NETWORK = [
    { value: '', label: 'As it is' },
    { value: 'online', label: 'Online' },
    { value: 'offline', label: 'Offline' },
  ];
  const timezones = Intl.supportedValuesOf('timeZone');

  let { tab, readonly }: { tab: Tab; readonly: boolean } = $props();

  let device = $state('');
  let width = $state<number | null>(null);
  let height = $state<number | null>(null);
  let scheme = $state('');
  let timezone = $state('');
  let latitude = $state<number | null>(null);
  let longitude = $state<number | null>(null);
  let accuracy = $state<number | null>(null);
  let network = $state('');
  let busy = $state(false);
  let error = $state<ApiError | null>(null);

  const filled = (n: number | null): n is number => typeof n === 'number' && !Number.isNaN(n);
  const sizeHalf = $derived(filled(width) !== filled(height));
  const placeHalf = $derived(filled(latitude) !== filled(longitude));
  const body = $derived({
    ...(device.trim() && { device: device.trim() }),
    ...(filled(width) && filled(height) && { viewport: { width, height } }),
    ...(scheme && { color_scheme: scheme as components['schemas']['ColorScheme'] }),
    ...(timezone.trim() && { timezone: timezone.trim() }),
    ...(filled(latitude) && filled(longitude) && { geolocation: { latitude, longitude, ...(filled(accuracy) && { accuracy }) } }),
    ...(network && { offline: network === 'offline' }),
  });
  const empty = $derived(Object.keys(body).length === 0);

  async function apply(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = null;
    try {
      await unwrap(api.POST('/v1/tabs/{tab_id}/emulate', { params: tabPath(tab.id), body }));
      toast.success('Emulation applied');
    } catch (err) {
      error = asApiError(err);
    } finally {
      busy = false;
    }
  }
</script>

<form class="form" onsubmit={apply}>
  <p class="hint">Only the fields you fill change; the rest stay as they are until the tab closes.</p>

  <div>
    <Input label="Device" bind:value={device} list="tool-devices" placeholder="Example: iPhone 15" disabled={readonly} hint="Sets the screen, touch and user agent of that device." />
    <datalist id="tool-devices">{#each DEVICES as name (name)}<option value={name}></option>{/each}</datalist>
  </div>

  <div class="pair">
    <Input label="Viewport width" type="number" min={1} bind:value={width} disabled={readonly} error={sizeHalf ? 'Enter both width and height.' : null} />
    <Input label="Viewport height" type="number" min={1} bind:value={height} disabled={readonly} />
  </div>

  <div class="pair">
    <Select label="Color scheme" bind:value={scheme} options={SCHEMES} disabled={readonly} />
    <Select label="Network" bind:value={network} options={NETWORK} disabled={readonly} />
  </div>

  <div>
    <Input label="Timezone" bind:value={timezone} list="tool-timezones" placeholder="Example: Europe/Berlin" disabled={readonly} />
    <datalist id="tool-timezones">{#each timezones as zone (zone)}<option value={zone}></option>{/each}</datalist>
  </div>

  <div class="triple">
    <Input label="Latitude" type="number" step="any" min={-90} max={90} bind:value={latitude} disabled={readonly} error={placeHalf ? 'Enter both latitude and longitude.' : null} />
    <Input label="Longitude" type="number" step="any" min={-180} max={180} bind:value={longitude} disabled={readonly} />
    <Input label="Accuracy (m)" type="number" step="any" min={0} bind:value={accuracy} disabled={readonly} />
  </div>

  {#if error}<p class="field-error" role="alert">Couldn't apply the emulation: {error.message}</p>{/if}
  <div><Button variant="primary" type="submit" loading={busy} disabled={readonly || empty || sizeHalf || placeHalf}>Apply</Button></div>
</form>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .hint {
    color: var(--text-muted);
  }

  .pair,
  .triple {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
    gap: var(--space-3);
  }
</style>
