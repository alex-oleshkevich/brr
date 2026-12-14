import { api, unwrap } from './client';
import { events } from './events.svelte';
import type { components } from './schema';

type SettingsOut = components['schemas']['SettingsGetOutput'];

let cached: Promise<SettingsOut> | null = null;

export const forgetSettings = () => (cached = null);
events.on(['settings.changed'], forgetSettings);
events.onResync(forgetSettings);

// Every page reads settings.get through here: one request serves them all until a change or a reconnect.
// `fresh` skips the cache for a form that must show what the daemon holds right now.
export function getSettings(fresh = false): Promise<SettingsOut> {
  if (fresh || !cached) {
    const request = unwrap(api.GET('/v1/settings'));
    cached = request;
    request.catch(() => {
      if (cached === request) cached = null;
    });
  }

  return cached;
}
