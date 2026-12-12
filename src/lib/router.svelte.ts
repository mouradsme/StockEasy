export const routes = ['dashboard', 'customer', 'pos', 'registers', 'products', 'stock', 'documents', 'customers', 'supply', 'supplier', 'journal', 'users', 'settings', 'templates', 'preferences'] as const;
export type Route = typeof routes[number];
export const router = $state<{ current: Route; params: Record<string, string> }>({ current: 'dashboard', params: {} });
export const route = router;
let navigationGuard: (() => boolean) | undefined;

export function setNavigationGuard(guard: () => boolean): () => void {
  navigationGuard = guard;
  return () => { if (navigationGuard === guard) navigationGuard = undefined; };
}

export function confirmNavigation(): boolean {
  return navigationGuard?.() ?? true;
}

function readHash(): void {
  const [name, query = ''] = location.hash.replace(/^#\/?/, '').split('?');
  if (name !== router.current && !confirmNavigation()) {
    const previousQuery = new URLSearchParams(router.params).toString();
    history.replaceState(null, '', `#/${router.current}${previousQuery ? `?${previousQuery}` : ''}`);
    return;
  }
  router.current = routes.includes(name as Route) ? name as Route : 'dashboard';
  router.params = Object.fromEntries(new URLSearchParams(query));
}

export function navigate(name: Route, params: Record<string, string> = {}): void {
  if (name !== router.current && !confirmNavigation()) return;
  router.current = name;
  router.params = params;
  if (typeof location !== 'undefined') {
    const query = new URLSearchParams(params).toString();
    location.hash = `/${name}${query ? `?${query}` : ''}`;
  }
}

export function initRouter(): () => void {
  readHash();
  window.addEventListener('hashchange', readHash);
  return () => window.removeEventListener('hashchange', readHash);
}