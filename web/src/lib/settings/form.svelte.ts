import { onMount, tick } from 'svelte';
import { getSettings } from '$lib/api/settings';
import { ApiError, api, unwrap } from '$lib/api/client';
import { events } from '$lib/api/events.svelte';
import type { components } from '$lib/api/schema';
import { canonical } from '$lib/config/form';
import { revealInvalid } from '$lib/scroll';
import { toast } from '$lib/ui/toast.svelte';
import { isHttpUrl, type FieldDef, type Values } from './fields';

type Settings = components['schemas']['Settings'];
type SecretStatus = components['schemas']['SecretStatus'];

export type CustomProps = { field: FieldDef; form: SettingsForm; lock?: string; hint?: string; error: string | null };

const SHOWN_ONLY = new Set(['info', 'link', 'external']);
const URL_ERROR = 'Enter an http:// or https:// URL.';

export const pick = (root: unknown, key: string) => key.split('.').reduce<unknown>((o, k) => (o as Record<string, unknown> | null)?.[k], root);

// The daemon tracks sources per `section.key`; a nested leaf such as limits.max_instances_per_engine.chromium belongs to its parent.
const sourceKey = (key: string) => key.split('.').slice(0, 2).join('.');
export const envName = (key: string) => `BRR_${sourceKey(key).replace('.', '__').toUpperCase()}`;

function parseRaw(field: FieldDef, raw: unknown): unknown {
  if (field.parse) return field.parse(raw);
  if (field.kind === 'list') return ((raw as string[] | undefined) ?? []).join('\n');
  return raw ?? '';
}

function serialize(field: FieldDef, value: unknown): unknown {
  if (field.serialize) return field.serialize(value);
  if (field.kind === 'list') {
    return String(value)
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean);
  }
  if (typeof value !== 'string') return value;
  const text = value.trim();
  return text === '' && field.optional ? null : text;
}

function fieldError(field: FieldDef, value: unknown, values: Values): string | null {
  if (field.kind === 'number' || field.kind === 'duration') {
    if (typeof value !== 'number' || Number.isNaN(value)) return 'Enter a number.';
    if ((field.step ?? 1) >= 1 && !Number.isInteger(value)) return 'Enter a whole number.';
    if (field.min !== undefined && value < field.min) return `Must be at least ${field.min.toLocaleString()}.`;
    if (field.max !== undefined && value > field.max) return `Must be at most ${field.max.toLocaleString()}.`;
  }
  if (field.kind === 'url' || field.kind === 'text') {
    const text = String(value ?? '').trim();
    if (text === '') return field.optional ? null : field.kind === 'url' ? URL_ERROR : 'Required.';
    if (field.kind === 'url' && !isHttpUrl(text)) return URL_ERROR;
  }
  return field.check?.(value, values) ?? null;
}

// One editable form over the settings a page shows. Each field is loaded from settings.get, edited as a form value,
// and saved back through settings.set; only the keys that changed travel.
export class SettingsForm {
  values = $state<Values>({});
  settings = $state.raw<Settings>();
  sources = $state<Record<string, string>>({});
  secrets = $state<Record<string, SecretStatus>>({});
  // Confirmation text for secret fields that ask for it twice.
  confirmations = $state<Record<string, string>>({});
  restartRequired = $state<string[]>([]);
  // Read-only reasons a page sets at runtime, such as a policy that needs a key first.
  locks = $state<Record<string, string>>({});
  // Secrets the daemon keeps behind another operation than settings.set.
  writers: Record<string, (value: string) => Promise<unknown>> = {};
  // Edits a page keeps outside this form, such as the storage backend, still count as unsaved.
  otherDirty = $state(false);
  loading = $state(true);
  loadError = $state<ApiError | null>(null);
  saving = $state(false);
  saves = $state(0);
  serverErrors = $state<Record<string, { message: string; value: string }>>({});
  private snapshot = $state<Values>({});
  private editable: FieldDef[];

  constructor(private fields: FieldDef[]) {
    this.editable = fields.filter((field) => !SHOWN_ONLY.has(field.kind));
    onMount(() => {
      void this.load();
      return events.on(['settings.changed'], () => {
        if (!this.saving && !this.dirty) void this.load();
      });
    });
  }

  get dirty() {
    return this.editable.some((field) => this.changed(field));
  }

  get unsaved() {
    return this.dirty || this.otherDirty;
  }

  get invalid() {
    return this.editable.some((field) => this.localError(field) !== null);
  }

  isEnv = (key: string) => this.sources[sourceKey(key)] === 'env';

  lockReason = (key: string): string | undefined =>
    this.isEnv(key) ? `Set by ${envName(key)}. Remove that environment variable to change it here.` : this.locks[key];

  field = (key: string) => this.fields.find((field) => field.key === key);

  private changed(field: FieldDef) {
    return canonical(this.values[field.key]) !== canonical(this.snapshot[field.key]) || (this.confirmations[field.key] ?? '') !== '';
  }

  private localError(field: FieldDef): string | null {
    if (this.lockReason(field.key) || !(field.key in this.values)) return null;
    if (field.kind !== 'secret') return fieldError(field, this.values[field.key], this.values);

    const mismatch = field.confirm && this.values[field.key] !== (this.confirmations[field.key] ?? '');
    return mismatch ? 'The two entries do not match.' : null;
  }

  // A server error belongs to the value that caused it; editing the field clears it.
  error = (key: string) => {
    const field = this.field(key);
    const local = field && !SHOWN_ONLY.has(field.kind) ? this.localError(field) : null;
    const server = this.serverErrors[key];
    return local ?? (server && canonical(this.values[key]) === server.value ? server.message : null);
  };

  load = async () => {
    this.loading = true;
    try {
      const out = await getSettings();
      const next: Values = {};
      for (const field of this.editable) next[field.key] = field.kind === 'secret' ? '' : parseRaw(field, pick(out.settings, field.key));
      this.settings = out.settings;
      this.sources = out.sources;
      this.secrets = { ...this.secrets, ...out.secrets };
      this.restartRequired = out.restart_required;
      this.values = next;
      this.snapshot = structuredClone(next);
      this.confirmations = {};
      this.serverErrors = {};
      this.loadError = null;
    } catch (e) {
      this.loadError = e instanceof ApiError ? e : new ApiError(0, 'Unreachable', String(e), {});
    } finally {
      this.loading = false;
    }
  };

  discard = () => {
    this.values = structuredClone($state.snapshot(this.snapshot));
    this.confirmations = {};
    this.serverErrors = {};
  };

  save = async () => {
    if (this.saving) return;
    if (this.invalid) {
      await tick();
      revealInvalid();
      return;
    }

    const patch: Record<string, unknown> = {};
    const writes: (() => Promise<unknown>)[] = [];
    for (const field of this.editable) {
      if (this.lockReason(field.key) || !this.changed(field)) continue;
      const value = $state.snapshot(this.values[field.key]);
      const writer = this.writers[field.key];
      if (field.kind === 'secret' && writer) {
        writes.push(() => writer(String(value)));
        continue;
      }

      const parent = sourceKey(field.key);
      if (parent === field.key) patch[field.key] = serialize(field, value);
      else {
        patch[parent] ??= structuredClone(pick(this.settings, parent));
        (patch[parent] as Record<string, unknown>)[field.key.slice(parent.length + 1)] = serialize(field, value);
      }
    }

    this.saving = true;
    this.serverErrors = {};
    try {
      const out = Object.keys(patch).length > 0 ? await unwrap(api.PATCH('/v1/settings', { body: patch })) : null;
      for (const write of writes) await write();
      if (out) {
        this.settings = out.settings;
        this.sources = out.sources;
      }
      for (const field of this.editable) if (field.kind === 'secret') this.values[field.key] = '';
      this.snapshot = structuredClone($state.snapshot(this.values));
      this.confirmations = {};
      this.saves++;
      const restart = (out?.restart_required ?? []).map((key) => this.field(key)?.label ?? key);
      toast.success('Settings saved', restart.length ? `Restart the daemon to apply: ${restart.join(', ')}.` : undefined);
    } catch (e) {
      const field = e instanceof ApiError && e.code === 'InvalidArgument' ? (e.details as { field?: string }).field : undefined;
      const key = field && this.editable.find((f) => f.key === field || f.key.startsWith(`${field}.`))?.key;
      if (key) {
        this.serverErrors = { [key]: { message: (e as ApiError).message, value: canonical(this.values[key]) } };
        await tick();
        revealInvalid();
      } else toast.apiError(e, "Couldn't save the settings");
    } finally {
      this.saving = false;
    }
  };
}
