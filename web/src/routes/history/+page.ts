import { redirect } from '@sveltejs/kit';

const TAB_ROUTES: Record<string, string> = { runs: '/runs', activity: '/events', 'agent-calls': '/agent-calls', files: '/files' };

export const load = ({ url }) => {
  const params = new URLSearchParams(url.searchParams);
  const route = TAB_ROUTES[params.get('tab') ?? 'runs'] ?? '/runs';
  params.delete('tab');
  const query = params.toString();
  redirect(308, query ? `${route}?${query}` : route);
};
