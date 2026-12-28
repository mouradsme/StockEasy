import { execute } from './api';
import { settingEnabled } from './settings.svelte';
import { session } from './session.svelte';

export interface OpenSession {
  id: number;
  registerId: number;
  openedAt: string;
  userId: number;
  openingFloat: number;
}
export interface Register { id: number; name: string; active: boolean; isDefault: boolean; openSession: OpenSession | null }

export const register = $state<{ id: number | null; current: OpenSession | null; loading: boolean }>({ id: null, current: null, loading: false });
let revision = 0;

export function clearRegister(): void { revision++; register.current = null; register.loading = false; }

export async function refreshRegister(): Promise<void> {
  const request = ++revision;
  register.current = null;
  if (session.noRegisters) { register.loading = false; return; }
  register.loading = true;
  try {
    if (autoRegister()) {
      // Automatic till: the app opens (and rolls over) today's shared session by itself.
      const current = await execute<OpenSession | null>('register_ensure').catch(() => null);
      if (request !== revision) return;
      register.current = current;
      if (current) register.id = current.registerId;
      return;
    }
    if (register.id === null) {
      const fallback = (await execute<Register[]>('list_registers')).find(item => item.isDefault && item.active);
      if (request !== revision) return;
      register.id = fallback?.id ?? null;
    }
    const registerId = register.id;
    if (registerId === null) return;
    const current = await execute<OpenSession | null>('register_current', { registerId });
    if (request === revision) register.current = current;
  } finally { if (request === revision) register.loading = false; }
}

export async function selectRegister(id: number | null): Promise<void> {
  if (id !== null && (!Number.isSafeInteger(id) || id <= 0)) throw new RangeError('errors.invalid');
  register.id = id;
  try {
    if (id === null) localStorage.removeItem('stockeasy.register');
    else localStorage.setItem('stockeasy.register', String(id));
  } catch {}
  await refreshRegister();
}

export function initRegister(): void {
  try {
    const saved = Number(localStorage.getItem('stockeasy.register'));
    register.id = Number.isSafeInteger(saved) && saved > 0 ? saved : null;
  } catch { register.id = null; }
}

/** True when the till runs by itself (no manual opening or closing). */
export function autoRegister(): boolean { return settingEnabled('registers.auto', true); }

/** The session money can go to from this screen: today's automatic one, or the cashier's own open session. */
export function drawerSessionId(): number | null {
  if (!register.current) return null;
  return autoRegister() || register.current.userId === session.user?.userId ? register.current.id : null;
}
