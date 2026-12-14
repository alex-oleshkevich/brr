<script lang="ts">
  import { ApiError } from '$lib/api/client';
  import { byNumber, byText, matchesText, sortRows } from '$lib/list.svelte';
  import { knownStates, type StateKind, type Tone } from '$lib/state';
  import AreaChart from '$lib/ui/AreaChart.svelte';
  import Badge from '$lib/ui/Badge.svelte';
  import BarChart from '$lib/ui/BarChart.svelte';
  import Button from '$lib/ui/Button.svelte';
  import Card from '$lib/ui/Card.svelte';
  import Checkbox from '$lib/ui/Checkbox.svelte';
  import CodeBlock from '$lib/ui/CodeBlock.svelte';
  import { confirm } from '$lib/ui/confirm.svelte';
  import DetailLayout from '$lib/ui/DetailLayout.svelte';
  import Dialog from '$lib/ui/Dialog.svelte';
  import EmptyState from '$lib/ui/EmptyState.svelte';
  import Field from '$lib/ui/Field.svelte';
  import FilterBar from '$lib/ui/FilterBar.svelte';
  import Icon, { iconNames } from '$lib/ui/Icon.svelte';
  import Input from '$lib/ui/Input.svelte';
  import KeyValue from '$lib/ui/KeyValue.svelte';
  import Menu from '$lib/ui/Menu.svelte';
  import OrderLabel from '$lib/ui/OrderLabel.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
  import Progress from '$lib/ui/Progress.svelte';
  import SaveBar from '$lib/ui/SaveBar.svelte';
  import SecretField from '$lib/ui/SecretField.svelte';
  import SegmentedControl from '$lib/ui/SegmentedControl.svelte';
  import Select from '$lib/ui/Select.svelte';
  import Sheet from '$lib/ui/Sheet.svelte';
  import Skeleton from '$lib/ui/Skeleton.svelte';
  import Stat from '$lib/ui/Stat.svelte';
  import StateBadge from '$lib/ui/StateBadge.svelte';
  import StatusDot from '$lib/ui/StatusDot.svelte';
  import Switch from '$lib/ui/Switch.svelte';
  import Table from '$lib/ui/Table.svelte';
  import Tabs from '$lib/ui/Tabs.svelte';
  import Textarea from '$lib/ui/Textarea.svelte';
  import { toast } from '$lib/ui/toast.svelte';

  const tones: Tone[] = ['neutral', 'accent', 'success', 'warning', 'danger'];
  const kinds: StateKind[] = ['instance', 'tab', 'build', 'login', 'proxy'];
  const variants = ['primary', 'secondary', 'ghost', 'danger'] as const;
  const barSeries = [
    { key: 'launches', label: 'Launches' },
    { key: 'captchas', label: 'Captchas' },
    { key: 'errors', label: 'Errors' },
  ];
  const barData = [
    { x: 'Mon', values: { launches: 12, captchas: 3, errors: 1 } },
    { x: 'Tue', values: { launches: 18, captchas: 6, errors: 0 } },
    { x: 'Wed', values: { launches: 9, captchas: 2, errors: 2 } },
    { x: 'Thu', values: { launches: 22, captchas: 9, errors: 1 } },
    { x: 'Fri', values: { launches: 15, captchas: 4, errors: 3 } },
  ];
  const spendSeries = [
    { key: 'captcha', label: 'Captcha' },
    { key: 'proxy', label: 'Proxy' },
    { key: 'storage', label: 'Storage' },
  ];
  const spendData = [
    { x: 'Mon', values: { captcha: 1.2, proxy: 0.8, storage: 0.1 } },
    { x: 'Tue', values: { captcha: 2.4, proxy: 0.6, storage: 0.1 } },
    { x: 'Wed', values: { captcha: 0.9, proxy: 1.1, storage: 0.3 } },
    { x: 'Thu', values: { captcha: 3.1, proxy: 0.9, storage: 0.2 } },
    { x: 'Fri', values: { captcha: 1.8, proxy: 1.4, storage: 0.4 } },
  ];
  const money = (n: number) => `$${n.toFixed(2)}`;
  const detailTabs = [
    { id: 'overview', label: 'Overview' },
    { id: 'history', label: 'History' },
  ];
  let detailTab = $state<string>();

  let dialogOpen = $state(false);
  let sheetOpen = $state(false);
  let sheetName = $state('');
  let secret = $state('');
  let saved = $state('work');
  let edited = $state('work');
  let pickedEngines = $state<string[]>(['chromium']);
  let name = $state('work');
  let notes = $state('');
  let engine = $state('chromium');
  let autostart = $state(true);
  let headless = $state(false);
  let density = $state('comfortable');
  let tableTab = $state('rows');
  let confirmResult = $state('');
  let menuPick = $state('chromium');

  type Row = { id: string; name: string; state: string; memory: number };
  const data: Row[] = [
    { id: '01J9Z3', name: 'work-profile', state: 'running', memory: 612 },
    { id: '01J9Z4', name: 'scraper-eu-west-with-a-very-long-profile-name', state: 'idle', memory: 188 },
    { id: '01J9Z5', name: 'checkout-tests', state: 'crashed', memory: 0 },
  ];
  const columns = [
    { key: 'name', label: 'Name', sortable: true },
    { key: 'state', label: 'State', width: '140px', sortable: true },
    { key: 'memory', label: 'Memory', width: '120px', align: 'right' as const, sortable: true, descFirst: true, priority: 2 as const },
    { key: 'actions', label: 'Actions', width: '48px', srOnly: true },
  ];
  const compares = { name: byText((r: Row) => r.name), state: byText((r: Row) => r.state), memory: byNumber((r: Row) => r.memory) };
  const typeScale = [
    { token: 'stat', use: 'Stat values, tabular' },
    { token: 'health', use: 'The Overview health sentence' },
    { token: 'xl', use: 'Page title' },
    { token: 'lg', use: 'Section, card and dialog title' },
    { token: 'read', use: 'Long reading text' },
    { token: 'base', use: 'Body, forms, buttons (14 px)' },
    { token: 'sm', use: 'Table cells, values, navigation' },
    { token: 'xs', use: 'Pills, table head, meta (12 px)' },
  ];
  let sort = $state('name');
  let filter = $state('');
  const failure = new ApiError(500, 'Internal', 'The daemon returned an unexpected response.', {});

  const sortedRows = $derived(sortRows(data.filter((r) => matchesText(filter, r.name, r.state)), sort, compares));
  const tableRows = $derived(tableTab === 'rows' ? sortedRows : tableTab === 'empty' ? [] : undefined);
  const tabItems = [
    { id: 'rows', label: 'Rows', count: data.length },
    { id: 'loading', label: 'Loading' },
    { id: 'empty', label: 'Empty' },
    { id: 'error', label: 'Error' },
  ];

  const menuItems = $derived([
    { label: 'Chromium', checked: menuPick === 'chromium', onselect: () => (menuPick = 'chromium') },
    { label: 'Camoufox', checked: menuPick === 'camoufox', onselect: () => (menuPick = 'camoufox') },
    'separator' as const,
    { label: 'Duplicate', onselect: () => toast.success('Duplicated') },
    { label: 'Delete', disabled: true, hint: 'The profile is in use', onselect: () => {} },
    { label: 'Remove', tone: 'danger' as const, onselect: () => toast.success('Removed') },
  ]);

  const rowMenu = [
    { label: 'Open', onselect: () => {} },
    { label: 'Delete', tone: 'danger' as const, onselect: () => {} },
  ];

  const json = JSON.stringify(
    {
      id: '01J9Z3K2M4N5P6Q7R8S9T0V1W2',
      engine: 'chromium',
      args: ['--headless=new', '--disable-gpu', '--window-size=1280,800'],
      limits: { memory_mb: 1024, cpu_shares: 512, tabs: 8 },
      labels: { owner: 'ci', purpose: 'checkout regression run against the staging environment' },
      history: Array.from({ length: 12 }, (_, i) => ({ seq: 1000 + i, kind: 'instance.state_changed', to: 'running' })),
    },
    null,
    2,
  );

  const options = [
    { value: 'chromium', label: 'Chromium' },
    { group: 'Other engines', options: [{ value: 'camoufox', label: 'Camoufox' }, { value: 'edge', label: 'Edge', disabled: true }] },
  ];

  async function askConfirm(tone: 'primary' | 'danger') {
    const ok = await confirm(
      tone === 'danger'
        ? { title: 'Delete profile work?', description: 'Its cookies and storage are removed. This cannot be undone.', confirmLabel: 'Delete profile', tone }
        : { title: 'Start 3 instances?', description: 'They use about 1.8 GB of memory.', confirmLabel: 'Start', tone },
    );
    confirmResult = ok ? 'Confirmed' : 'Cancelled';
  }

  async function askTyped() {
    const ok = await confirm({
      title: 'Delete the login for github.com?',
      description: 'The stored password is gone for good.',
      confirmLabel: 'Delete login',
      tone: 'danger',
      typeToConfirm: 'delete',
    });
    confirmResult = ok ? 'Confirmed' : 'Cancelled';
  }

  function openSheet() {
    sheetName = 'proxy.example.com';
    sheetOpen = true;
  }
</script>

<PageHeader
  title="Design system"
  description="Every component in every state. Visible in development only."
  breadcrumb={[{ label: 'System', href: '/design' }]}
>
  {#snippet actions()}
    <Button icon="refresh">Refresh</Button>
    <Button variant="primary" icon="plus">New profile</Button>
  {/snippet}
</PageHeader>

<div class="stack">
  <Card title="Type" description="One family, a 14 px body and a 12 px floor. Mono for ids, paths and code.">
    <div class="stack-sm">
      {#each typeScale as step (step.token)}
        <div class="type-row">
          <span class="type-token">--text-{step.token}</span>
          <span style:font-size="var(--text-{step.token}-size)" style:line-height="var(--text-{step.token}-line)" style:font-weight={['stat', 'xl', 'lg'].includes(step.token) ? 600 : step.token === 'health' ? 500 : 400}>{step.use}</span>
        </div>
      {/each}
      <div class="type-row">
        <span class="type-token">--font-mono</span>
        <code>01J9Z3K2M4N5P6Q7R8S9T0V1W2 · ~/.local/share/brr</code>
      </div>
    </div>
  </Card>

  <Card title="Status colors" description="Counts and inventories stay neutral. Green only says a thing is healthy, amber that it nears a limit, red that it failed.">
    <div class="stack-sm">
      <div class="grid">
        <Stat label="Browsers running" value="3 / 10" />
        <Stat label="Proxies in use" value={null} />
        <Stat label="Open tabs" value="46" sub="of 50 allowed" tone="warning" />
        <Stat label="Failed launches" value="2" sub="last hour" tone="danger" />
      </div>
      <div class="row">
        {#each tones as tone}<StatusDot {tone} label={tone} />{/each}
      </div>
    </div>
  </Card>

  <Card title="Icons" description="Lucide, 1.75 px stroke, 16 px in controls and navigation, 14 px in table cells. No icons on headings or empty states.">
    <ul class="icons">
      {#each iconNames as icon (icon)}
        <li><Icon name={icon} /><span>{icon}</span></li>
      {/each}
    </ul>
  </Card>

  <Card title="Buttons" description="Primary is used once per view. Danger only inside confirm dialogs.">
    <div class="stack-sm">
      {#each ['md', 'sm'] as const as size}
        {#each variants as variant}
          <div class="row">
            <Button {variant} {size} icon="plus">Normal</Button>
            <Button {variant} {size} disabled>Disabled</Button>
            <Button {variant} {size} loading>Loading</Button>
            <Button {variant} {size} iconOnly icon="more" aria-label="More {variant} {size}" />
            <Button {variant} {size} href="/design">Link</Button>
          </div>
        {/each}
      {/each}
    </div>
  </Card>

  <Card title="Fields">
    <div class="grid">
      <Input label="Name" bind:value={name} />
      <Input label="Proxy url" placeholder="http://127.0.0.1:8080" hint="Leave empty to connect directly." />
      <Input label="Port" type="number" value="9898" error="Port 9898 is already in use." />
      <Input label="Region" value="eu-west" disabled />
      <Input label="Password" type="password" value="hunter2" />
      <Select label="Engine" bind:value={engine} {options} hint="Chosen when the instance starts." />
      <Textarea label="Notes" bind:value={notes} placeholder="Anything worth remembering" />
      <div class="stack-sm">
        <Checkbox label="Restore tabs" bind:checked={autostart} hint="Reopen the last session." />
        <Checkbox label="Disabled option" disabled />
        <Switch label="Autostart" bind:checked={autostart} hint="Start with the daemon." />
        <Switch label="Headless" bind:checked={headless} />
        <Switch label="Locked" checked disabled />
      </div>
      <SecretField label="API key, new item" bind:value={secret} />
      <SecretField label="API key, stored" bind:value={secret} stored={{ set: true, hint: '…4f2a' }} hint="Replace shows an empty input; the stored key is never sent back." />
      <SecretField label="Password, not set" bind:value={secret} stored={{ set: false }} />
      <Field label="Engines" hint="A group of controls under one label.">
        <div class="stack-xs">
          <Checkbox label="Chromium" bind:checked={() => pickedEngines.includes('chromium'), (on) => (pickedEngines = on ? [...pickedEngines, 'chromium'] : pickedEngines.filter((e) => e !== 'chromium'))} />
          <Checkbox label="Camoufox" bind:checked={() => pickedEngines.includes('camoufox'), (on) => (pickedEngines = on ? [...pickedEngines, 'camoufox'] : pickedEngines.filter((e) => e !== 'camoufox'))} />
        </div>
      </Field>
      <SegmentedControl
        label="Density"
        bind:value={density}
        options={[
          { value: 'comfortable', label: 'Comfortable', hint: 'Roomy rows for everyday use.' },
          { value: 'compact', label: 'Compact', hint: 'More rows per screen.' },
          { value: 'dense', label: 'Dense' },
        ]}
      />
    </div>
  </Card>

  <section class="stack-sm" aria-labelledby="table-title">
    <h2 id="table-title">Table</h2>
    <Tabs items={tabItems} bind:value={tableTab} label="Table state" idPrefix="table" />
    <div role="tabpanel" id="table-panel-{tableTab}" aria-labelledby="table-tab-{tableTab}">
      <FilterBar label="Filter rows" placeholder="Filter by name or state" bind:query={filter} filtered={filter !== ''} onclear={() => (filter = '')} shown={sortedRows.length} total={data.length} noun="profile">
        <Select label="Engine" hideLabel value="" options={[{ value: '', label: 'Any engine' }, { value: 'chromium', label: 'Chromium' }]} />
      </FilterBar>
      <Table
        caption="Profiles"
        {columns}
        bind:sort
        rows={tableRows}
        key={(row: Row) => row.id}
        loading={tableTab === 'loading'}
        error={tableTab === 'error' ? failure : null}
        onretry={() => (tableTab = 'rows')}
        empty={{ title: 'No profiles yet', description: 'Profiles keep cookies and storage between runs.' }}
      >
        {#snippet row(item: Row)}
          <td class="truncate" title={item.name}><a href="/design">{item.name}</a></td>
          <td><StateBadge kind="instance" state={item.state} /></td>
          <td class="num right">{item.memory} MB</td>
          <td><Menu label="Actions for {item.name}" items={rowMenu} /></td>
        {/snippet}
      </Table>
    </div>
  </section>

  <section class="stack-sm" aria-labelledby="narrow-table-title">
    <h2 id="narrow-table-title">Table, narrow</h2>
    <p class="note">Below 640 px of table width each row stacks into a card, the header turns into sort buttons and lower-priority columns give way first.</p>
    <div class="narrow">
      <Table caption="Profiles, narrow" {columns} bind:sort rows={sortedRows} key={(row: Row) => row.id} loading={false} error={null} onretry={() => {}} empty={{ title: 'No profiles' }}>
        {#snippet row(item: Row)}
          <td class="truncate" title={item.name}><a href="/design">{item.name}</a></td>
          <td><StateBadge kind="instance" state={item.state} /></td>
          <td class="num right">{item.memory} MB</td>
          <td><Menu label="Actions for {item.name}, narrow" items={rowMenu} /></td>
        {/snippet}
      </Table>
    </div>
    <div class="row">
      <OrderLabel />
      <OrderLabel order="asc" ontoggle={() => {}} />
    </div>
  </section>

  <Card title="Badges">
    <div class="stack-sm">
      <div class="row">
        {#each tones as tone}<Badge {tone}>{tone}</Badge>{/each}
        {#each tones as tone}<Badge {tone} dot>{tone}</Badge>{/each}
      </div>
      {#each kinds as kind}
        <div class="row">
          <span class="kind">{kind}</span>
          {#each knownStates(kind) as state}<StateBadge {kind} {state} />{/each}
        </div>
      {/each}
    </div>
  </Card>

  <Card title="Overlays" description="Dialog, confirmation, toasts and menu.">
    <div class="row">
      <Button onclick={() => (dialogOpen = true)}>Open dialog</Button>
      <Button onclick={() => askConfirm('primary')}>Confirm</Button>
      <Button onclick={() => askConfirm('danger')}>Confirm danger</Button>
      <Button onclick={askTyped}>Type to confirm</Button>
      <Button onclick={openSheet}>Open sheet</Button>
      <Button onclick={() => toast.show({ tone: 'neutral', title: 'Profile saved', description: 'Changes apply on the next start.' })}>Neutral toast</Button>
      <Button onclick={() => toast.success('Copied')}>Success toast</Button>
      <Button onclick={() => toast.show({ tone: 'warning', title: 'Memory is low', description: 'New instances will queue.' })}>Warning toast</Button>
      <Button onclick={() => toast.error('Could not start', 'Port 9898 is already in use.')}>Error toast</Button>
      <Button onclick={() => toast.show({ tone: 'neutral', title: 'Instance stopped', action: { label: 'Undo', onclick: () => toast.success('Restored') } })}>Toast with action</Button>
      <Menu label="Engine" items={menuItems} align="start" />
      {#if confirmResult}<span class="result">{confirmResult}</span>{/if}
    </div>
  </Card>

  <Card title="Save bar" description="Edit in place: the bar appears only while the form differs from what is saved. Ctrl+S or ⌘S saves.">
    <Input label="Profile name" bind:value={edited} />
    <SaveBar dirty={edited !== saved} onsave={() => ((saved = edited), toast.success('Profile saved'))} ondiscard={() => (edited = saved)} />
  </Card>

  <div class="grid">
    <Card title="Empty states">
      <EmptyState title="No instances" description="Start one from a profile to see it here." />
    </Card>
    <Card title="Danger">
      <EmptyState tone="danger" title="Couldn't load instances" description="The daemon returned an unexpected response.">
        {#snippet action()}<Button>Retry</Button>{/snippet}
      </EmptyState>
    </Card>
  </div>

  <div class="grid">
    <Card title="Skeleton and status">
      <div class="stack-sm">
        <Skeleton width="60%" />
        <Skeleton width="80%" />
        <Skeleton height="64px" radius="var(--radius-lg)" />
        <div class="row">
          {#each tones as tone}<StatusDot {tone} label={tone} pulse={tone === 'success'} />{/each}
        </div>
      </div>
    </Card>
    <Card title="Progress">
      <div class="stack-sm">
        {#each ['accent', 'success', 'warning', 'danger'] as const as tone}
          <Progress value={40} label="{tone} progress" {tone} />
        {/each}
        <Progress value={null} label="Indeterminate progress" size="md" />
      </div>
    </Card>
  </div>

  <div class="grid">
    <Card title="Key value">
      <KeyValue
        items={[
          { label: 'Name', value: 'work-profile' },
          { label: 'Id', value: '01J9Z3K2M4N5P6Q7R8S9T0V1W2', mono: true, copy: true },
          { label: 'Engine', value: 'Chromium 131', href: '/design' },
          { label: 'Proxy', value: null },
        ]}
      />
    </Card>
    <Card title="Code block">
      <CodeBlock code={json} label="Profile JSON" />
    </Card>
  </div>

  <Card title="Stats" description="No card, no icon. Neutral until a threshold; the whole stat is a link when href is set.">
    <div class="grid">
      <Stat label="Running browsers" value="3" sub="of 12 profiles" />
      <Stat label="Captchas solved" value="128" sub="Today" />
      <Stat label="Failed launches" value="4" sub="Last hour" tone="warning" />
      <Stat label="Daemon errors" value="1" sub="Since restart" tone="danger" href="/design" />
      <Stat label="Loading" value={null} loading />
    </div>
  </Card>

  <div class="grid">
    <Card title="Bar chart" description="Stacked per period. Hover a segment for its value.">
      <BarChart label="Launches, captchas and errors per day" series={barSeries} data={barData} />
    </Card>
    <Card title="Area chart" description="Stacked over time, formatted as currency.">
      <AreaChart label="Spend per day" series={spendSeries} data={spendData} format={money} />
    </Card>
  </div>

  <div class="grid">
    <Card title="Empty bar chart">
      <BarChart label="No launches" series={barSeries} data={[]} />
    </Card>
    <Card title="Empty area chart">
      <AreaChart label="No spend" series={spendSeries} data={[]} format={money} />
    </Card>
  </div>

  <DetailLayout
    title="work-profile"
    description="Chromium 131 · launched 2 min ago"
    back={{ href: '/design', label: 'Profiles' }}
    tabs={detailTabs}
    bind:tab={detailTab}
  >
    {#snippet actions()}
      <Button size="sm" icon="refresh">Restart</Button>
      <Button size="sm" variant="primary">Launch</Button>
    {/snippet}
    {#snippet side()}
      <Card title="Details">
        <KeyValue items={[{ label: 'Id', value: '01J9Z3K2M4N5P6Q7R8S9T0V1W2', mono: true }]} />
      </Card>
    {/snippet}
    <p>Showing the {detailTab} tab.</p>
  </DetailLayout>
</div>

<Sheet
  bind:open={sheetOpen}
  title="Edit proxy"
  dirty={sheetName !== 'proxy.example.com'}
  submit={{ label: 'Save proxy', form: 'design-sheet' }}
  remove={{ label: 'Delete proxy', onclick: () => ((sheetOpen = false), toast.success('Proxy deleted')) }}
>
  <form id="design-sheet" class="stack-sm" onsubmit={(e) => (e.preventDefault(), (sheetOpen = false), toast.success('Proxy saved'))}>
    <Input label="Host" bind:value={sheetName} />
    <SecretField label="Password (optional)" bind:value={secret} stored={{ set: true, hint: '…a9' }} />
  </form>
</Sheet>

<Dialog bind:open={dialogOpen} title="Rename profile" description="The name is shown across the dashboard.">
  <Input label="Name" bind:value={name} />
  {#snippet footer()}
    <Button onclick={() => (dialogOpen = false)}>Cancel</Button>
    <Button variant="primary" onclick={() => (dialogOpen = false)}>Save</Button>
  {/snippet}
</Dialog>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
  }

  .stack-sm {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .stack-xs {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: var(--space-4);
  }

  h2 {
    font-size: var(--text-lg-size);
    line-height: var(--text-lg-line);
  }

  .type-row {
    display: grid;
    grid-template-columns: 140px minmax(0, 1fr);
    align-items: baseline;
    gap: var(--space-4);
  }

  .type-token {
    color: var(--text-muted);
    font: var(--text-sm-size) / var(--text-sm-line) var(--font-mono);
  }

  .icons {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: var(--space-1) var(--space-3);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .icons li {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    height: 32px;
    color: var(--text-muted);
    font-size: var(--text-sm-size);
  }

  .icons :global(.icon) {
    color: var(--text);
  }

  .narrow {
    max-width: 380px;
  }

  .note {
    color: var(--text-muted);
  }

  .kind {
    width: 72px;
    color: var(--text-muted);
  }

  .result {
    color: var(--text-muted);
  }
</style>
