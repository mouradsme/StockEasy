import { hasTranslation, t, type TranslationParams } from './i18n.svelte';

export interface AppError { code: string; message: string; params?: TranslationParams }
const codes: Record<string, string> = {
  invalid: 'errors.invalid', not_found: 'errors.notFound', notFound: 'errors.notFound',
  conflict: 'errors.conflict', denied: 'errors.denied', unauthenticated: 'errors.unauthenticated',
  db: 'errors.db', internal: 'errors.internal', unavailable: 'errors.desktopRequired',
};

export function normalizeError(error: unknown): AppError {
  if (typeof error === 'string') {
    try { return normalizeError(JSON.parse(error)); } catch { return { code: 'internal', message: /^errors\.[\w.]+$/.test(error) ? error : 'errors.generic' }; }
  }
  if (!error || typeof error !== 'object') return { code: 'internal', message: 'errors.generic' };
  const value = error as Record<string, unknown>;
  const code = typeof value.code === 'string' && Object.hasOwn(codes, value.code) ? value.code : 'internal';
  const message = typeof value.message === 'string' && /^errors\.[\w.]+$/.test(value.message) ? value.message : codes[code];
  const params: TranslationParams = {};
  if (value.params && typeof value.params === 'object') {
    for (const [key, item] of Object.entries(value.params)) {
      if (typeof item === 'string' || (typeof item === 'number' && Number.isFinite(item))) params[key] = item;
    }
  }
  return { code, message, params };
}

export function formatError(error: unknown): string {
  const normalized = normalizeError(error);
  return t(hasTranslation(normalized.message) ? normalized.message : 'errors.generic', normalized.params);
}

export const errorMessage = formatError;