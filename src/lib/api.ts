import { invoke, isTauri } from '@tauri-apps/api/core';

export const isDesktop = typeof window !== 'undefined' && isTauri();

export async function execute<T>(command: string, payload: Record<string, unknown> = {}): Promise<T> {
  if (!isDesktop) throw { code: 'unavailable', message: 'errors.desktopRequired' };
  const result = await invoke<T>('execute', { command, payload });
  if (!/^(list|get|search|lookup|notifications|dashboard|customer_|activity|journal|stock_movements|restock|report)/.test(command)) {
    window.dispatchEvent(new CustomEvent('stockeasy:changed', { detail: command }));
  }
  return result;
}