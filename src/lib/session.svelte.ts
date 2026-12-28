import { execute } from './api';
import { setLanguage } from './i18n.svelte';
import { clearSettings } from './settings.svelte';
import { clearRegister } from './register.svelte';

export interface Session {
  userId: number;
  username: string;
  displayName: string;
  roleId: number;
  isAdmin: boolean;
  permissions: string[];
  language: string;
}

/**
 * noLogin / noRegisters: the builds without sign-in or without cash registers
 * (cargo features `no-login` and `no-registers`), as reported by `setup_status`.
 */
export const session = $state<{ user: Session | null; loading: boolean; noLogin: boolean; noRegisters: boolean }>({ user: null, loading: false, noLogin: false, noRegisters: false });
let revision = 0;

export function can(permission: string): boolean {
  return !!session.user && (session.user.isAdmin || session.user.permissions.includes(permission));
}

export function setSession(user: Session | null): void {
  revision++;
  session.user = user;
  session.loading = false;
  clearSettings();
  clearRegister();
  if (user) setLanguage(user.language);
}

export async function loadSession(): Promise<Session | null> {
  const request = ++revision;
  session.loading = true;
  try {
    const user = await execute<Session | null>('session');
    if (request === revision) setSession(user);
    return user;
  } finally { if (request === revision) session.loading = false; }
}

export async function login(username: string, password: string): Promise<Session> {
  const user = await execute<Session>('login', { username, password });
  setSession(user);
  return user;
}

export async function logout(): Promise<void> {
  await execute('logout');
  setSession(null);
}