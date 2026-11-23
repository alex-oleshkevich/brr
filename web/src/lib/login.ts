const LOGIN_PATH = '/login';
// Control characters (C0, DEL, C1), whitespace and backslash: browsers treat them as path separators or strip them.
const UNSAFE_NEXT = /[\u0000-\u0020\u007f-\u00a0\\]/;

// Where to go after signing in: a same-origin path only, never a URL that could leave the site.
export function safeNext(raw: string | null): string {
  if (!raw || UNSAFE_NEXT.test(raw)) return '/';
  try {
    const url = new URL(raw, location.origin);

    return url.origin === location.origin ? url.pathname + url.search : '/';
  } catch {
    return '/';
  }
}

export function redirectToLogin(): void {
  if (location.pathname === LOGIN_PATH) return;
  location.assign(`${LOGIN_PATH}?next=${encodeURIComponent(location.pathname + location.search)}`);
}

// For fetches that bypass the API client: a 401 Unauthorized means the session is gone.
export async function redirectIfUnauthorized(response: Response): Promise<void> {
  if (response.status !== 401) return;
  const body = (await response.clone().json().catch(() => null)) as { code?: string } | null;
  if (body?.code === 'Unauthorized') redirectToLogin();
}
