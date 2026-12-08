export interface Theme { id: string; name: string }
const metadata = import.meta.glob<Theme>('../themes/*/theme.json', { eager: true, import: 'default' });
import.meta.glob('../themes/*/theme.css', { eager: true });

export const themes: Theme[] = Object.values(metadata).sort((left, right) => left.id.localeCompare(right.id));
export const theme = $state({ id: 'clair' });

export function setTheme(id: string): void {
  theme.id = themes.some(item => item.id === id) ? id : 'clair';
  if (typeof document !== 'undefined') document.documentElement.dataset.theme = theme.id;
  try { localStorage.setItem('stockeasy.theme', theme.id); } catch {}
}

export function initTheme(): void {
  let id = 'clair';
  try { id = localStorage.getItem('stockeasy.theme') ?? id; } catch {}
  setTheme(id);
}