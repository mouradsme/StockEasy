import type { TranslationParams } from '../i18n.svelte';
import { normalizeError } from '../errors';

export type ToastKind = 'success' | 'error' | 'warning' | 'info';
export interface ToastEntry { id: number; key: string; params?: TranslationParams; kind: ToastKind }
export const toasts = $state<{ items: ToastEntry[] }>({ items: [] });
const timers = new Map<number, ReturnType<typeof setTimeout>>();
let nextId = 0;

export function dismissToast(id: number): void {
  clearTimeout(timers.get(id));
  timers.delete(id);
  toasts.items = toasts.items.filter(item => item.id !== id);
}

export function toast(key: string, kind: ToastKind = 'success', params?: TranslationParams, duration = kind === 'error' ? 0 : 6000): number {
  const id = ++nextId;
  if (toasts.items.length >= 5) dismissToast(toasts.items[0].id);
  toasts.items.push({ id, key, kind, params });
  if (duration > 0) timers.set(id, setTimeout(() => dismissToast(id), duration));
  return id;
}

export function toastError(error: unknown): number {
  const normalized = normalizeError(error);
  return toast(normalized.message, 'error', normalized.params);
}

export function clearToasts(): void { for (const item of [...toasts.items]) dismissToast(item.id); }