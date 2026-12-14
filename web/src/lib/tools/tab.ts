import { ApiError } from '$lib/api/client';
import type { components } from '$lib/api/schema';
import { session } from '$lib/api/session';

export type Tab = components['schemas']['Tab'];
export type Delivery = components['schemas']['Delivery'];

// Page text is capped before it reaches the DOM: a whole result in a text block, one value in a table cell.
export const MAX_TEXT = 200_000;
export const MAX_CELL = 2_000;

export const tabPath = (tabId: string) => ({ path: { tab_id: tabId } });

export const asApiError = (e: unknown): ApiError => (e instanceof ApiError ? e : new ApiError(0, 'Unreachable', String(e), {}));

// A Tab another agent holds is look-only here, as the daemon refuses the change, unless it waits for a person (LC6).
export const heldBy = (tab: Tab): string | null =>
  tab.lease && tab.lease.client_id !== session.clientId && tab.state !== 'awaiting_human' ? tab.lease.client_label : null;
