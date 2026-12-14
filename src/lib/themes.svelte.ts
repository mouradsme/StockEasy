export interface Theme { id: string; name: string }
const metadata = import.meta.glob<Theme>('../themes/*/theme.json', { eager: true, import: 'default' });
import.meta.glob('../themes/*/theme.css', { eager: true });

export const DEFAULT_THEME = 'bois';
export const themes: Theme[] = Object.values(metadata).sort((left, right) => left.id.localeCompare(right.id));
export const theme = $state({ id: DEFAULT_THEME });

export function setTheme(id: string): void {
  theme.id = themes.some(item => item.id === id) ? id : DEFAULT_THEME;
  if (typeof document !== 'undefined') document.documentElement.dataset.theme = theme.id;
  try { localStorage.setItem('stockeasy.theme', theme.id); } catch {}
}

export function initTheme(): void {
  let id = DEFAULT_THEME;
  try {
    id = localStorage.getItem('stockeasy.theme') ?? id;
    // The wood colours became the default: move the old default light theme over once.
    if (localStorage.getItem('stockeasy.theme.wood') !== '1') {
      if (id === 'clair') id = DEFAULT_THEME;
      localStorage.setItem('stockeasy.theme.wood', '1');
    }
  } catch {}
  setTheme(id);
}
