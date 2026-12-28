import { execute } from './api';

export const settings = $state<{ values: Record<string, string>; loaded: boolean }>({ values: {}, loaded: false });
let revision = 0;

export function clearSettings(): void {
  revision++;
  settings.values = {};
  settings.loaded = false;
}

export async function loadSettings(): Promise<void> {
  const request = ++revision;
  const values = await execute<Record<string, string>>('get_settings');
  if (request === revision) { settings.values = values; settings.loaded = true; }
}

export async function saveSettings(values: Record<string, string>): Promise<void> {
  await execute('save_settings', { values });
  await loadSettings();
}

export function setting(key: string, fallback = ''): string { return settings.values[key] ?? fallback; }
export function settingEnabled(key: string, fallback = false): boolean { return setting(key, fallback ? '1' : '0') === '1'; }
/** Sales ignore the stock (the default): the stock screens, figures and alerts are then hidden. */
export const stockIgnored = (): boolean => setting('stock.allowNegative', '1') === '1';
