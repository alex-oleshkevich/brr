import type { IconName } from '$lib/ui/Icon.svelte';

// `also` lists other paths that belong to the item, such as a detail route under an older prefix.
export type NavItem = { href: string; label: string; icon: IconName; also?: string[] };

export type NavGroup = { label?: string; items: NavItem[] };

export const nav: NavGroup[] = [
  { items: [{ href: '/', label: 'Overview', icon: 'home' }] },
  {
    label: 'Operate',
    items: [
      { href: '/browsers', label: 'Browsers', icon: 'browser' },
      { href: '/inbox', label: 'Inbox', icon: 'inbox' },
      { href: '/playground', label: 'Playground', icon: 'flask' },
    ],
  },
  {
    label: 'Activity',
    items: [
      { href: '/runs', label: 'Runs', icon: 'history', also: ['/history'] },
      { href: '/events', label: 'Events', icon: 'activity' },
      { href: '/agent-calls', label: 'Agent calls', icon: 'bot' },
      { href: '/files', label: 'Files', icon: 'file' },
      { href: '/captcha', label: 'Captcha solves', icon: 'shield-check' },
    ],
  },
  {
    label: 'Library',
    items: [
      { href: '/profiles', label: 'Profiles', icon: 'user' },
      { href: '/templates', label: 'Templates', icon: 'template' },
      { href: '/extensions', label: 'Extensions', icon: 'puzzle' },
      { href: '/logins', label: 'Logins', icon: 'key' },
      { href: '/proxies', label: 'Proxies', icon: 'network' },
      { href: '/versions', label: 'Browser versions', icon: 'package' },
    ],
  },
  {
    label: 'Agents',
    items: [
      { href: '/agents/connect', label: 'Connect', icon: 'plug' },
      { href: '/agents/clients', label: 'Clients & access', icon: 'users' },
      { href: '/agents/tools', label: 'MCP tools', icon: 'wrench' },
    ],
  },
  {
    label: 'System',
    items: [
      { href: '/hosts', label: 'Hosts', icon: 'server' },
      { href: '/storage', label: 'Storage', icon: 'hard-drive' },
      { href: '/health', label: 'Health', icon: 'heart-pulse' },
      { href: '/settings', label: 'Settings', icon: 'settings' },
    ],
  },
];

export function isActive(item: NavItem, url: URL): boolean {
  if (item.href === '/') return url.pathname === '/';

  return [item.href, ...(item.also ?? [])].some((path) => url.pathname === path || url.pathname.startsWith(`${path}/`));
}

export function activeEntry(url: URL): { group?: string; item: NavItem } | undefined {
  for (const group of nav) {
    const item = group.items.find((candidate) => isActive(candidate, url));
    if (item) return { group: group.label, item };
  }
  return undefined;
}
