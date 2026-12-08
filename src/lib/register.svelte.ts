import { execute } from './api';

export interface OpenSession {
  id: number;
  registerId: number;
  openedAt: string;
  userId: number;
  openingFloat: number;
}
export interface Register { id: number; name: string; active: boolean; openSession: OpenSession | null }

export const register = $state<{ id: number | null; current: OpenSession | null; loading: boolean }>({ id: null, current: null, loading: false });
let revision = 0;

export function clearRegister(): void { revision++; register.current = null; register.loading = false; }

export async function refreshRegister(): Promise<void> {
  const request = ++revision;
  const registerId = register.id;
  register.current = null;
  if (registerId === null) { register.loading = false; return; }
  register.loading = true;
  try {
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