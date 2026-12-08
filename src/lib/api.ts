import { invoke, isTauri } from '@tauri-apps/api/core';

export const isDesktop = typeof window !== 'undefined' && isTauri();

export async function execute<T>(command: string, payload: Record<string, unknown> = {}): Promise<T> {
  if (!isDesktop) throw { code: 'unavailable', message: 'errors.desktopRequired' };
  return invoke<T>('execute', { command, payload });
}