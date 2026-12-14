export type SettingsSectionId =
  | 'general'
  | 'capacity'
  | 'resources'
  | 'lifecycle'
  | 'sandbox'
  | 'network'
  | 'captcha'
  | 'logins'
  | 'agents'
  | 'web'
  | 'storage'
  | 'updates';

export type SettingsSection = { id: SettingsSectionId; label: string; description: string };

export const SETTINGS_PATH = '/settings';
export const FOCUS_PARAM = 'focus';

export const settingsGroups: { label: string; sections: SettingsSection[] }[] = [
  {
    label: 'General',
    sections: [{ id: 'general', label: 'General', description: 'Theme, the address brr listens on and who may reach it.' }],
  },
  {
    label: 'Browsers',
    sections: [
      { id: 'capacity', label: 'Capacity', description: 'How many browsers and tabs run at once, and what happens to a launch when they are full.' },
      { id: 'resources', label: 'Memory & CPU', description: 'Free memory and CPU thresholds used when capacity follows free memory.' },
      { id: 'lifecycle', label: 'Lifecycle & idle', description: 'When idle tabs and browsers close, start and stop timeouts, crash restarts.' },
      { id: 'sandbox', label: 'Sandbox', description: 'Run each browser in its own Docker container, with limits.' },
    ],
  },
  {
    label: 'Services',
    sections: [
      { id: 'network', label: 'Proxies & blocking', description: 'Proxy health checks and the ad-block lists Profiles use.' },
      { id: 'captcha', label: 'Captcha', description: 'The 2captcha key, the default policy and the daily budget.' },
      { id: 'logins', label: 'Logins', description: 'How often saved logins are checked and the Bitwarden vault is read.' },
      { id: 'agents', label: 'Agents & MCP', description: 'When idle agent clients end and what the MCP call log keeps.' },
      { id: 'web', label: 'Web tools', description: 'Web fetch, web search and one-off screenshot and PDF jobs.' },
    ],
  },
  {
    label: 'Data',
    sections: [
      { id: 'storage', label: 'Storage & data', description: 'Where files go, backups, and what cleanup deletes.' },
      { id: 'updates', label: 'Updates & sources', description: 'When brr checks for new browser versions and where it downloads them.' },
    ],
  },
];

export const settingsSections: SettingsSection[] = settingsGroups.flatMap((group) => group.sections);

export const settingsHref = (id: SettingsSectionId, focus?: string) => `${SETTINGS_PATH}/${id}${focus ? `?${FOCUS_PARAM}=${encodeURIComponent(focus)}` : ''}`;
