const catalogs = import.meta.glob<Record<string, string>>('../../langs/*/print.json', { eager: true, import: 'default' });
const languages = import.meta.glob<{ code: string; dir: 'rtl' | 'ltr' }>('../../langs/*/language.json', { eager: true, import: 'default' });

export function printLocale(code = 'fr'): { code: string; dir: 'rtl' | 'ltr' } {
  return Object.values(languages).find(item => item.code === code) ?? { code: 'fr', dir: 'ltr' };
}

export function printText(key: string, language = 'fr'): string {
  const code = printLocale(language).code;
  return catalogs[`../../langs/${code}/print.json`]?.[key] ?? catalogs['../../langs/fr/print.json']?.[key] ?? key;
}