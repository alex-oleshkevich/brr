import { api, unwrap } from '$lib/api/client';
import { getSettings } from '$lib/api/settings';
import { fetchAll } from '$lib/api/paged.svelte';
import { liveQuery, type LiveQuery } from '$lib/api/live.svelte';
import type { components } from '$lib/api/schema';
import { FINAL_STATES } from '$lib/runs/runs';

type Schemas = components['schemas'];

const HOUR_MS = 3_600_000;
const RECENT_RUNS = 5;
const CALLS_PAGE = 1000;
// Failed launches never set started_at; look past a few of them for a run that did start.
const FIRST_RUN_LIMIT = 100;
const AGENT_KINDS = ['mcp', 'rest'];

// The Overview's own queries; Profiles, builds, captcha and storage come from the attention module, which already loads them.
export interface OverviewData {
  traffic: LiveQuery<Schemas['UsageHistoryOutput']>;
  clients: LiveQuery<Schemas['ClientView'][]>;
  calls: LiveQuery<Schemas['McpCallSummary'][]>;
  grants: LiveQuery<Schemas['OauthGrant'][]>;
  doctor: LiveQuery<Schemas['Check'][]>;
  settings: LiveQuery<Schemas['SettingsGetOutput']>;
  hosts: LiveQuery<Schemas['Host'][]>;
  recent: LiveQuery<Schemas['Instance'][]>;
  firstRun: LiveQuery<boolean>;
  hasAgent: () => boolean;
}

export function overviewData(): OverviewData {
  // A running run's bytes are in the current bucket, so the totals follow every state change.
  const traffic = liveQuery(() => unwrap(api.GET('/v1/usage/history', { params: { query: { window: '7d' } } })), { kinds: ['instance.*'] });
  const clients = liveQuery(async () => (await unwrap(api.GET('/v1/clients'))).clients, { kinds: ['client.*', 'lease.*'] });
  // MCP calls emit no event; the hour is read when the Overview opens and when an agent comes or goes.
  const calls = liveQuery(
    () =>
      fetchAll(async (cursor) => {
        const out = await unwrap(api.GET('/v1/mcp/calls', { params: { query: { since: Date.now() - HOUR_MS, limit: CALLS_PAGE, cursor } } }));
        return { items: out.calls, next: out.next_cursor };
      }),
    { kinds: ['client.*'] },
  );
  const grants = liveQuery(async () => (await unwrap(api.GET('/v1/oauth/grants'))).grants, { kinds: ['client.*'] });
  const doctor = liveQuery(async () => (await unwrap(api.GET('/v1/system/doctor'))).checks, { kinds: ['settings.changed', 'build.*'] });
  const settings = liveQuery(() => getSettings(), { kinds: ['settings.changed'] });
  const hosts = liveQuery(async () => (await unwrap(api.GET('/v1/hosts'))).hosts, { kinds: ['instance.state_changed', 'settings.changed'] });
  const recent = liveQuery(async () => (await unwrap(api.GET('/v1/instances', { params: { query: { state: FINAL_STATES, limit: RECENT_RUNS } } }))).instances, {
    kinds: ['instance.state_changed'],
  });
  const firstRun = liveQuery(async () => (await unwrap(api.GET('/v1/instances', { params: { query: { limit: FIRST_RUN_LIMIT } } }))).instances.some((i) => i.started_at), {
    kinds: ['instance.state_changed'],
  });

  return {
    traffic,
    clients,
    calls,
    grants,
    doctor,
    settings,
    hosts,
    recent,
    firstRun,
    hasAgent: () => clients.data?.some((c) => AGENT_KINDS.includes(c.kind) && !c.ended_at) ?? false,
  };
}

// The 7-day history comes in 6-hour buckets; the Overview shows bytes per local day.
export function trafficByDay(history: Schemas['UsageHistoryOutput'] | undefined): { start: number; bytes: number }[] {
  const days = new Map<number, number>();
  for (const bucket of history?.buckets ?? []) {
    const day = new Date(bucket.start_ms);
    day.setHours(0, 0, 0, 0);
    days.set(day.getTime(), (days.get(day.getTime()) ?? 0) + bucket.traffic_bytes);
  }

  return [...days].map(([start, bytes]) => ({ start, bytes }));
}
