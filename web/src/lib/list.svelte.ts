import { untrack } from 'svelte';
import { goto } from '$app/navigation';
import { page } from '$app/state';

export type Compare<T> = (a: T, b: T) => number;

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });

// Must run while a component initialises: it registers an $effect.
export function urlState<T extends Record<string, string>>(defaults: T): T {
  const view = $state({ ...defaults });
  for (const key of Object.keys(defaults) as (keyof T & string)[]) {
    const value = page.url.searchParams.get(key);
    if (value !== null) view[key] = value as T[typeof key];
  }

  $effect(() => {
    const url = new URL(untrack(() => page.url));
    for (const [key, fallback] of Object.entries(defaults)) {
      const value = view[key];
      if (value && value !== fallback) url.searchParams.set(key, value);
      else url.searchParams.delete(key);
    }
    if (url.search !== untrack(() => page.url.search)) void goto(url, { replaceState: true, keepFocus: true, noScroll: true });
  });

  return view;
}

// Opens a page's dialog from a link (the command palette's actions): true once, and the parameter leaves the URL.
export function takeParam(name: string): boolean {
  if (!page.url.searchParams.has(name)) return false;
  const url = new URL(page.url);
  url.searchParams.delete(name);
  void goto(url, { replaceState: true, keepFocus: true, noScroll: true });
  return true;
}

// `sort` is a column key, descending when it starts with "-".
export function sortRows<T>(rows: T[], sort: string, compares: Record<string, Compare<T>>): T[] {
  const desc = sort.startsWith('-');
  const compare = compares[desc ? sort.slice(1) : sort];
  if (!compare) return rows;

  return rows.toSorted((a, b) => (desc ? compare(b, a) : compare(a, b)));
}

export const byText =
  <T>(get: (row: T) => string | null | undefined): Compare<T> =>
  (a, b) =>
    collator.compare(get(a) ?? '', get(b) ?? '');

// Missing values sort below every number.
export const byNumber =
  <T>(get: (row: T) => number | null | undefined): Compare<T> =>
  (a, b) => {
    const x = get(a);
    const y = get(b);
    if (x == null || y == null) return x == null ? (y == null ? 0 : -1) : 1;
    return x - y;
  };

export const then =
  <T>(...compares: Compare<T>[]): Compare<T> =>
  (a, b) => {
    for (const compare of compares) {
      const order = compare(a, b);
      if (order !== 0) return order;
    }
    return 0;
  };

export function matchesText(query: string, ...fields: (string | null | undefined)[]): boolean {
  const needle = query.trim().toLowerCase();
  return needle === '' || fields.some((field) => field?.toLowerCase().includes(needle));
}
