export interface Language { code: string; name: string; dir: 'ltr' | 'rtl' }
export type TranslationParams = Record<string, string | number>;
type Dictionary = Record<string, unknown>;

const metadata = import.meta.glob<Language>('../langs/*/language.json', { eager: true, import: 'default' });
const namespaces = import.meta.glob<Dictionary>('../langs/*/*.json', { eager: true, import: 'default' });
export const languages: Language[] = Object.values(metadata).sort((left, right) => left.code.localeCompare(right.code));
const dictionaries: Record<string, Record<string, string>> = Object.create(null);

function flatten(value: Dictionary, prefix: string, target: Record<string, string>) {
  for (const [key, item] of Object.entries(value)) {
    const path = `${prefix}.${key}`;
    if (typeof item === 'string') target[path] = item;
    else if (item && typeof item === 'object' && !Array.isArray(item)) flatten(item as Dictionary, path, target);
  }
}

for (const [path, values] of Object.entries(namespaces)) {
  const match = path.match(/\/([^/]+)\/([^/]+)\.json$/);
  if (!match || match[2] === 'language') continue;
  const dictionary = dictionaries[match[1]] ??= Object.create(null) as Record<string, string>;
  flatten(values, match[2], dictionary);
}

export const locale = $state({ code: 'fr' });
export const language = locale;

export function hasTranslation(key: string, code = locale.code): boolean {
  return Object.hasOwn(dictionaries[code] ?? {}, key);
}

export function translate(code: string, key: string, params: TranslationParams = {}): string {
  const text = dictionaries[code]?.[key] ?? dictionaries.fr?.[key] ?? key;
  return text.replace(/\{([\w.]+)\}/g, (match, name: string) => Object.hasOwn(params, name) ? String(params[name]) : match);
}

export function t(key: string, params?: TranslationParams): string {
  return translate(locale.code, key, params);
}

export function setLanguage(code: string): void {
  const selected = languages.find(item => item.code === code) ?? languages.find(item => item.code === 'fr');
  locale.code = selected?.code ?? 'fr';
  if (typeof document !== 'undefined') {
    document.documentElement.lang = locale.code;
    document.documentElement.dir = selected?.dir ?? 'ltr';
  }
  try { localStorage.setItem('stockeasy.language', locale.code); } catch {}
}

export function initLanguage(): void {
  let code = 'fr';
  try { code = localStorage.getItem('stockeasy.language') ?? code; } catch {}
  setLanguage(code);
}