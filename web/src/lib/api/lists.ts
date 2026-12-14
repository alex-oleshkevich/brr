import { api, unwrap } from './client';
import { fetchAll } from './paged.svelte';
import type { components } from './schema';

type InstanceQuery = { state?: string; profile?: string };

// The API's largest page, so a bounded collection takes as few round trips as possible.
const PAGE = 1000;

export const allProfiles = () =>
  fetchAll(async (cursor) => {
    const out = await unwrap(api.GET('/v1/profiles', { params: { query: { limit: PAGE, cursor } } }));
    return { items: out.profiles, next: out.next_cursor };
  });

export const allTemplates = () =>
  fetchAll(async (cursor) => {
    const out = await unwrap(api.GET('/v1/templates', { params: { query: { limit: PAGE, cursor } } }));
    return { items: out.templates, next: out.next_cursor };
  });

export const allExtensions = () =>
  fetchAll(async (cursor) => {
    const out = await unwrap(api.GET('/v1/extensions', { params: { query: { limit: PAGE, cursor } } }));
    return { items: out.extensions, next: out.next_cursor };
  });

export const allBuilds = () =>
  fetchAll(async (cursor) => {
    const out = await unwrap(api.GET('/v1/builds', { params: { query: { limit: PAGE, cursor } } }));
    return { items: out.builds, next: out.next_cursor };
  });

export const allProxies = () =>
  fetchAll(async (cursor) => {
    const out = await unwrap(api.GET('/v1/proxies', { params: { query: { limit: PAGE, cursor } } }));
    return { items: out.proxies, next: out.next_cursor };
  });

export const allPools = () =>
  fetchAll(async (cursor) => {
    const out = await unwrap(api.GET('/v1/proxy-pools', { params: { query: { limit: PAGE, cursor } } }));
    return { items: out.pools, next: out.next_cursor };
  });

export const allCredentials = () =>
  fetchAll(async (cursor) => {
    const out = await unwrap(api.GET('/v1/credentials', { params: { query: { limit: PAGE, cursor } } }));
    return { items: out.credentials, next: out.next_cursor };
  });

export const allLeases = () =>
  fetchAll(async (cursor) => {
    const out = await unwrap(api.GET('/v1/leases', { params: { query: { limit: PAGE, cursor } } }));
    return { items: out.leases, next: out.next_cursor };
  });

// Only for a bounded slice such as the active states; the full run history is a log and is paged instead.
export const allInstances = (query: InstanceQuery): Promise<components['schemas']['Instance'][]> =>
  fetchAll(async (cursor) => {
    const out = await unwrap(api.GET('/v1/instances', { params: { query: { ...query, limit: PAGE, cursor } } }));
    return { items: out.instances, next: out.next_cursor };
  });
