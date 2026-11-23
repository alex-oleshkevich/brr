import { api, unwrap } from './api/client';
import type { components } from './api/schema';
import { toast } from './ui/toast.svelte';

type SystemInfo = components['schemas']['SystemInfo'];

// What the daemon says about its own access control; the UI only uses it to decide what to show.
class Auth {
  enabled = $state(false);
  oauth = $state(false);
  publicUrl = $state<string | null>(null);

  async load(): Promise<SystemInfo> {
    const info = await unwrap(api.GET('/v1/system/info'));
    this.enabled = info.auth.enabled;
    this.oauth = info.auth.oauth;
    this.publicUrl = info.auth.public_url ?? null;

    return info;
  }

  async signOut(): Promise<void> {
    try {
      const response = await fetch('/auth/logout', { method: 'POST' });
      if (!response.ok) throw new Error(response.statusText);
    } catch {
      toast.error("Couldn't sign out");
      return;
    }
    location.assign('/login');
  }
}

export const auth = new Auth();
