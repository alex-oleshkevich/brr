import { dataOf, refOf } from '$lib/events/data';
import { SvelteSet } from 'svelte/reactivity';
import { goto } from '$app/navigation';
import { api, unwrap } from '$lib/api/client';
import { events, type BrrEvent } from '$lib/api/events.svelte';
import { allBuilds, allPools, allProfiles, allProxies, allTemplates } from '$lib/api/lists';
import { liveQuery, type LiveQuery } from '$lib/api/live.svelte';
import type { components } from '$lib/api/schema';
import { session } from '$lib/api/session';
import { capacity } from '$lib/capacity.svelte';
import { endReason, plainError } from '$lib/events/summary';
import { bytes, usd } from '$lib/format';
import { outcome, profileLabel } from '$lib/instances/actions';
import { runHref } from '$lib/runs/runs';
import { settingsHref } from '$lib/settings/sections';
import { toast } from '$lib/ui/toast.svelte';

type Schemas = components['schemas'];
type HumanReason = Schemas['HumanReason'];
type Instance = Schemas['Instance'];

export type Severity = 'warning' | 'danger';

export type NeedsYou = {
  tabId: string;
  instanceId: string;
  agent: string;
  reason: HumanReason;
  url: string;
  deadline: number;
};

export type Alert = {
  key: string;
  kind: AlertKind;
  title: string;
  detail: string;
  // When it happened, for kinds raised by an event; a standing condition has none.
  at: number | null;
  action: { label: string; href: string };
  human?: NeedsYou;
};

const DAY_MS = 86_400_000;
// A tab past its deadline has already timed out; the daemon moves it out of awaiting_human.
const DEADLINE_SLACK_MS = 60_000;
const HUMAN_EVENTS_LIMIT = 100;
const INSTANCES_LIMIT = 100;
const RECENT_DAYS = 7;
const RECENT_LIMIT = 500;
const STATS_DAYS = 7;
const BUDGET_WARN = 0.8;
const BALANCE_DAYS = 3;
const DISMISSED_KEY = 'brr.dismissed-attention';
const SEEN_KEY = 'brr.seen-attention';
const REMEMBERED_MAX = 200;
const RECENT_KINDS = ['backup.completed', 'backup.failed', 'bitwarden.synced', 'bitwarden.sync_failed', 'login.relogin_suspended', 'login.check_result'];

// The one rule set every surface reads: the bar, the bell, toasts, Overview's Needs you and the Inbox.
// `source` names what raises the alert; `clears` says when it goes away on its own.
export const ALERT_KINDS = {
  human: { severity: 'warning', label: 'Waiting for you', source: 'tab.awaiting_human', clears: 'Clears when you press Done, the agent goes on or the wait times out.' },
  browser_failed: { severity: 'danger', label: 'Browser failed', source: 'instance.state_changed', clears: 'Stays for a day, or until you dismiss it.', dismissible: true },
  install_failed: { severity: 'danger', label: 'Install failed', source: 'build.install_failed', clears: 'Clears when the install is retried or the version removed.' },
  host_unreachable: { severity: 'danger', label: 'Host unreachable', source: 'Host health check', clears: 'Clears when brr reaches the host again.' },
  disk_low: { severity: 'danger', label: 'Low disk space', source: 'Storage usage', clears: 'Clears when free space is back above the floor.' },
  backup_failed: { severity: 'danger', label: 'Backup failed', source: 'backup.failed', clears: 'Clears after the next good backup of the profile.' },
  bitwarden_failed: { severity: 'danger', label: 'Bitwarden sync failed', source: 'bitwarden.sync_failed', clears: 'Clears after the next good sync.' },
  login_failed: { severity: 'danger', label: 'Login check failed', source: 'login.check_result', clears: 'Clears when a login check passes.' },
  relogin_suspended: { severity: 'warning', label: 'Re-login paused', source: 'login.relogin_suspended', clears: 'Clears when a login check for the site passes.' },
  proxy_unhealthy: { severity: 'warning', label: 'Proxy unhealthy', source: 'proxy.health', clears: 'Clears when its next health check passes.' },
  pool_unhealthy: { severity: 'warning', label: 'Proxy pool unhealthy', source: 'proxy.health', clears: 'Clears when its proxies pass their health checks.' },
  memory_pressure: { severity: 'warning', label: 'Low memory', source: 'system.memory_pressure', clears: 'Clears when free memory is back above the floor.' },
  over_quota: { severity: 'warning', label: 'Over disk quota', source: 'Storage usage', clears: 'Clears when the profile is back under its quota.' },
  captcha_budget: { severity: 'warning', label: 'Captcha budget', source: 'captcha.solved', clears: 'Clears at midnight or when you raise the budget.' },
  captcha_balance: { severity: 'warning', label: 'Captcha balance low', source: 'Provider balance', clears: 'Clears when the provider balance covers three days.' },
} satisfies Record<string, { severity: Severity; label: string; source: string; clears: string; dismissible?: boolean }>;

export type AlertKind = keyof typeof ALERT_KINDS;

export const severityOf = (alert: Alert): Severity => ALERT_KINDS[alert.kind].severity;
export const dismissible = (alert: Alert): boolean => 'dismissible' in ALERT_KINDS[alert.kind];

export const REASON_VERBS: Record<HumanReason, string> = {
  login: 'log in',
  captcha: 'solve a captcha',
  dialog: 'answer a dialog',
};

export function hostOf(url: string): string {
  try {
    return new URL(url).hostname || url;
  } catch {
    return url;
  }
}

async function loadNeedsYou(): Promise<NeedsYou[]> {
  const { events: marks } = await unwrap(
    api.GET('/v1/events', { params: { query: { kinds: 'tab.awaiting_human', from_ts: Date.now() - DAY_MS, order: 'desc', limit: HUMAN_EVENTS_LIMIT } } }),
  );
  // The newest mark per tab wins; the Tab record then says whether it still waits.
  const newest = new Map<string, { instanceId: string; reason: HumanReason; deadline: number }>();
  for (const e of marks) {
    const data = dataOf(e, 'tab.awaiting_human');
    if (data && !newest.has(data.tab_id) && data.deadline > Date.now() - DEADLINE_SLACK_MS) {
      newest.set(data.tab_id, { instanceId: data.instance_id, reason: data.reason, deadline: data.deadline });
    }
  }

  const tabs = await Promise.all(
    [...newest].map(async ([tabId, mark]) => ({
      mark,
      tab: await unwrap(api.GET('/v1/tabs/{tab_id}', { params: { path: { tab_id: tabId } } })).catch(() => null),
    })),
  );
  return tabs
    .flatMap(({ mark, tab }) =>
      tab?.state === 'awaiting_human'
        ? [
            {
              tabId: tab.id,
              instanceId: mark.instanceId,
              agent: tab.lease && tab.lease.client_kind !== 'ui' ? tab.lease.client_label : 'An agent',
              reason: mark.reason,
              url: tab.url,
              deadline: mark.deadline,
            },
          ]
        : [],
    )
    .toSorted((a, b) => a.deadline - b.deadline);
}

async function loadFailures(): Promise<Instance[]> {
  const since = Date.now() - DAY_MS;
  // A crashed browser usually reads "stopped" by the time it is listed; its end reason says why.
  const { instances } = await unwrap(api.GET('/v1/instances', { params: { query: { state: 'crashed,failed,stopped', limit: INSTANCES_LIMIT } } }));

  // A failed attach already showed its error in the attach dialog.
  return instances.filter((i) => outcome(i)?.tone === 'danger' && (i.ended_at ?? i.last_activity_at) >= since && !(i.kind === 'live' && !i.started_at));
}

async function loadRecent(): Promise<BrrEvent[]> {
  const from_ts = Date.now() - RECENT_DAYS * DAY_MS;
  return (await unwrap(api.GET('/v1/events', { params: { query: { kinds: RECENT_KINDS.join(','), from_ts, order: 'desc', limit: RECENT_LIMIT } } }))).events;
}

function remembered(key: string): SvelteSet<string> {
  return new SvelteSet<string>(JSON.parse(localStorage.getItem(key) ?? '[]'));
}

function remember(key: string, set: SvelteSet<string>): void {
  localStorage.setItem(key, JSON.stringify([...set].slice(-REMEMBERED_MAX)));
}

class Attention {
  private needsQuery = $state.raw<LiveQuery<NeedsYou[]>>();
  private failedQuery = $state.raw<LiveQuery<Instance[]>>();
  private recentQuery = $state.raw<LiveQuery<BrrEvent[]>>();
  private proxyQuery = $state.raw<LiveQuery<Schemas['Proxy'][]>>();
  private hostQuery = $state.raw<LiveQuery<Schemas['Host'][]>>();
  // Shared with the Overview, which shows the same data in its widgets.
  profiles = $state.raw<LiveQuery<Schemas['Profile'][]>>();
  templates = $state.raw<LiveQuery<Schemas['Template'][]>>();
  pools = $state.raw<LiveQuery<Schemas['Pool'][]>>();
  builds = $state.raw<LiveQuery<Schemas['BuildView'][]>>();
  captcha = $state.raw<LiveQuery<Schemas['SettingsView']>>();
  stats = $state.raw<LiveQuery<Schemas['DayStats'][]>>();
  balance = $state.raw<LiveQuery<Schemas['CaptchaBalanceOutput'] | null>>();
  storage = $state.raw<LiveQuery<Schemas['StorageUsageOutput']>>();

  // Dismissed and seen alerts are kept in this browser, so they stay that way after a reload.
  readonly dismissed = remembered(DISMISSED_KEY);
  readonly seen = remembered(SEEN_KEY);
  // Browsers whose failed launch this UI started: the launch dialog already said so.
  private reported = new Set<string>();

  // Called once from the layout once the session is ready; every page shares these queries.
  init(): void {
    this.needsQuery = liveQuery(loadNeedsYou, {
      kinds: ['tab.awaiting_human', 'tab.state_changed', 'tab.closed', 'instance.state_changed'],
      // Tab state changes are frequent; only the awaiting_human edge matters.
      match: (e) => {
        if (e.kind !== 'tab.state_changed') return true;
        const data = dataOf(e, 'tab.state_changed');
        return data?.from === 'awaiting_human' || data?.to === 'awaiting_human';
      },
    });
    this.failedQuery = liveQuery(loadFailures, { kinds: ['instance.state_changed'] });
    this.recentQuery = liveQuery(loadRecent, { kinds: RECENT_KINDS });
    this.proxyQuery = liveQuery(allProxies, { kinds: ['proxy.*'] });
    // Hosts report no event when they go down; a launch onto one refreshes the list.
    this.hostQuery = liveQuery(async () => (await unwrap(api.GET('/v1/hosts'))).hosts, { kinds: ['instance.state_changed', 'settings.changed', 'host.*'] });
    this.profiles = liveQuery(allProfiles, { kinds: ['profile.*', 'login.*'] });
    this.templates = liveQuery(allTemplates, { kinds: ['template.*'] });
    this.pools = liveQuery(allPools, { kinds: ['proxy.*'] });
    this.builds = liveQuery(allBuilds, { kinds: ['build.*'] });
    const captcha = liveQuery(() => unwrap(api.GET('/v1/captcha/settings')), { kinds: ['captcha.*', 'settings.changed'] });
    this.captcha = captcha;
    this.stats = liveQuery(async () => (await unwrap(api.GET('/v1/captcha/stats', { params: { query: { days: STATS_DAYS } } }))).days, {
      kinds: ['captcha.solved', 'captcha.failed'],
    });
    // The balance is a paid provider call: fetched on load and after solves only, and only with a key.
    this.balance = liveQuery(
      async () => {
        if (!captcha.data?.api_key?.set) return null;

        return unwrap(api.GET('/v1/captcha/balance'));
      },
      { kinds: ['captcha.solved', 'settings.changed'] },
    );
    this.storage = liveQuery(() => unwrap(api.GET('/v1/storage/usage')), {
      kinds: ['backup.completed', 'retention.sweep_completed', 'artifact.deleted', 'instance.state_changed'],
      match: (e) => e.kind !== 'instance.state_changed' || ['stopped', 'crashed', 'failed'].includes(dataOf(e, 'instance.state_changed')?.to ?? ''),
    });

    $effect(() =>
      events.on(['instance.state_changed'], (e) => {
        const data = dataOf(e, 'instance.state_changed');
        if (data?.to === 'failed' && session.uiClientIds.has(e.actor_client_id ?? '')) this.reported.add(data.instance_id);
      }),
    );

    // A new alert that cannot wait pops up as a toast once; the first load only fills the list.
    let known: Set<string> | null = null;
    $effect(() => {
      if (this.loading) return;
      const current = this.alerts;
      if (known) {
        for (const alert of current) {
          if (known.has(alert.key) || (alert.kind !== 'human' && severityOf(alert) !== 'danger')) continue;
          if (alert.kind === 'browser_failed' && this.reported.has(alert.key.slice('instance:'.length))) continue;
          toast.show({ tone: severityOf(alert), title: alert.title, description: alert.detail, action: { label: alert.action.label, onclick: () => void goto(alert.action.href) } });
        }
      }
      known = new Set(current.map((a) => a.key));
    });
  }

  get needsYou(): NeedsYou[] {
    return this.needsQuery?.data ?? [];
  }

  readonly alerts = $derived.by(() => this.collect());

  private collect(): Alert[] {
    const out: Alert[] = this.needsYou.map((n) => ({
      key: `tab:${n.tabId}`,
      kind: 'human',
      title: `${n.agent} needs you to ${REASON_VERBS[n.reason]} on ${hostOf(n.url)}`,
      detail: n.url,
      at: null,
      action: { label: 'Take control', href: `/browsers/${n.instanceId}?tab=${n.tabId}` },
      human: n,
    }));

    for (const i of this.failedQuery?.data ?? []) {
      out.push({
        key: `instance:${i.id}`,
        kind: 'browser_failed',
        title: `${profileLabel(i)} ${outcome(i)?.label === 'Crashed' ? 'crashed' : "couldn't start"}`,
        detail: i.error ? plainError(i.error) : i.end_reason ? endReason(i.end_reason) : 'No reason recorded',
        at: i.ended_at ?? i.last_activity_at,
        action: { label: 'Open', href: runHref(i) },
      });
    }

    for (const b of this.builds?.data ?? []) {
      if (b.state !== 'failed') continue;
      out.push({
        key: `build:${b.id}`,
        kind: 'install_failed',
        title: `Installing ${b.name} ${b.version} failed`,
        detail: 'Retry the install from Browser versions.',
        at: null,
        action: { label: 'Retry', href: '/versions' },
      });
    }

    for (const h of this.hostQuery?.data ?? []) {
      if (!h.enabled || h.status.reachable || h.status.checked_at == null) continue;
      out.push({
        key: `host:${h.id}`,
        kind: 'host_unreachable',
        title: `Host ${h.name} is unreachable`,
        detail: h.status.error ?? 'Its last health check failed.',
        at: h.status.checked_at,
        action: { label: 'Open hosts', href: '/hosts' },
      });
    }

    const storage = this.storage?.data;
    if (storage && storage.floor_bytes > 0 && storage.free_bytes < storage.floor_bytes) {
      out.push({
        key: 'disk-floor',
        kind: 'disk_low',
        title: 'Free disk space is below the floor',
        detail: `${bytes(storage.free_bytes)} free; brr keeps ${bytes(storage.floor_bytes)} free.`,
        at: null,
        action: { label: 'Free up space', href: '/storage' },
      });
    }

    const profiles = this.profiles?.data ?? [];
    const profileName = (id: string) => profiles.find((p) => p.id === id)?.name ?? 'A profile';
    const recent = this.recentQuery?.data ?? [];

    // The newest backup event per Profile decides whether its last backup failed.
    const backups = new Map<string, BrrEvent>();
    for (const e of recent) {
      const profileId = refOf(e, 'profile_id');
      if (e.kind.startsWith('backup.') && profileId && !backups.has(profileId)) backups.set(profileId, e);
    }
    for (const [profileId, e] of backups) {
      if (e.kind !== 'backup.failed') continue;
      out.push({
        key: `backup:${profileId}:${e.seq}`,
        kind: 'backup_failed',
        title: `The last backup of ${profileName(profileId)} failed`,
        detail: dataOf(e, 'backup.failed')?.error ?? 'No reason recorded',
        at: e.ts,
        action: { label: 'Open', href: `/profiles/${profileId}#backups` },
      });
    }

    const sync = recent.find((e) => e.kind.startsWith('bitwarden.'));
    if (sync?.kind === 'bitwarden.sync_failed') {
      out.push({
        key: `bitwarden:${sync.seq}`,
        kind: 'bitwarden_failed',
        title: "Bitwarden couldn't sync",
        detail: dataOf(sync, 'bitwarden.sync_failed')?.error ?? 'No reason recorded',
        at: sync.ts,
        action: { label: 'Open Bitwarden', href: '/logins?view=bitwarden' },
      });
    }

    for (const p of profiles) {
      if (p.login_status !== 'failed') continue;
      out.push({
        key: `login:${p.id}`,
        kind: 'login_failed',
        title: `A login check failed for ${p.name}`,
        detail: 'The profile may be signed out.',
        at: null,
        action: { label: 'Open', href: `/profiles/${p.id}?tab=logins` },
      });
    }

    // A suspension stands until a later check of the same site passes; events are newest first.
    const passed = new Set<string>();
    const suspended = new Set<string>();
    for (const e of recent) {
      const check = dataOf(e, 'login.check_result');
      if (check?.status === 'ok') passed.add(`${check.profile_id}:${check.site}`);
      const data = dataOf(e, 'login.relogin_suspended');
      const site = `${data?.profile_id}:${data?.site}`;
      if (!data || passed.has(site) || suspended.has(site)) continue;
      suspended.add(site);
      out.push({
        key: `relogin:${site}:${e.seq}`,
        kind: 'relogin_suspended',
        title: `Auto re-login to ${data.site} is paused for ${profileName(data.profile_id)}`,
        detail: `It failed ${data.failures} times in a row. Log in by hand, then run a check.`,
        at: e.ts,
        action: { label: 'Open', href: `/profiles/${data.profile_id}?tab=logins` },
      });
    }

    const unhealthy = (this.proxyQuery?.data ?? []).filter((p) => p.healthy === false);
    const usedProxies = new Set<string>();
    const usedPools = new Set<string>();
    for (const { settings } of [...(this.templates?.data ?? []), ...profiles]) {
      if (!settings.proxy) continue;
      if ('proxy_id' in settings.proxy) usedProxies.add(settings.proxy.proxy_id);
      else usedPools.add(settings.proxy.pool_id);
    }
    for (const p of unhealthy) {
      if (!usedProxies.has(p.id)) continue;
      out.push({
        key: `proxy:${p.id}:${p.checked_at}`,
        kind: 'proxy_unhealthy',
        title: `Proxy ${p.host}:${p.port} is unhealthy`,
        detail: p.last_error ?? 'Its last health check failed.',
        at: p.checked_at ?? null,
        action: { label: 'Open proxies', href: '/proxies' },
      });
    }
    for (const pool of this.pools?.data ?? []) {
      const bad = unhealthy.filter((p) => pool.proxy_ids.includes(p.id));
      if (!usedPools.has(pool.id) || !bad.length) continue;
      out.push({
        key: `pool:${pool.id}:${bad.map((p) => `${p.id}:${p.checked_at}`).join(',')}`,
        kind: 'pool_unhealthy',
        title: `Proxy pool ${pool.name} has unhealthy proxies`,
        detail: `${bad.map((p) => `${p.host}:${p.port}`).join(', ')} · ${pool.proxy_ids.length - bad.length} of ${pool.proxy_ids.length} pass`,
        at: null,
        action: { label: 'Open proxies', href: '/proxies' },
      });
    }

    if (capacity.lowMemory) {
      const info = capacity.info;
      out.push({
        key: 'memory',
        kind: 'memory_pressure',
        title: 'Memory is low, so new browsers wait',
        detail: info ? `${bytes(info.mem_available_mb * 1_048_576)} free` : 'brr reported memory pressure.',
        at: null,
        action: { label: 'Open capacity', href: settingsHref('capacity') },
      });
    }

    if (storage) {
      for (const profile of profiles) {
        const quota = profile.disk_quota_bytes;
        const used = storage.profiles.find((u) => u.profile_id === profile.id)?.bytes ?? 0;
        if (!quota || used <= quota) continue;
        out.push({
          key: `quota:${profile.id}`,
          kind: 'over_quota',
          title: `${profile.name} is over its disk quota`,
          detail: `${bytes(used)} used of ${bytes(quota)}`,
          at: null,
          action: { label: 'Open', href: `/profiles/${profile.id}` },
        });
      }
    }

    const view = this.captcha?.data;
    if (view) {
      const usdRatio = view.daily_usd_micros > 0 ? view.spent_today_usd_micros / view.daily_usd_micros : 0;
      const solveRatio = view.daily_solves > 0 ? view.solves_today / view.daily_solves : 0;
      const used = Math.max(usdRatio, solveRatio);
      if (used >= BUDGET_WARN) {
        out.push({
          key: 'captcha-budget',
          kind: 'captcha_budget',
          title: used >= 1 ? "Today's captcha budget is used up" : "Today's captcha budget is almost used up",
          detail: `${usd(view.spent_today_usd_micros)} of ${usd(view.daily_usd_micros)} · ${view.solves_today} of ${view.daily_solves} solves`,
          at: null,
          action: { label: 'Open captcha', href: '/captcha' },
        });
      }
    }

    const balance = this.balance?.data;
    const days = this.stats?.data;
    if (balance && days) {
      const average = days.slice(-STATS_DAYS).reduce((sum, d) => sum + d.spend_usd_micros, 0) / STATS_DAYS;
      if (average > 0 && balance.balance_usd_micros < average * BALANCE_DAYS) {
        out.push({
          key: 'captcha-balance',
          kind: 'captcha_balance',
          title: 'The captcha provider balance is running low',
          detail: `${usd(balance.balance_usd_micros)} left, under ${BALANCE_DAYS} days at ${usd(average)} a day`,
          at: null,
          action: { label: 'Open captcha', href: '/captcha' },
        });
      }
    }

    const rank = (a: Alert) => (a.kind === 'human' ? 0 : severityOf(a) === 'danger' ? 1 : 2);
    return out
      .filter((a) => !this.dismissed.has(a.key))
      .toSorted((a, b) => rank(a) - rank(b) || (a.human && b.human ? a.human.deadline - b.human.deadline : (b.at ?? 0) - (a.at ?? 0)));
  }

  get unseen(): number {
    return this.alerts.filter((a) => !this.seen.has(a.key)).length;
  }

  // True until every source has loaded once, so nothing is reported resolved before it is known.
  get loading(): boolean {
    return this.sources.some((q) => !q || q.loading);
  }

  private get sources() {
    return [this.needsQuery, this.failedQuery, this.recentQuery, this.proxyQuery, this.hostQuery, this.profiles, this.builds, this.captcha, this.storage];
  }

  get error() {
    return this.needsQuery?.error ?? this.failedQuery?.error ?? this.recentQuery?.error ?? this.profiles?.error ?? null;
  }

  dismiss(alert: Alert): void {
    this.dismissed.add(alert.key);
    remember(DISMISSED_KEY, this.dismissed);
  }

  markSeen(): void {
    for (const alert of this.alerts) this.seen.add(alert.key);
    remember(SEEN_KEY, this.seen);
  }

  reload(): void {
    for (const q of this.sources) q?.reload();
  }
}

export const attention = new Attention();
