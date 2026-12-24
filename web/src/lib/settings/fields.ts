import type { components } from '$lib/api/schema';
import { auth } from '$lib/auth.svelte';
import type { SettingsSectionId } from './sections';

type FetchProxy = components['schemas']['FetchProxy'];

export type Kind = 'text' | 'url' | 'number' | 'duration' | 'time' | 'toggle' | 'select' | 'choice' | 'list' | 'secret' | 'info' | 'link' | 'custom' | 'external';
export type Option = { value: string; label: string; hint?: string };
export type Values = Record<string, unknown>;

// `external` fields are edited by a block's own component and only listed here for search;
// `info` and `link` are shown, never saved.
export type FieldDef = {
  key: string;
  label: string;
  kind: Kind;
  hint?: string;
  min?: number;
  max?: number;
  step?: number;
  unit?: 's' | 'min';
  options?: Option[];
  placeholder?: string;
  optional?: boolean;
  confirm?: boolean;
  href?: string;
  value?: () => string;
  parse?: (raw: unknown) => unknown;
  serialize?: (value: unknown) => unknown;
  check?: (value: unknown, values: Values) => string | null;
  warn?: (values: Values) => string | null;
};

export type Block = { title?: string; description?: string; advanced?: boolean; component?: 'backend' | 'captcha-provider'; fields: FieldDef[] };
export type SectionDef = { note?: { text: string; links: { href: string; label: string }[] }; blocks: Block[] };
export type TagRow = { tag: string; max: number | null };
export type ProxyChoice = { mode: 'auto' | 'off' | 'chosen'; choice: string };

const WAIT_MAX_S = 86_400;
const TIMEOUT_MAX_S = 3_600;
const BUFFER_MAX = 100_000;
const EXTENSION_ID = /^[a-p]{32}$/;
const DOCKER_NOTE = "Needs the Docker socket: anyone who controls brr then controls this machine, so keep brr behind an operator key. A visible display isn't available in a container.";

export const isHttpUrl = (text: string) => {
  try {
    return ['http:', 'https:'].includes(new URL(text).protocol);
  } catch {
    return false;
  }
};

function exposedBind(values: Values): string | null {
  const match = String(values['server.bind'] ?? '').trim().toLowerCase().match(/^(?:\[([^\]]+)\]|([^:]+)):\d{1,5}$/);
  if (!match) return null;
  const host = match[1] ?? match[2];
  if (host === 'localhost' || host === '::1' || host.startsWith('127.')) return null;
  return auth.enabled ? null : 'Anyone who can reach this address can control brr unless an operator key is set (ADR 0007).';
}

function engineOverLimit(values: Values): string | null {
  const limit = values['limits.max_instances'] as number | null;
  if (limit === null) return null;
  const over = [
    ['Chromium', values['limits.max_instances_per_engine.chromium']],
    ['Camoufox', values['limits.max_instances_per_engine.camoufox']],
  ].filter(([, n]) => typeof n === 'number' && n > limit);
  if (!over.length) return null;
  return `${over.map(([name]) => name).join(' and ')} ${over.length > 1 ? 'limits are' : 'limit is'} above the overall limit of ${limit}, so the overall limit applies first.`;
}

function tagRowsError(value: unknown): string | null {
  const seen = new Set<string>();
  for (const [i, row] of (value as TagRow[]).entries()) {
    const tag = row.tag.trim();
    if (!tag) return `Row ${i + 1}: enter a tag.`;
    if (seen.has(tag)) return `Row ${i + 1}: ${tag} is already listed.`;
    if (row.max === null || !Number.isInteger(row.max) || row.max < 0) return `Row ${i + 1}: enter a whole number, 0 or more.`;
    seen.add(tag);
  }
  return null;
}

function proxyOf(value: unknown): ProxyChoice {
  const proxy = value as FetchProxy;
  if (proxy === 'auto' || proxy === 'off') return { mode: proxy, choice: '' };
  return 'proxy_id' in proxy ? { mode: 'chosen', choice: `proxy:${proxy.proxy_id}` } : { mode: 'chosen', choice: `pool:${proxy.pool_id}` };
}

function proxyValue(value: unknown): FetchProxy {
  const { mode, choice } = value as ProxyChoice;
  if (mode !== 'chosen') return mode;
  const [kind, id] = [choice.slice(0, choice.indexOf(':')), choice.slice(choice.indexOf(':') + 1)];
  return kind === 'pool' ? { pool_id: id } : { proxy_id: id };
}

export const SECTION_FIELDS: Record<SettingsSectionId, SectionDef> = {
  general: {
    note: { text: 'The version, setup checks and logs are on the Health page.', links: [{ href: '/health', label: 'Open Health' }] },
    blocks: [
      {
        title: 'Appearance',
        fields: [
          {
            key: 'ui.theme',
            label: 'Theme',
            kind: 'choice',
            options: [
              { value: 'system', label: 'System', hint: 'Follows the light or dark setting of this device.' },
              { value: 'light', label: 'Light' },
              { value: 'dark', label: 'Dark' },
            ],
          },
        ],
      },
      {
        title: 'Server & access',
        description: 'How agents and browsers reach this daemon.',
        fields: [
          { key: 'server.bind', label: 'Listen address', kind: 'text', hint: 'Where brr accepts connections, as host:port.', check: (v) => (/^.+:\d{1,5}$/.test(String(v).trim()) ? null : 'Enter host:port, for example 127.0.0.1:9898.'), warn: exposedBind },
          { key: 'server.socket', label: 'Unix socket', kind: 'text', optional: true, hint: 'Optional path of a Unix socket to listen on.', check: (v) => (!v || String(v).trim().startsWith('/') ? null : 'Enter an absolute path, for example /run/user/1000/brr/brr.sock.') },
          { key: 'server.public_url', label: 'Public URL', kind: 'url', optional: true, hint: 'The address other machines use, such as https://brr.example.com. Needs an operator key.' },
          { key: 'server.extension_id', label: 'Companion extension ID', kind: 'text', optional: true, hint: 'The only extension allowed to connect over the network.', check: (v) => (!v || EXTENSION_ID.test(String(v).trim()) ? null : 'Enter the 32-letter ID Chrome shows for the extension.') },
          { key: 'vault.key_source', label: 'Vault key source', kind: 'info', hint: 'Fixed when the vault was created.' },
          { key: 'access.operator_key', label: 'Operator key', kind: 'info', value: () => (auth.enabled ? 'Set' : 'Not set'), hint: 'Read from operator.key in the config folder at start. Connect explains how agents use it.' },
          { key: 'access.oauth', label: 'OAuth sign-in', kind: 'info', value: () => (auth.oauth ? 'On' : 'Off') },
        ],
      },
    ],
  },

  capacity: {
    note: { text: 'Launches waiting for room are listed on Browsers.', links: [{ href: '/browsers?view=waiting', label: 'Open the queue' }] },
    blocks: [
      {
        fields: [
          {
            key: 'limits.mode',
            label: 'Mode',
            kind: 'choice',
            options: [
              { value: 'static', label: 'Fixed limits', hint: 'Run up to the maximums below.' },
              { value: 'adaptive', label: 'Based on free memory', hint: 'Start browsers while memory and CPU allow it. The maximums below still apply. Tune the thresholds under Memory & CPU.' },
            ],
          },
        ],
      },
      {
        title: 'Maximums',
        fields: [
          { key: 'limits.max_instances', label: 'Browsers running at once', kind: 'number', min: 1, hint: 'Further launches wait or are refused, see below.' },
          { key: 'limits.max_instances_per_engine.chromium', label: 'Chromium browsers at once', kind: 'number', min: 1, hint: 'Limit for Chrome-based browsers.', warn: engineOverLimit },
          { key: 'limits.max_instances_per_engine.camoufox', label: 'Camoufox browsers at once', kind: 'number', min: 1, hint: 'Limit for Firefox-based (Camoufox) browsers.' },
          { key: 'limits.max_tabs_per_instance', label: 'Tabs per browser', kind: 'number', min: 1, hint: 'The most tabs one browser can have open.' },
          { key: 'limits.max_tabs_total', label: 'Tabs across all browsers', kind: 'number', min: 0, hint: 'The most tabs open at once, counting every browser.' },
          {
            key: 'limits.max_instances_per_tag',
            label: 'Limits by profile tag',
            kind: 'custom',
            hint: 'At most this many browsers of Profiles with the tag run at once.',
            parse: (raw) => Object.entries((raw ?? {}) as Record<string, number>).map(([tag, max]) => ({ tag, max })),
            serialize: (rows) => Object.fromEntries((rows as TagRow[]).map((row) => [row.tag.trim(), row.max])),
            check: tagRowsError,
          },
        ],
      },
      {
        title: 'When capacity is full',
        fields: [
          {
            key: 'admission.default',
            label: 'What happens to a launch',
            kind: 'select',
            options: [
              { value: 'queue', label: 'Wait to start' },
              { value: 'reject', label: 'Refuse the launch' },
              { value: 'evict', label: 'Make room (stop the least recently used idle browser)' },
            ],
          },
          { key: 'admission.queue_timeout_s', label: 'Give up waiting after (s)', kind: 'duration', unit: 's', min: 0, max: WAIT_MAX_S, hint: 'How long a launch waits for a free slot.' },
          { key: 'admission.priority', label: 'Default launch priority', kind: 'number', min: 0, max: 255, hint: 'Higher numbers start first when launches are waiting.' },
        ],
      },
      {
        title: 'Exclusive leases',
        advanced: true,
        fields: [{ key: 'lease.exclusive_wait_s', label: 'Wait for an exclusive lease (s)', kind: 'duration', unit: 's', min: 0, max: WAIT_MAX_S, hint: 'How long an agent waits for others to release a browser it asks to use alone.' }],
      },
    ],
  },

  resources: {
    blocks: [
      {
        title: 'Thresholds',
        description: 'Used when capacity is set to start browsers based on free memory.',
        fields: [
          { key: 'adaptive.min_free_ram_mb', label: 'Keep this much memory free (MB)', kind: 'number', min: 0, max: 1_048_576, hint: 'Stops starting browsers when free memory would drop below this.' },
          { key: 'adaptive.max_load_per_core', label: 'Stop starting browsers above this CPU load', kind: 'number', step: 0.05, hint: '1 means every core is fully busy.', check: (v) => ((v as number) > 0 && (v as number) <= 4 ? null : 'Enter a number above 0 and up to 4.') },
          { key: 'adaptive.pressure_check_s', label: 'Re-check memory and CPU every (s)', kind: 'duration', unit: 's', min: 1, hint: 'How often the free memory and CPU load are measured.' },
        ],
      },
      {
        title: 'Memory set aside per browser',
        description: 'Estimates used when deciding if another browser fits.',
        fields: [
          { key: 'adaptive.reserve_mb.chromium_headless', label: 'Memory set aside per headless Chromium (MB)', kind: 'number', min: 0 },
          { key: 'adaptive.reserve_mb.chromium_display', label: 'Memory set aside per Chromium with a window (MB)', kind: 'number', min: 0 },
          { key: 'adaptive.reserve_mb.camoufox', label: 'Memory set aside per Camoufox (MB)', kind: 'number', min: 0 },
        ],
      },
    ],
  },

  lifecycle: {
    blocks: [
      {
        title: 'Idle browsers',
        fields: [
          { key: 'idle.tab_min', label: 'Close an idle tab after (min)', kind: 'duration', unit: 'min', min: 1, hint: 'A tab nobody has used for this long is closed.' },
          { key: 'idle.instance_min', label: 'Close an idle browser after (min)', kind: 'duration', unit: 'min', min: 1, hint: 'A browser with no activity for this long is stopped.' },
          { key: 'idle.grace_s', label: 'Warning period before closing an idle browser (s)', kind: 'duration', unit: 's', min: 0, hint: 'Agents get this long to react before the browser closes.' },
        ],
      },
      {
        title: 'Crashes',
        fields: [{ key: 'instance.auto_restart', label: 'Restart a browser that crashes', kind: 'toggle', hint: 'Tries again a few times with a growing delay.' }],
      },
      {
        title: 'Timeouts',
        advanced: true,
        fields: [
          { key: 'instance.start_timeout_s', label: 'Wait for a browser to start (s)', kind: 'duration', unit: 's', min: 1, max: TIMEOUT_MAX_S, hint: 'A browser that is not ready by then is treated as failed.' },
          { key: 'instance.stop_timeout_s', label: 'Wait for a browser to stop (s)', kind: 'duration', unit: 's', min: 1, max: TIMEOUT_MAX_S, hint: 'After this long a browser that will not close is killed.' },
        ],
      },
      {
        title: 'Diagnostics buffers',
        advanced: true,
        fields: [
          { key: 'tab.console_buffer', label: 'Console messages kept per tab', kind: 'number', min: 1, max: BUFFER_MAX, hint: 'The oldest messages are dropped first.' },
          { key: 'tab.network_buffer', label: 'Network requests kept per tab', kind: 'number', min: 1, max: BUFFER_MAX, hint: 'The oldest requests are dropped first.' },
        ],
      },
    ],
  },

  sandbox: {
    blocks: [
      {
        title: 'Isolation',
        description: 'Applies to browsers started from now on. Running browsers keep the mode they started with.',
        fields: [
          {
            key: 'sandbox.mode',
            label: 'Sandbox mode',
            kind: 'choice',
            options: [
              { value: 'none', label: 'None', hint: "Browsers run as the brr user, with brr's network and files." },
              { value: 'docker', label: 'Docker', hint: 'Each browser runs in its own container: no network except through brr, sees only its own profile and downloads, memory, CPU and process limits.' },
            ],
            warn: (values) => (values['sandbox.mode'] === 'docker' ? DOCKER_NOTE : null),
          },
        ],
      },
      {
        title: 'Container limits',
        advanced: true,
        fields: [
          { key: 'sandbox.image', label: 'Docker image', kind: 'text', optional: true, placeholder: 'Image brr runs in', hint: 'Leave empty to use the image brr is running in.', check: (v) => (/\s/.test(String(v ?? '').trim()) ? 'Name an image without spaces, for example brr-sandbox:latest.' : null) },
          { key: 'sandbox.memory_mb', label: 'Memory limit per browser (MB)', kind: 'number', min: 256, max: 65_536 },
          { key: 'sandbox.cpus', label: 'CPU limit per browser', kind: 'number', min: 0.1, max: 64, step: 0.1, hint: 'Number of cores a browser may use.' },
          { key: 'sandbox.pids', label: 'Process limit per browser', kind: 'number', min: 64, max: 65_536 },
          { key: 'sandbox.shm_mb', label: 'Shared memory per browser (MB)', kind: 'number', min: 64, max: 16_384, hint: 'Chromium needs this for rendering.' },
        ],
      },
    ],
  },

  network: {
    note: { text: 'Proxies and pools have their own page.', links: [{ href: '/proxies', label: 'Open Proxies' }] },
    blocks: [
      {
        title: 'Proxy health',
        fields: [
          { key: 'proxy.health_interval_min', label: 'Check proxies every (min)', kind: 'duration', unit: 'min', min: 0, hint: 'How often each proxy is checked. 0 turns checks off.' },
          { key: 'proxy.check_url', label: 'Check URL', kind: 'url', hint: 'Fetched through each proxy to test it and find its exit address.' },
        ],
      },
      {
        title: 'Content blocking',
        fields: [
          {
            key: 'content.adblock_lists',
            label: 'Ad-block lists',
            kind: 'list',
            hint: 'One list URL per line. Profiles with ad blocking use these.',
            check: (v) => {
              const bad = String(v).split('\n').map((line) => line.trim()).find((line) => line && !isHttpUrl(line));
              return bad ? `Each line must be an http:// or https:// URL. Check: ${bad}` : null;
            },
          },
        ],
      },
    ],
  },

  captcha: {
    blocks: [
      {
        title: 'Provider',
        component: 'captcha-provider',
        fields: [{ key: 'captcha.api_key', label: 'API key', kind: 'secret', hint: 'Your 2captcha API key. It is stored encrypted and never shown again.' }],
      },
      {
        title: 'Defaults',
        fields: [
          {
            key: 'captcha.default_policy',
            label: 'Default policy',
            kind: 'select',
            hint: 'What a Profile without its own captcha policy does.',
            options: [
              { value: 'off', label: 'Off' },
              { value: 'on_demand', label: 'On demand: detect, solve when an agent asks' },
              { value: 'auto', label: 'Auto: detect and solve' },
              { value: 'human', label: 'Human: detect, then wait for a person' },
            ],
          },
          { key: 'captcha.human_wait_s', label: 'How long to wait for a person (s)', kind: 'duration', unit: 's', min: 0, hint: 'When a captcha goes to a person, the agent waits this long before giving up.' },
        ],
      },
      {
        title: 'Budget',
        description: 'Every solve is charged to your 2captcha account. These limits cap what brr spends per day.',
        fields: [
          { key: 'captcha.daily_usd', label: 'Daily spend limit (USD)', kind: 'number', min: 0, step: 0.01 },
          { key: 'captcha.daily_solves', label: 'Daily solve limit', kind: 'number', min: 0 },
        ],
      },
      {
        title: 'Provider URL',
        advanced: true,
        fields: [{ key: 'captcha.provider_url', label: 'Provider URL', kind: 'url', hint: 'Where solve requests are sent.' }],
      },
    ],
  },

  logins: {
    note: { text: 'Logins and the Bitwarden connection have their own page.', links: [{ href: '/logins?view=bitwarden', label: 'Open Logins' }] },
    blocks: [
      {
        title: 'Login checks',
        fields: [{ key: 'login_check.interval_min', label: 'Check saved logins every (min)', kind: 'duration', unit: 'min', min: 1, hint: 'How often brr checks that profiles are still logged in.' }],
      },
      {
        title: 'Bitwarden',
        fields: [
          {
            key: 'bitwarden.server_url',
            label: 'Server',
            kind: 'text',
            hint: 'Bitwarden.com, Bitwarden EU or your own Vaultwarden. Connecting on the Logins page sets it too.',
            check: (v) => (/^https:\/\/.+|^http:\/\/(localhost|127\.0\.0\.1)([:/]|$)/.test(String(v).trim()) ? null : 'Use an https:// address.'),
          },
          { key: 'bitwarden.sync_interval_min', label: 'Sync every (min)', kind: 'duration', unit: 'min', min: 1, max: 1440, hint: 'How often brr re-reads the vault, so changed passwords are picked up.' },
        ],
      },
    ],
  },

  agents: {
    note: {
      text: 'Setup snippets, connected clients and the MCP tool picker have their own pages:',
      links: [
        { href: '/agents/connect', label: 'Connect' },
        { href: '/agents/clients', label: 'Clients & access' },
        { href: '/agents/tools', label: 'MCP tools' },
      ],
    },
    blocks: [
      {
        title: 'Clients',
        fields: [
          { key: 'client.mcp_http_idle_min', label: 'End an idle MCP HTTP client after (min)', kind: 'duration', unit: 'min', min: 0, hint: 'Its holds are released when it ends. 0 ends it as soon as it has no call or connection open.' },
          { key: 'client.rest_idle_min', label: 'End an idle REST client after (min)', kind: 'duration', unit: 'min', min: 0, hint: 'Its holds are released when it ends. 0 ends it as soon as it has no call or connection open.' },
        ],
      },
      {
        title: 'MCP tools',
        fields: [
          { key: 'mcp.default_toolsets', label: 'Toolsets agents see', kind: 'link', href: '/agents/tools', hint: 'Chosen on the MCP tools page.' },
          { key: 'mcp.disabled_tools', label: 'Tools turned off', kind: 'link', href: '/agents/tools', hint: 'Single tools hidden from agents, chosen on the MCP tools page.' },
        ],
      },
      {
        title: 'Call log',
        fields: [
          { key: 'mcp.log_calls', label: 'Log MCP calls', kind: 'toggle', hint: 'Record each MCP call with its arguments and result.' },
          { key: 'retention.mcp_calls_days', label: 'Keep agent calls for (days)', kind: 'number', min: 1, max: 365, hint: 'Older calls are deleted.' },
          { key: 'mcp.log_max_rows', label: 'At most this many calls', kind: 'number', min: 1000, max: 10_000_000, hint: 'The oldest calls are deleted past this.' },
          { key: 'mcp.log_max_kb', label: 'Largest stored value (KB)', kind: 'number', min: 1, max: 1024, hint: 'Arguments, results and error messages over this are truncated.' },
        ],
      },
    ],
  },

  web: {
    blocks: [
      {
        title: 'Web fetch',
        fields: [
          { key: 'fetch.engines', label: 'Browser order', kind: 'custom', hint: 'Tried in this order. One that is not installed is skipped. When a site blocks one browser and another gets through, that one goes first on the site for a day.', check: (v) => ((v as string[]).length ? null : 'Name at least one browser.') },
          {
            key: 'fetch.proxy',
            label: 'Proxy',
            kind: 'custom',
            parse: proxyOf,
            serialize: proxyValue,
            check: (v) => ((v as ProxyChoice).mode === 'chosen' && !(v as ProxyChoice).choice.includes(':') ? 'Pick a proxy or pool.' : null),
          },
          { key: 'fetch.solve_captcha', label: 'Solve captchas', kind: 'toggle', hint: 'Use the captcha provider when a page is blocked by one.' },
        ],
      },
      {
        title: 'Fetch limits',
        fields: [
          { key: 'fetch.timeout_s', label: 'Timeout (s)', kind: 'duration', unit: 's', min: 5, max: 600, hint: 'Time for the whole fetch.' },
          { key: 'fetch.attempt_timeout_s', label: 'Per attempt (s)', kind: 'duration', unit: 's', min: 5, max: 600, hint: 'Time for one browser.' },
          { key: 'fetch.challenge_wait_s', label: 'Challenge wait (s)', kind: 'duration', unit: 's', min: 0, max: 60, hint: 'How long to wait for a challenge page to clear.' },
          { key: 'fetch.page_kb', label: 'Page size (KB)', kind: 'number', min: 16, max: 4096, hint: 'Size of one page of the result.' },
          { key: 'fetch.max_text_kb', label: 'Text cap (KB)', kind: 'number', min: 16, max: 16_384, hint: 'Most text kept from a page.', check: (v, values) => ((v as number) < (values['fetch.page_kb'] as number) ? `Must be at least the page size, ${values['fetch.page_kb']}.` : null) },
          { key: 'fetch.cache_ttl_s', label: 'Cache (s)', kind: 'duration', unit: 's', min: 0, max: WAIT_MAX_S, hint: 'How long a paged result can be read again. 0 disables it.' },
        ],
      },
      {
        title: 'Web search',
        fields: [
          {
            key: 'search.engine',
            label: 'Search engine',
            kind: 'select',
            hint: 'Default engine for web search.',
            options: [
              { value: 'google', label: 'Google' },
              { value: 'duckduckgo', label: 'DuckDuckGo' },
              { value: 'brave', label: 'Brave' },
            ],
          },
          { key: 'search.limit', label: 'Results', kind: 'number', min: 1, max: 30, hint: 'Organic results to return.' },
        ],
      },
      {
        title: 'One-off jobs',
        description: 'Screenshots, PDFs and page captures of a URL, run in a shared pool of browsers.',
        fields: [
          { key: 'oneshot.profile', label: 'Profile for one-off jobs', kind: 'custom', hint: 'The profile one-off jobs run in.' },
          { key: 'oneshot.pool_size', label: 'Browsers kept ready', kind: 'number', min: 0, hint: 'Pre-started so one-off jobs start at once.' },
          { key: 'oneshot.linger_s', label: 'Keep open after a job (s)', kind: 'duration', unit: 's', min: 0, hint: 'Lets a quick follow-up job reuse the browser.' },
        ],
      },
      {
        title: 'Results',
        fields: [{ key: 'results.inline_max_mb', label: 'Largest result shown inline (MB)', kind: 'number', min: 0, hint: 'Bigger results are saved as files instead of returned inline.' }],
      },
      {
        title: 'Web fetch profile',
        advanced: true,
        fields: [{ key: 'fetch.profile', label: 'Profile for web fetch', kind: 'text', hint: 'Ephemeral profile web fetch runs in. Its captcha policy must stay off.' }],
      },
    ],
  },

  storage: {
    note: { text: 'Disk use, every backup and Clean now are on the Storage page.', links: [{ href: '/storage', label: 'Open Storage' }] },
    blocks: [
      {
        title: 'Backend',
        component: 'backend',
        fields: [
          { key: 'storage.backend', label: 'Storage backend', kind: 'external', hint: 'Local disk, S3-compatible or Cloudflare R2, with a connection test.' },
          { key: 'storage.endpoint', label: 'Endpoint URL', kind: 'external' },
          { key: 'storage.bucket', label: 'Bucket', kind: 'external' },
          { key: 'storage.access_key_id', label: 'Access key ID', kind: 'external' },
          { key: 'storage.public_endpoint', label: 'Public endpoint', kind: 'external' },
          { key: 'storage.r2_account_id', label: 'R2 account ID', kind: 'external' },
        ],
      },
      {
        title: 'Cleanup',
        description: 'brr deletes what is past these rules on a schedule. Clean now on the Storage page shows it first.',
        fields: [
          { key: 'retention.artifacts_max_age_days', label: 'Keep saved files for (days)', kind: 'number', min: 0, hint: 'Screenshots, PDFs and downloads older than this are deleted.' },
          { key: 'retention.artifacts_max_total_gb', label: 'Total size of saved files (GB)', kind: 'number', min: 0, hint: 'When saved files grow past this, the oldest are deleted.' },
          { key: 'retention.download_max_mb', label: 'Largest download to keep (MB)', kind: 'number', min: 1, hint: 'Bigger downloads are not saved.' },
          { key: 'retention.free_disk_floor_gb', label: 'Keep this much disk free (GB)', kind: 'number', min: 0, hint: 'Saving new files is refused when free disk space is below this.' },
          { key: 'retention.unused_days', label: 'Remove unused browser versions and extensions after (days)', kind: 'number', min: 0, hint: 'Ones no profile uses are deleted after this long.' },
          { key: 'retention.events_days', label: 'Keep history and activity for (days)', kind: 'number', min: 0, hint: 'Older entries are deleted.' },
        ],
      },
      {
        title: 'Backups',
        description: 'Profile backups are encrypted with this passphrase. Logins are not included; re-link them after restoring.',
        fields: [
          { key: 'backup.passphrase', label: 'Backup passphrase', kind: 'secret', confirm: true, hint: 'Backups can only be restored with it, so keep it safe.' },
          { key: 'backup.keep', label: 'Backups to keep per profile', kind: 'number', min: 0, hint: 'Older backups of a profile are deleted after a new one is made.' },
        ],
      },
      {
        title: 'Files',
        advanced: true,
        fields: [{ key: 'artifacts.url_ttl_s', label: 'Download link lifetime (s)', kind: 'duration', unit: 's', min: 0, hint: 'How long a link to a saved file stays valid.' }],
      },
    ],
  },

  updates: {
    blocks: [
      {
        title: 'Browser versions',
        fields: [{ key: 'builds.check_at', label: 'Check for new browser versions at', kind: 'time', hint: 'Local time of the daily check.' }],
      },
      {
        title: 'Download sources',
        advanced: true,
        fields: [
          { key: 'builds.github_api', label: 'GitHub API URL', kind: 'url' },
          { key: 'builds.chrome_repo', label: 'Chrome package repository', kind: 'url' },
          { key: 'builds.edge_repo', label: 'Edge package repository', kind: 'url' },
          { key: 'extensions.cws_update_url', label: 'Chrome Web Store update URL', kind: 'url' },
          { key: 'extensions.amo_api', label: 'Firefox add-ons API URL', kind: 'url' },
        ],
      },
    ],
  },
};
