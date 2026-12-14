import type { components } from '$lib/api/schema';

type Event = components['schemas']['Event'];
type EventData = components['schemas']['EventData'];

export type EventKind = EventData['kind'];
export type DataOf<K extends EventKind> = Extract<EventData, { kind: K }> extends { data: infer D } ? D : never;

type Ref = 'instance_id' | 'tab_id' | 'profile_id' | 'client_id';

// The OpenAPI types Event.data as unknown; EventData is the same payload tagged by its kind.
export function dataOf<K extends EventKind>(e: Event, kind: K): DataOf<K> | null {
  return e.kind === kind ? (e.data as DataOf<K>) : null;
}

// The ids most kinds carry, for filters that match an event of any kind.
export function refOf(e: Event, key: Ref): string | undefined {
  const value = (e.data as Partial<Record<Ref, unknown>> | null)?.[key];
  return typeof value === 'string' ? value : undefined;
}
