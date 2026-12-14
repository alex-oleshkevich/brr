import type { components } from '$lib/api/schema';
import { SOURCE_NAMES } from '$lib/builds/labels';
import { clip } from '$lib/format';

type Attempt = components['schemas']['Attempt'];

const REASON_MAX = 120;

export const MODES = [
  { value: 'main', label: 'Main content' },
  { value: 'full', label: 'Whole page' },
];

function outcome(a: Attempt): string {
  const result = a.result;
  if (result.outcome === 'ok') return 'worked';
  if (result.outcome === 'failed') return `failed: ${clip(result.message, REASON_MAX)}`;

  return `${result.outcome}: ${clip(String(result.reason).replaceAll('_', ' '), REASON_MAX)}`;
}

// "Google Chrome blocked: captcha (1.2 s) · Camoufox worked (3.4 s)"
export const attemptsLine = (attempts: Attempt[]): string =>
  attempts.map((a) => `${SOURCE_NAMES[a.engine]} ${outcome(a)} (${(a.ms / 1000).toFixed(1)} s)`).join(' · ') || '—';
